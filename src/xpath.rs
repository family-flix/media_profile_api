//! Controlled XPath 1.0 subset evaluated over the parsed HTML tree.
//!
//! Stash CommunityScrapers `scrapeXPath` rules only use part of XPath: location
//! paths with child/descendant/parent/ancestor/sibling/following/preceding axes,
//! attribute selectors, positional and boolean predicates, `$variables` for
//! shared selectors, and a small function set. This module implements exactly
//! that subset and fails loudly on anything else instead of silently returning
//! empty results.
//!
//! Results are normalised to `{kind, name, html, text, attrs}` records so the JS
//! runtime can consume them like the existing CSS `select` bridge.

use anyhow::{Result, anyhow, bail, ensure};
use ego_tree::{NodeId, NodeRef};
use scraper::{ElementRef, Html, Node};
use serde_json::{Map, Value as JsonValue, json};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};

const MAX_EXPRESSION_BYTES: usize = 8 * 1024;
const MAX_RESULT_NODES: usize = 10_000;
const MAX_TREE_NODES: usize = 200_000;
const MAX_STEPS: usize = 64;
const MAX_NESTING: usize = 96;

fn substitute_variables(expression: &str, variables: &BTreeMap<String, String>) -> String {
    if variables.is_empty() {
        return expression.to_string();
    }
    let mut text = expression.to_string();
    for _ in 0..16 {
        let bytes = text.as_bytes();
        let mut out = String::with_capacity(text.len());
        let mut index = 0;
        let mut changed = false;
        while index < bytes.len() {
            if bytes[index] == b'$' {
                let start = index + 1;
                let mut end = start;
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric()
                        || bytes[end] == b'_'
                        || bytes[end] == b'-')
                {
                    end += 1;
                }
                if let Some(value) = text.get(start..end).and_then(|name| variables.get(name)) {
                    out.push_str(value);
                    index = end;
                    changed = true;
                    continue;
                }
            }
            let ch = text[index..].chars().next().unwrap();
            out.push(ch);
            index += ch.len_utf8();
        }
        text = out;
        if !changed {
            break;
        }
    }
    text
}

/// Parses `html` and evaluates `expression`, returning a JSON array of matched
/// records. `variables` maps `$name` to another XPath expression evaluated in
/// the same document (used by Stash `common` selectors).
pub fn evaluate(
    html: &str,
    expression: &str,
    variables: &BTreeMap<String, String>,
) -> Result<JsonValue> {
    // Stash substitutes `common` variables textually before evaluation, so a
    // relative fragment like `following-sibling::div` becomes a location step.
    let expression = substitute_variables(expression, variables);
    let parsed = parse(&expression)?;
    let document = Html::parse_document(html);
    let root = document.tree.root();
    let nodes = collect_nodes(root);
    ensure!(nodes.len() <= MAX_TREE_NODES, "document has too many nodes");
    let mut order = HashMap::with_capacity(nodes.len());
    for (index, node) in nodes.iter().enumerate() {
        order.insert(node.id(), index);
    }
    let evaluator = Evaluator {
        root,
        order,
        nodes,
        variables,
        cache: RefCell::new(HashMap::new()),
        resolving: RefCell::new(Vec::new()),
    };
    let value = evaluator.eval(
        &parsed,
        Context {
            node: Item::Node(root),
            position: 1,
            size: 1,
        },
    )?;
    match value {
        Value::Nodes(items) => {
            ensure!(items.len() <= MAX_RESULT_NODES, "too many XPath results");
            Ok(json!(
                items
                    .iter()
                    .map(|item| evaluator.serialize(item))
                    .collect::<Vec<_>>()
            ))
        }
        other => Ok(json!([{
            "kind": "scalar",
            "name": "",
            "html": "",
            "text": evaluator.display(&other),
            "attrs": JsonValue::Object(Map::new()),
        }])),
    }
}

fn collect_nodes(root: NodeRef<'_, Node>) -> Vec<NodeRef<'_, Node>> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        out.push(node);
        let mut children: Vec<_> = node.children().collect();
        children.reverse();
        stack.extend(children);
    }
    out
}

/// A selected XPath item: a tree node or an attribute on an element.
#[derive(Clone, Copy)]
enum Item<'a> {
    Node(NodeRef<'a, Node>),
    Attr {
        owner: NodeRef<'a, Node>,
        name: &'a str,
    },
}

impl<'a> Item<'a> {
    fn identity(self) -> (NodeId, &'a str) {
        match self {
            Item::Node(node) => (node.id(), ""),
            Item::Attr { owner, name } => (owner.id(), name),
        }
    }
}

#[derive(Clone, Copy)]
struct Context<'a> {
    node: Item<'a>,
    position: usize,
    size: usize,
}

enum Value<'a> {
    Nodes(Vec<Item<'a>>),
    Str(String),
    Num(f64),
    Bool(bool),
}

struct Evaluator<'a> {
    root: NodeRef<'a, Node>,
    order: HashMap<NodeId, usize>,
    nodes: Vec<NodeRef<'a, Node>>,
    variables: &'a BTreeMap<String, String>,
    cache: RefCell<HashMap<String, Vec<Item<'a>>>>,
    resolving: RefCell<Vec<String>>,
}

impl<'a> Evaluator<'a> {
    fn eval(&self, expr: &Expr, ctx: Context<'a>) -> Result<Value<'a>> {
        Ok(match expr {
            Expr::Or(left, right) => {
                if self.boolean(self.eval(left, ctx)?) {
                    Value::Bool(true)
                } else {
                    Value::Bool(self.boolean(self.eval(right, ctx)?))
                }
            }
            Expr::And(left, right) => {
                if !self.boolean(self.eval(left, ctx)?) {
                    Value::Bool(false)
                } else {
                    Value::Bool(self.boolean(self.eval(right, ctx)?))
                }
            }
            Expr::Cmp(op, left, right) => {
                let left = self.eval(left, ctx)?;
                let right = self.eval(right, ctx)?;
                Value::Bool(self.compare(*op, &left, &right))
            }
            Expr::Arith(op, left, right) => {
                let left = self.number(self.eval(left, ctx)?);
                let right = self.number(self.eval(right, ctx)?);
                Value::Num(match op {
                    ArithOp::Add => left + right,
                    ArithOp::Sub => left - right,
                    ArithOp::Mul => left * right,
                    ArithOp::Div => left / right,
                    ArithOp::Mod => left % right,
                })
            }
            Expr::Neg(inner) => Value::Num(-self.number(self.eval(inner, ctx)?)),
            Expr::Union(left, right) => {
                let mut items = self.nodes_value(self.eval(left, ctx)?)?;
                items.extend(self.nodes_value(self.eval(right, ctx)?)?);
                Value::Nodes(self.sort_dedup(items))
            }
            Expr::Path(path) => Value::Nodes(self.eval_path(path, ctx.node)?),
            Expr::Filter(base, predicates) => {
                let items = self.nodes_value(self.eval(base, ctx)?)?;
                Value::Nodes(self.apply_predicates(items, predicates)?)
            }
            Expr::FilterPath(base, path) => {
                let items = self.nodes_value(self.eval(base, ctx)?)?;
                Value::Nodes(self.eval_steps(items, &path.steps)?)
            }
            Expr::Literal(value) => Value::Str(value.clone()),
            Expr::Number(value) => Value::Num(*value),
            Expr::Variable(name) => Value::Nodes(self.variable(name)?),
            Expr::Func(name, args) => self.call(name, args, ctx)?,
        })
    }

    fn eval_path(&self, path: &Path, start: Item<'a>) -> Result<Vec<Item<'a>>> {
        let start = if path.absolute {
            vec![Item::Node(self.root)]
        } else {
            vec![start]
        };
        self.eval_steps(start, &path.steps)
    }

    fn eval_steps(&self, mut current: Vec<Item<'a>>, steps: &[Step]) -> Result<Vec<Item<'a>>> {
        for step in steps {
            let mut next = Vec::new();
            for item in &current {
                let bases = if step.descendant {
                    self.descendant_or_self(*item)
                } else {
                    vec![*item]
                };
                for base in bases {
                    let mut matched: Vec<Item<'a>> = self
                        .axis(base, step.axis)
                        .into_iter()
                        .filter(|candidate| self.matches(*candidate, &step.test, step.axis))
                        .collect();
                    if !step.predicates.is_empty() {
                        matched = self.apply_predicates(matched, &step.predicates)?;
                    }
                    next.extend(matched);
                }
            }
            current = self.sort_dedup(next);
        }
        Ok(current)
    }

    fn apply_predicates(&self, items: Vec<Item<'a>>, predicates: &[Expr]) -> Result<Vec<Item<'a>>> {
        let mut current = items;
        for predicate in predicates {
            let size = current.len();
            let mut kept = Vec::new();
            for (index, item) in current.iter().copied().enumerate() {
                let position = index + 1;
                let value = self.eval(
                    predicate,
                    Context {
                        node: item,
                        position,
                        size,
                    },
                )?;
                let keep = match value {
                    Value::Num(number) => number == position as f64,
                    other => self.boolean(other),
                };
                if keep {
                    kept.push(item);
                }
            }
            current = kept;
        }
        Ok(current)
    }

    fn descendant_or_self(&self, item: Item<'a>) -> Vec<Item<'a>> {
        match item {
            Item::Node(node) => {
                let mut out = vec![Item::Node(node)];
                out.extend(node.descendants().map(Item::Node));
                out
            }
            Item::Attr { .. } => vec![item],
        }
    }

    fn axis(&self, item: Item<'a>, axis: Axis) -> Vec<Item<'a>> {
        match axis {
            Axis::SelfNode => vec![item],
            Axis::Child => match item {
                Item::Node(node) => node.children().map(Item::Node).collect(),
                Item::Attr { .. } => Vec::new(),
            },
            Axis::Descendant => match item {
                Item::Node(node) => node.descendants().map(Item::Node).collect(),
                Item::Attr { .. } => Vec::new(),
            },
            Axis::DescendantOrSelf => self.descendant_or_self(item),
            Axis::Parent => parent(item).into_iter().collect(),
            Axis::Attribute => match item {
                Item::Node(node) => node
                    .value()
                    .as_element()
                    .map(|element| {
                        element
                            .attrs()
                            .map(|(name, _)| Item::Attr { owner: node, name })
                            .collect()
                    })
                    .unwrap_or_default(),
                Item::Attr { .. } => Vec::new(),
            },
            Axis::Ancestor => ancestors(item, false),
            Axis::AncestorOrSelf => ancestors(item, true),
            Axis::FollowingSibling => match item {
                Item::Node(node) => {
                    let mut out = Vec::new();
                    let mut current = node.next_sibling();
                    while let Some(sibling) = current {
                        out.push(Item::Node(sibling));
                        current = sibling.next_sibling();
                    }
                    out
                }
                Item::Attr { .. } => Vec::new(),
            },
            Axis::PrecedingSibling => match item {
                Item::Node(node) => {
                    let mut out = Vec::new();
                    let mut current = node.prev_sibling();
                    while let Some(sibling) = current {
                        out.push(Item::Node(sibling));
                        current = sibling.prev_sibling();
                    }
                    out
                }
                Item::Attr { .. } => Vec::new(),
            },
            Axis::Following => self.following(item),
            Axis::Preceding => self.preceding(item),
        }
    }

    fn following(&self, item: Item<'a>) -> Vec<Item<'a>> {
        let Item::Node(node) = item else {
            return Vec::new();
        };
        let index = self.order[&node.id()];
        self.nodes[index + 1..]
            .iter()
            .filter(|candidate| !is_descendant_of(**candidate, node))
            .map(|candidate| Item::Node(*candidate))
            .collect()
    }

    fn preceding(&self, item: Item<'a>) -> Vec<Item<'a>> {
        let Item::Node(node) = item else {
            return Vec::new();
        };
        let index = self.order[&node.id()];
        self.nodes[..index]
            .iter()
            .rev()
            .filter(|candidate| !is_ancestor_of(**candidate, node))
            .map(|candidate| Item::Node(*candidate))
            .collect()
    }

    fn matches(&self, item: Item<'a>, test: &NodeTest, axis: Axis) -> bool {
        match test {
            NodeTest::Wildcard => match item {
                Item::Attr { .. } => true,
                Item::Node(node) => node.value().is_element(),
            },
            NodeTest::Name(name) => match item {
                Item::Attr { name: actual, .. } => {
                    axis == Axis::Attribute && actual.eq_ignore_ascii_case(name)
                }
                Item::Node(node) => node
                    .value()
                    .as_element()
                    .is_some_and(|element| element.name().eq_ignore_ascii_case(name)),
            },
            NodeTest::Text => matches!(item, Item::Node(node) if node.value().is_text()),
            NodeTest::Comment => matches!(item, Item::Node(node) if node.value().is_comment()),
            NodeTest::Any => true,
        }
    }

    fn sort_dedup(&self, mut items: Vec<Item<'a>>) -> Vec<Item<'a>> {
        items.sort_by_key(|item| {
            let (id, name) = item.identity();
            let index = self.order.get(&id).copied().unwrap_or(usize::MAX);
            let rank = match item {
                Item::Node(_) => 0u8,
                Item::Attr { .. } => 1u8,
            };
            (index, rank, name)
        });
        items.dedup_by_key(|item| item.identity());
        items
    }

    fn variable(&self, name: &str) -> Result<Vec<Item<'a>>> {
        if let Some(cached) = self.cache.borrow().get(name) {
            return Ok(cached.clone());
        }
        if self.resolving.borrow().iter().any(|active| active == name) {
            bail!("cyclic XPath variable ${name}");
        }
        let source = self
            .variables
            .get(name)
            .ok_or_else(|| anyhow!("unknown XPath variable ${name}"))?;
        self.resolving.borrow_mut().push(name.to_string());
        let parsed = parse(source);
        let result = parsed.and_then(|parsed| {
            let value = self.eval(
                &parsed,
                Context {
                    node: Item::Node(self.root),
                    position: 1,
                    size: 1,
                },
            )?;
            self.nodes_value(value)
        });
        self.resolving.borrow_mut().pop();
        let items = result?;
        self.cache
            .borrow_mut()
            .insert(name.to_string(), items.clone());
        Ok(items)
    }

    fn call(&self, name: &str, args: &[Expr], ctx: Context<'a>) -> Result<Value<'a>> {
        let arg = |index: usize| -> Result<Value<'a>> {
            args.get(index)
                .map(|expr| self.eval(expr, ctx))
                .unwrap_or_else(|| bail!("function {name}() expects more arguments"))
        };
        Ok(match name {
            "true" => Value::Bool(true),
            "false" => Value::Bool(false),
            "not" => Value::Bool(!self.boolean(self.eval(expect_arg(args, name, 0)?, ctx)?)),
            "boolean" => Value::Bool(self.boolean(self.eval(expect_arg(args, name, 0)?, ctx)?)),
            "number" => {
                let value = match args.first() {
                    Some(expr) => self.eval(expr, ctx)?,
                    None => Value::Str(self.string_value(ctx.node)),
                };
                Value::Num(self.number(value))
            }
            "string" => {
                let value = match args.first() {
                    Some(expr) => self.eval(expr, ctx)?,
                    None => Value::Str(self.string_value(ctx.node)),
                };
                Value::Str(self.display(&value))
            }
            "string-length" => {
                let value = match args.first() {
                    Some(expr) => self.eval(expr, ctx)?,
                    None => Value::Str(self.string_value(ctx.node)),
                };
                Value::Num(self.display(&value).chars().count() as f64)
            }
            "contains" => {
                let haystack = self.display(&arg(0)?);
                let needle = self.display(&arg(1)?);
                Value::Bool(haystack.contains(&needle))
            }
            "starts-with" => {
                let value = self.display(&arg(0)?);
                let prefix = self.display(&arg(1)?);
                Value::Bool(value.starts_with(&prefix))
            }
            "ends-with" => {
                let value = self.display(&arg(0)?);
                let suffix = self.display(&arg(1)?);
                Value::Bool(value.ends_with(&suffix))
            }
            "substring-before" => {
                let value = self.display(&arg(0)?);
                let needle = self.display(&arg(1)?);
                Value::Str(match value.find(&needle) {
                    Some(index) => value[..index].to_string(),
                    None => String::new(),
                })
            }
            "substring-after" => {
                let value = self.display(&arg(0)?);
                let needle = self.display(&arg(1)?);
                Value::Str(match value.find(&needle) {
                    Some(index) => value[index + needle.len()..].to_string(),
                    None => String::new(),
                })
            }
            "substring" => {
                let value = self.display(&arg(0)?);
                let start = self.number(arg(1)?).round() as i64;
                let chars: Vec<char> = value.chars().collect();
                let from = (start - 1).max(0) as usize;
                let to = match args.get(2) {
                    Some(expr) => {
                        let length = self.number(self.eval(expr, ctx)?).round() as i64;
                        (start - 1 + length).max(0) as usize
                    }
                    None => chars.len(),
                };
                let to = to.min(chars.len());
                if from >= chars.len() {
                    Value::Str(String::new())
                } else {
                    Value::Str(chars[from..to].iter().collect())
                }
            }
            "translate" => {
                let value = self.display(&arg(0)?);
                let from: Vec<char> = self.display(&arg(1)?).chars().collect();
                let to: Vec<char> = self.display(&arg(2)?).chars().collect();
                Value::Str(
                    value
                        .chars()
                        .filter_map(|ch| match from.iter().position(|value| *value == ch) {
                            Some(index) => to.get(index).copied().or(None).map(String::from),
                            None => Some(ch.to_string()),
                        })
                        .collect(),
                )
            }
            "normalize-space" => {
                let value = match args.first() {
                    Some(expr) => self.display(&self.eval(expr, ctx)?),
                    None => self.string_value(ctx.node),
                };
                Value::Str(value.split_whitespace().collect::<Vec<_>>().join(" "))
            }
            "concat" => {
                let mut out = String::new();
                for index in 0..args.len() {
                    out.push_str(&self.display(&arg(index)?));
                }
                Value::Str(out)
            }
            "count" => Value::Num(self.nodes_value(arg(0)?)?.len() as f64),
            "last" => Value::Num(ctx.size as f64),
            "position" => Value::Num(ctx.position as f64),
            "name" | "local-name" => Value::Str(match args.first() {
                Some(expr) => match self.eval(expr, ctx)? {
                    Value::Nodes(items) => items
                        .first()
                        .map(|item| self.node_name(*item))
                        .unwrap_or_default(),
                    _ => String::new(),
                },
                None => self.node_name(ctx.node),
            }),
            other => bail!("unsupported XPath function: {other}()"),
        })
    }

    fn node_name(&self, item: Item<'a>) -> String {
        match item {
            Item::Attr { name, .. } => name.to_string(),
            Item::Node(node) => node
                .value()
                .as_element()
                .map(|element| element.name().to_string())
                .unwrap_or_default(),
        }
    }

    fn nodes_value(&self, value: Value<'a>) -> Result<Vec<Item<'a>>> {
        match value {
            Value::Nodes(items) => Ok(items),
            _ => bail!("XPath expression must return a node-set"),
        }
    }

    fn boolean(&self, value: Value<'a>) -> bool {
        match value {
            Value::Nodes(items) => !items.is_empty(),
            Value::Str(text) => !text.is_empty(),
            Value::Num(number) => number != 0.0 && !number.is_nan(),
            Value::Bool(flag) => flag,
        }
    }

    fn number(&self, value: Value<'a>) -> f64 {
        match value {
            Value::Num(number) => number,
            Value::Bool(flag) => {
                if flag {
                    1.0
                } else {
                    0.0
                }
            }
            Value::Str(text) => text.trim().parse().unwrap_or(f64::NAN),
            Value::Nodes(items) => items
                .first()
                .map(|item| self.string_value(*item))
                .map(|text| text.trim().parse().unwrap_or(f64::NAN))
                .unwrap_or(f64::NAN),
        }
    }

    fn display(&self, value: &Value<'a>) -> String {
        match value {
            Value::Str(text) => text.clone(),
            Value::Num(number) => format_number(*number),
            Value::Bool(flag) => flag.to_string(),
            Value::Nodes(items) => items
                .first()
                .map(|item| self.string_value(*item))
                .unwrap_or_default(),
        }
    }

    fn compare(&self, op: CmpOp, left: &Value<'a>, right: &Value<'a>) -> bool {
        match op {
            CmpOp::Eq => self.equal(left, right),
            CmpOp::Ne => self.not_equal(left, right),
            _ => {
                let left = self.number_value(left);
                let right = self.number_value(right);
                match op {
                    CmpOp::Lt => left < right,
                    CmpOp::Le => left <= right,
                    CmpOp::Gt => left > right,
                    CmpOp::Ge => left >= right,
                    _ => unreachable!(),
                }
            }
        }
    }

    fn number_value(&self, value: &Value<'a>) -> f64 {
        match value {
            Value::Nodes(items) => items
                .first()
                .map(|item| self.string_value(*item))
                .map(|text| text.trim().parse().unwrap_or(f64::NAN))
                .unwrap_or(f64::NAN),
            Value::Str(text) => text.trim().parse().unwrap_or(f64::NAN),
            Value::Num(number) => *number,
            Value::Bool(flag) => {
                if *flag {
                    1.0
                } else {
                    0.0
                }
            }
        }
    }

    fn equal(&self, left: &Value<'a>, right: &Value<'a>) -> bool {
        match (left, right) {
            (Value::Nodes(a), Value::Nodes(b)) => {
                let values_a: Vec<String> = a.iter().map(|item| self.string_value(*item)).collect();
                let values_b: Vec<String> = b.iter().map(|item| self.string_value(*item)).collect();
                values_a.iter().any(|x| values_b.iter().any(|y| x == y))
            }
            (Value::Nodes(items), other) | (other, Value::Nodes(items)) => {
                self.nodes_equal(items, other)
            }
            (Value::Bool(_), _) | (_, Value::Bool(_)) => self.truthy(left) == self.truthy(right),
            (Value::Num(_), _) | (_, Value::Num(_)) => {
                self.number_value(left) == self.number_value(right)
            }
            _ => self.display(left) == self.display(right),
        }
    }

    fn not_equal(&self, left: &Value<'a>, right: &Value<'a>) -> bool {
        match (left, right) {
            (Value::Nodes(a), Value::Nodes(b)) => {
                let values_a: Vec<String> = a.iter().map(|item| self.string_value(*item)).collect();
                let values_b: Vec<String> = b.iter().map(|item| self.string_value(*item)).collect();
                values_a.iter().any(|x| values_b.iter().any(|y| x != y))
            }
            (Value::Nodes(items), other) | (other, Value::Nodes(items)) => {
                self.nodes_not_equal(items, other)
            }
            _ => !self.equal(left, right),
        }
    }

    fn nodes_equal(&self, items: &[Item<'a>], other: &Value<'a>) -> bool {
        match other {
            Value::Bool(_) => {
                let left = Value::Nodes(items.to_vec());
                self.truthy(&left) == self.truthy(other)
            }
            Value::Num(number) => items.iter().any(|item| {
                self.string_value(*item)
                    .trim()
                    .parse::<f64>()
                    .map(|value| value == *number)
                    .unwrap_or(false)
            }),
            _ => {
                let target = self.display(other);
                items.iter().any(|item| self.string_value(*item) == target)
            }
        }
    }

    fn nodes_not_equal(&self, items: &[Item<'a>], other: &Value<'a>) -> bool {
        match other {
            Value::Bool(_) => {
                let left = Value::Nodes(items.to_vec());
                self.truthy(&left) != self.truthy(other)
            }
            Value::Num(number) => items.iter().any(|item| {
                self.string_value(*item)
                    .trim()
                    .parse::<f64>()
                    .map(|value| value != *number)
                    .unwrap_or(true)
            }),
            _ => {
                let target = self.display(other);
                items.iter().any(|item| self.string_value(*item) != target)
            }
        }
    }

    fn truthy(&self, value: &Value<'a>) -> bool {
        match value {
            Value::Nodes(items) => !items.is_empty(),
            Value::Str(text) => !text.is_empty(),
            Value::Num(number) => *number != 0.0 && !number.is_nan(),
            Value::Bool(flag) => *flag,
        }
    }

    fn string_value(&self, item: Item<'a>) -> String {
        match item {
            Item::Attr { owner, name } => owner
                .value()
                .as_element()
                .and_then(|element| element.attr(name))
                .unwrap_or("")
                .to_string(),
            Item::Node(node) => match node.value() {
                Node::Text(text) => text.text.to_string(),
                Node::Comment(comment) => comment.comment.to_string(),
                Node::Element(_) | Node::Document | Node::Fragment => {
                    let mut out = String::new();
                    for descendant in node.descendants() {
                        if let Node::Text(text) = descendant.value() {
                            out.push_str(&text.text);
                        }
                    }
                    out
                }
                _ => String::new(),
            },
        }
    }

    fn serialize(&self, item: &Item<'a>) -> JsonValue {
        match item {
            Item::Attr { owner, name } => {
                let value = owner
                    .value()
                    .as_element()
                    .and_then(|element| element.attr(name))
                    .unwrap_or("");
                json!({
                    "kind": "attribute",
                    "name": name,
                    "html": "",
                    "text": value,
                    "attrs": JsonValue::Object(Map::new()),
                })
            }
            Item::Node(node) => {
                let value = node.value();
                let (kind, name) = match value {
                    Node::Element(element) => ("element", element.name()),
                    Node::Text(_) => ("text", ""),
                    Node::Comment(_) => ("comment", ""),
                    Node::Document => ("document", ""),
                    Node::Fragment => ("fragment", ""),
                    _ => ("node", ""),
                };
                let html = if value.is_element() {
                    ElementRef::wrap(*node)
                        .map(|element| element.html())
                        .unwrap_or_default()
                } else {
                    String::new()
                };
                let attrs = if let Node::Element(element) = value {
                    element
                        .attrs()
                        .map(|(key, value)| (key.to_string(), JsonValue::String(value.to_string())))
                        .collect::<Map<_, _>>()
                } else {
                    Map::new()
                };
                json!({
                    "kind": kind,
                    "name": name,
                    "html": html,
                    "text": self.string_value(*item),
                    "attrs": JsonValue::Object(attrs),
                })
            }
        }
    }
}

fn expect_arg<'e>(args: &'e [Expr], name: &str, index: usize) -> Result<&'e Expr> {
    args.get(index)
        .ok_or_else(|| anyhow!("function {name}() expects argument {}", index + 1))
}

fn parent<'a>(item: Item<'a>) -> Option<Item<'a>> {
    match item {
        Item::Node(node) => node.parent().map(Item::Node),
        Item::Attr { owner, .. } => Some(Item::Node(owner)),
    }
}

fn ancestors<'a>(item: Item<'a>, include_self: bool) -> Vec<Item<'a>> {
    let mut out = Vec::new();
    let start = match item {
        Item::Node(node) => {
            if include_self {
                out.push(Item::Node(node));
            }
            node
        }
        Item::Attr { owner, .. } => {
            if include_self {
                out.push(item);
            }
            out.push(Item::Node(owner));
            owner
        }
    };
    let mut current = start.parent();
    while let Some(node) = current {
        out.push(Item::Node(node));
        current = node.parent();
    }
    out
}

fn is_descendant_of<'a>(candidate: NodeRef<'a, Node>, ancestor: NodeRef<'a, Node>) -> bool {
    let mut current = candidate.parent();
    while let Some(node) = current {
        if node.id() == ancestor.id() {
            return true;
        }
        current = node.parent();
    }
    false
}

fn is_ancestor_of<'a>(candidate: NodeRef<'a, Node>, node: NodeRef<'a, Node>) -> bool {
    is_descendant_of(node, candidate)
}

fn format_number(number: f64) -> String {
    if number.is_nan() {
        "NaN".to_string()
    } else if number.is_infinite() {
        if number > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    } else if number.fract() == 0.0 && number.abs() < 1e15 {
        format!("{}", number as i64)
    } else {
        format!("{number}")
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Axis {
    Child,
    SelfNode,
    Parent,
    Attribute,
    Descendant,
    DescendantOrSelf,
    Ancestor,
    AncestorOrSelf,
    FollowingSibling,
    PrecedingSibling,
    Following,
    Preceding,
}

fn axis_from(name: &str) -> Result<Axis> {
    Ok(match name {
        "child" => Axis::Child,
        "self" => Axis::SelfNode,
        "parent" => Axis::Parent,
        "attribute" => Axis::Attribute,
        "descendant" => Axis::Descendant,
        "descendant-or-self" => Axis::DescendantOrSelf,
        "ancestor" => Axis::Ancestor,
        "ancestor-or-self" => Axis::AncestorOrSelf,
        "following-sibling" => Axis::FollowingSibling,
        "preceding-sibling" => Axis::PrecedingSibling,
        "following" => Axis::Following,
        "preceding" => Axis::Preceding,
        other => bail!("unsupported XPath axis: {other}"),
    })
}

// ----------------------------------------------------------------------------
// Parser
// ----------------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Slash,
    DoubleSlash,
    Dot,
    DotDot,
    At,
    Star,
    Pipe,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Dollar,
    Axis(String),
    Name(String),
    Literal(String),
    Number(f64),
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
}

fn tokenize(input: &str) -> Result<Vec<Token>> {
    ensure!(
        input.len() <= MAX_EXPRESSION_BYTES,
        "XPath expression too long"
    );
    let chars: Vec<char> = input.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch.is_whitespace() {
            index += 1;
            continue;
        }
        match ch {
            '/' => {
                if chars.get(index + 1) == Some(&'/') {
                    tokens.push(Token::DoubleSlash);
                    index += 2;
                } else {
                    tokens.push(Token::Slash);
                    index += 1;
                }
            }
            '.' => {
                if chars.get(index + 1) == Some(&'.') {
                    tokens.push(Token::DotDot);
                    index += 2;
                } else {
                    tokens.push(Token::Dot);
                    index += 1;
                }
            }
            '@' => {
                tokens.push(Token::At);
                index += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                index += 1;
            }
            '|' => {
                tokens.push(Token::Pipe);
                index += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                index += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                index += 1;
            }
            '[' => {
                tokens.push(Token::LBracket);
                index += 1;
            }
            ']' => {
                tokens.push(Token::RBracket);
                index += 1;
            }
            ',' => {
                tokens.push(Token::Comma);
                index += 1;
            }
            '$' => {
                tokens.push(Token::Dollar);
                index += 1;
            }
            '=' => {
                tokens.push(Token::Eq);
                index += 1;
            }
            '!' => {
                ensure!(chars.get(index + 1) == Some(&'='), "unexpected '!'");
                tokens.push(Token::Ne);
                index += 2;
            }
            '<' => {
                if chars.get(index + 1) == Some(&'=') {
                    tokens.push(Token::Le);
                    index += 2;
                } else {
                    tokens.push(Token::Lt);
                    index += 1;
                }
            }
            '>' => {
                if chars.get(index + 1) == Some(&'=') {
                    tokens.push(Token::Ge);
                    index += 2;
                } else {
                    tokens.push(Token::Gt);
                    index += 1;
                }
            }
            '+' => {
                tokens.push(Token::Plus);
                index += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                index += 1;
            }
            '\'' | '"' => {
                let quote = ch;
                index += 1;
                let mut value = String::new();
                while index < chars.len() && chars[index] != quote {
                    value.push(chars[index]);
                    index += 1;
                }
                ensure!(index < chars.len(), "unterminated XPath string literal");
                index += 1;
                tokens.push(Token::Literal(value));
            }
            _ if ch.is_ascii_digit() => {
                let start = index;
                while index < chars.len() && chars[index].is_ascii_digit() {
                    index += 1;
                }
                if chars.get(index) == Some(&'.') {
                    index += 1;
                    while index < chars.len() && chars[index].is_ascii_digit() {
                        index += 1;
                    }
                }
                let text: String = chars[start..index].iter().collect();
                tokens.push(Token::Number(
                    text.parse().map_err(|_| anyhow!("invalid number"))?,
                ));
            }
            _ if is_name_start(ch) => {
                let mut name = String::new();
                while index < chars.len() {
                    let current = chars[index];
                    if current == ':' {
                        // A single ':' continues a prefixed name; '::' begins an axis.
                        if chars.get(index + 1) == Some(&':') {
                            break;
                        }
                        name.push(':');
                        index += 1;
                        continue;
                    }
                    if is_name_char(current) {
                        name.push(current);
                        index += 1;
                    } else {
                        break;
                    }
                }
                if chars.get(index) == Some(&':') && chars.get(index + 1) == Some(&':') {
                    index += 2;
                    tokens.push(Token::Axis(name));
                } else {
                    tokens.push(Token::Name(name));
                }
            }
            other => bail!("unexpected XPath character: {other}"),
        }
    }
    Ok(tokens)
}

fn is_name_start(ch: char) -> bool {
    ch.is_alphabetic() || ch == '_'
}

fn is_name_char(ch: char) -> bool {
    ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.')
}

#[derive(Debug)]
enum Expr {
    Or(Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Cmp(CmpOp, Box<Expr>, Box<Expr>),
    Arith(ArithOp, Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Union(Box<Expr>, Box<Expr>),
    Path(Path),
    Filter(Box<Expr>, Vec<Expr>),
    FilterPath(Box<Expr>, Path),
    Literal(String),
    Number(f64),
    Variable(String),
    Func(String, Vec<Expr>),
}

#[derive(Clone, Copy, Debug)]
enum CmpOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Copy, Debug)]
enum ArithOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

#[derive(Debug)]
struct Path {
    absolute: bool,
    steps: Vec<Step>,
}

#[derive(Debug)]
struct Step {
    descendant: bool,
    axis: Axis,
    test: NodeTest,
    predicates: Vec<Expr>,
}

#[derive(Debug)]
enum NodeTest {
    Name(String),
    Wildcard,
    Text,
    Comment,
    Any,
}

fn parse(input: &str) -> Result<Expr> {
    let mut parser = Parser {
        tokens: tokenize(input)?,
        position: 0,
        depth: 0,
    };
    let expr = parser.parse_expr()?;
    ensure!(
        parser.position == parser.tokens.len(),
        "unexpected tokens after XPath expression"
    );
    Ok(expr)
}

struct Parser {
    tokens: Vec<Token>,
    position: usize,
    depth: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.position)
    }

    fn bump(&mut self) -> Option<Token> {
        let token = self.tokens.get(self.position).cloned();
        self.position += 1;
        token
    }

    fn eat(&mut self, token: &Token) -> bool {
        if self.peek() == Some(token) {
            self.position += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, token: &Token) -> Result<()> {
        ensure!(self.eat(token), "expected {token:?} in XPath expression");
        Ok(())
    }

    fn parse_expr(&mut self) -> Result<Expr> {
        self.depth += 1;
        ensure!(
            self.depth <= MAX_NESTING,
            "XPath expression nesting too deep"
        );
        let result = self.parse_or();
        self.depth -= 1;
        result
    }

    fn parse_or(&mut self) -> Result<Expr> {
        let mut left = self.parse_and()?;
        while matches!(self.peek(), Some(Token::Name(name)) if name == "or") {
            self.position += 1;
            left = Expr::Or(Box::new(left), Box::new(self.parse_and()?));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr> {
        let mut left = self.parse_equality()?;
        while matches!(self.peek(), Some(Token::Name(name)) if name == "and") {
            self.position += 1;
            left = Expr::And(Box::new(left), Box::new(self.parse_equality()?));
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr> {
        let mut left = self.parse_relational()?;
        loop {
            let op = match self.peek() {
                Some(Token::Eq) => CmpOp::Eq,
                Some(Token::Ne) => CmpOp::Ne,
                _ => break,
            };
            self.position += 1;
            left = Expr::Cmp(op, Box::new(left), Box::new(self.parse_relational()?));
        }
        Ok(left)
    }

    fn parse_relational(&mut self) -> Result<Expr> {
        let mut left = self.parse_additive()?;
        loop {
            let op = match self.peek() {
                Some(Token::Lt) => CmpOp::Lt,
                Some(Token::Le) => CmpOp::Le,
                Some(Token::Gt) => CmpOp::Gt,
                Some(Token::Ge) => CmpOp::Ge,
                _ => break,
            };
            self.position += 1;
            left = Expr::Cmp(op, Box::new(left), Box::new(self.parse_additive()?));
        }
        Ok(left)
    }

    fn parse_additive(&mut self) -> Result<Expr> {
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match self.peek() {
                Some(Token::Plus) => ArithOp::Add,
                Some(Token::Minus) => ArithOp::Sub,
                _ => break,
            };
            self.position += 1;
            left = Expr::Arith(op, Box::new(left), Box::new(self.parse_multiplicative()?));
        }
        Ok(left)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Token::Star) => ArithOp::Mul,
                Some(Token::Name(name)) if name == "div" => ArithOp::Div,
                Some(Token::Name(name)) if name == "mod" => ArithOp::Mod,
                _ => break,
            };
            self.position += 1;
            left = Expr::Arith(op, Box::new(left), Box::new(self.parse_unary()?));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr> {
        if self.eat(&Token::Minus) {
            return Ok(Expr::Neg(Box::new(self.parse_unary()?)));
        }
        self.parse_union()
    }

    fn parse_union(&mut self) -> Result<Expr> {
        let mut left = self.parse_path_expr()?;
        while self.eat(&Token::Pipe) {
            left = Expr::Union(Box::new(left), Box::new(self.parse_path_expr()?));
        }
        Ok(left)
    }

    fn parse_path_expr(&mut self) -> Result<Expr> {
        if self.starts_location_path() {
            return Ok(Expr::Path(self.parse_location_path()?));
        }
        let mut expr = self.parse_primary()?;
        let mut predicates = Vec::new();
        while self.eat(&Token::LBracket) {
            predicates.push(self.parse_expr()?);
            self.expect(&Token::RBracket)?;
        }
        if !predicates.is_empty() {
            expr = Expr::Filter(Box::new(expr), predicates);
        }
        let mut steps = Vec::new();
        loop {
            let descendant = if self.eat(&Token::DoubleSlash) {
                true
            } else if self.eat(&Token::Slash) {
                false
            } else {
                break;
            };
            steps.push(self.parse_step(descendant)?);
        }
        if !steps.is_empty() {
            ensure!(steps.len() <= MAX_STEPS, "XPath path has too many steps");
            expr = Expr::FilterPath(
                Box::new(expr),
                Path {
                    absolute: false,
                    steps,
                },
            );
        }
        Ok(expr)
    }

    fn starts_location_path(&self) -> bool {
        match self.peek() {
            Some(
                Token::Slash
                | Token::DoubleSlash
                | Token::Dot
                | Token::DotDot
                | Token::At
                | Token::Star
                | Token::Axis(_),
            ) => true,
            Some(Token::Name(name)) => {
                let is_function_call = self.tokens.get(self.position + 1) == Some(&Token::LParen);
                if is_function_call {
                    matches!(
                        name.as_str(),
                        "text" | "node" | "comment" | "processing-instruction"
                    )
                } else {
                    true
                }
            }
            _ => false,
        }
    }

    fn parse_location_path(&mut self) -> Result<Path> {
        let mut absolute = false;
        let mut steps = if self.eat(&Token::Slash) {
            absolute = true;
            if self.at_step_start() {
                vec![self.parse_step(false)?]
            } else {
                Vec::new()
            }
        } else if self.eat(&Token::DoubleSlash) {
            absolute = true;
            vec![self.parse_step(true)?]
        } else {
            vec![self.parse_step(false)?]
        };
        loop {
            let descendant = if self.eat(&Token::DoubleSlash) {
                true
            } else if self.eat(&Token::Slash) {
                false
            } else {
                break;
            };
            steps.push(self.parse_step(descendant)?);
        }
        ensure!(steps.len() <= MAX_STEPS, "XPath path has too many steps");
        Ok(Path { absolute, steps })
    }

    fn at_step_start(&self) -> bool {
        matches!(
            self.peek(),
            Some(
                Token::Dot
                    | Token::DotDot
                    | Token::At
                    | Token::Star
                    | Token::Axis(_)
                    | Token::Name(_)
            )
        )
    }

    fn parse_step(&mut self, descendant: bool) -> Result<Step> {
        let (axis, test) = match self.bump() {
            Some(Token::Axis(name)) => (axis_from(&name)?, self.parse_node_test()?),
            Some(Token::At) => (Axis::Attribute, self.parse_node_test()?),
            Some(Token::DotDot) => (Axis::Parent, NodeTest::Any),
            Some(Token::Dot) => (Axis::SelfNode, NodeTest::Any),
            Some(Token::Star) => (Axis::Child, NodeTest::Wildcard),
            Some(Token::Name(_)) => {
                self.position -= 1;
                (Axis::Child, self.parse_node_test()?)
            }
            _ => bail!("expected an XPath step"),
        };
        let mut predicates = Vec::new();
        while self.eat(&Token::LBracket) {
            predicates.push(self.parse_expr()?);
            self.expect(&Token::RBracket)?;
        }
        Ok(Step {
            descendant,
            axis,
            test,
            predicates,
        })
    }

    fn parse_node_test(&mut self) -> Result<NodeTest> {
        match self.bump() {
            Some(Token::Star) => Ok(NodeTest::Wildcard),
            Some(Token::Name(name)) => {
                if self.eat(&Token::LParen) {
                    let test = match name.as_str() {
                        "text" => NodeTest::Text,
                        "node" => NodeTest::Any,
                        "comment" => NodeTest::Comment,
                        other => bail!("unsupported XPath node test: {other}()"),
                    };
                    self.expect(&Token::RParen)?;
                    Ok(test)
                } else {
                    Ok(NodeTest::Name(name))
                }
            }
            _ => bail!("expected an XPath node test"),
        }
    }

    fn parse_primary(&mut self) -> Result<Expr> {
        match self.bump() {
            Some(Token::Literal(value)) => Ok(Expr::Literal(value)),
            Some(Token::Number(value)) => Ok(Expr::Number(value)),
            Some(Token::Dollar) => match self.bump() {
                Some(Token::Name(name)) => Ok(Expr::Variable(name)),
                _ => bail!("expected a variable name after '$'"),
            },
            Some(Token::LParen) => {
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(expr)
            }
            Some(Token::Name(name)) => {
                self.expect(&Token::LParen)?;
                let mut args = Vec::new();
                if !self.eat(&Token::RParen) {
                    loop {
                        args.push(self.parse_expr()?);
                        if self.eat(&Token::Comma) {
                            continue;
                        }
                        self.expect(&Token::RParen)?;
                        break;
                    }
                }
                Ok(Expr::Func(name, args))
            }
            _ => bail!("expected an XPath expression"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &str = r#"<html><body>
        <div id="content">
            <div class="item">
                <a class="box" href="/v/1"><div class="video-title">First &amp; Title</div></a>
            </div>
            <div class="item">
                <a class="box" href="/v/2"><div class="video-title">Second</div></a>
            </div>
        </div>
        <div class="other">
            <a href="/x">x</a><a href="/y">y</a><a href="/z">z</a>
        </div>
    </body></html>"#;

    fn rows(expression: &str) -> Vec<JsonValue> {
        evaluate(DOC, expression, &BTreeMap::new())
            .unwrap()
            .as_array()
            .unwrap()
            .clone()
    }

    fn texts(expression: &str) -> Vec<String> {
        rows(expression)
            .into_iter()
            .map(|row| row["text"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    fn scalar(expression: &str) -> String {
        let rows = rows(expression);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["kind"], "scalar");
        rows[0]["text"].as_str().unwrap().to_string()
    }

    #[test]
    fn descendant_predicate_matches_structural_classes() {
        let rows = rows(r#"//div[@class="item"]"#);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|row| row["kind"] == "element"));
        assert!(
            rows[0]["html"]
                .as_str()
                .unwrap()
                .contains("First &amp; Title")
        );
    }

    #[test]
    fn variable_can_be_followed_by_location_steps() {
        let mut variables = BTreeMap::new();
        variables.insert("item".to_string(), r#"//div[@class="item"]"#.to_string());
        let value = evaluate(DOC, r#"$item/a/div[@class="video-title"]"#, &variables).unwrap();
        let texts: Vec<_> = value
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["text"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(texts, vec!["First & Title", "Second"]);
    }

    fn texts_of(value: JsonValue) -> Vec<String> {
        value
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["text"].as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn following_sibling_axis_tracks_each_dt_dd_pair_container() {
        // DLsite wraps every label/value pair in its own <dl>, so the matching
        // <dt> has exactly one following <dd> sibling.
        let paired = r#"<html><body>
            <dl><dt>販売日</dt><dd>2020/03/04 00:00</dd></dl>
            <dl><dt>ジャンル</dt><dd><a>Genre A</a></dd></dl>
        </body></html>"#;
        let expr = r#"//dt[text()='販売日' or text()='Release date']/following-sibling::dd"#;
        assert_eq!(
            texts_of(evaluate(paired, expr, &BTreeMap::new()).unwrap()),
            vec!["2020/03/04 00:00"]
        );

        // In a flat <dl> every later <dd> is a following sibling of the first
        // <dt>; plain XPath returns all of them, so the engine must too.
        let flat = r#"<html><body>
            <dl><dt>販売日</dt><dd>2020/03/04 00:00</dd><dt>ジャンル</dt><dd><a>Genre A</a></dd></dl>
        </body></html>"#;
        assert_eq!(
            texts_of(evaluate(flat, expr, &BTreeMap::new()).unwrap()),
            vec!["2020/03/04 00:00", "Genre A"]
        );
    }

    #[test]
    fn relative_variable_fragments_substitute_as_location_steps() {
        let mut variables = BTreeMap::new();
        variables.insert("sibling".to_string(), r#"following-sibling::a"#.to_string());
        let value = evaluate(
            DOC,
            r#"//div[@class="other"]/a[@href="/x"]/$sibling"#,
            &variables,
        )
        .unwrap();
        let texts: Vec<_> = value
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["text"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(texts, vec!["y", "z"]);
    }

    #[test]
    fn attribute_selection_returns_attribute_records() {
        let mut variables = BTreeMap::new();
        variables.insert("item".to_string(), r#"//div[@class="item"]"#.to_string());
        let value = evaluate(DOC, r#"$item/a[@class="box"]/@href"#, &variables).unwrap();
        let rows = value.as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["kind"], "attribute");
        assert_eq!(rows[0]["name"], "href");
        assert_eq!(rows[0]["text"], "/v/1");
        assert_eq!(rows[1]["text"], "/v/2");
    }

    #[test]
    fn following_sibling_axis_orders_document_nodes() {
        let text = texts(r#"//div[@class="other"]/a[@href="/x"]/following-sibling::a"#);
        assert_eq!(text, vec!["y", "z"]);
    }

    #[test]
    fn positional_predicates_support_index_and_last() {
        assert_eq!(
            texts(r#"//div[@class="item"][2]/a/div[@class="video-title"]"#),
            vec!["Second"]
        );
        assert_eq!(
            texts(r#"//div[@class="item"][last()]/a/div[@class="video-title"]"#),
            vec!["Second"]
        );
    }

    #[test]
    fn text_predicate_compares_node_string_value() {
        assert_eq!(
            texts(r#"//div[@class="video-title"][text()="Second"]"#),
            vec!["Second"]
        );
    }

    #[test]
    fn union_merges_and_sorts_node_sets() {
        let rows = rows(r#"//div[@class="item"] | //div[@class="other"]"#);
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["name"], "div");
    }

    #[test]
    fn scalar_functions_render_expected_values() {
        assert_eq!(scalar(r#"count(//div[@class="item"])"#), "2");
        assert_eq!(
            scalar(r#"starts-with(//div[@class="item"][1]/a/@href, "/v/")"#),
            "true"
        );
        assert_eq!(
            scalar(r#"normalize-space(//div[@class="video-title"][1])"#),
            "First & Title"
        );
        assert_eq!(
            scalar(r#"contains(//div[@class="item"][1]/a/@href, "/v/1")"#),
            "true"
        );
    }

    #[test]
    fn unsupported_expressions_fail_loudly() {
        let empty = BTreeMap::new();
        assert!(evaluate(DOC, "unknown-function(//a)", &empty).is_err());
        assert!(evaluate(DOC, "//a/bogus-axis::b", &empty).is_err());
        assert!(evaluate(DOC, "//a[", &empty).is_err());
        assert!(evaluate(DOC, "", &empty).is_err());
    }
}
