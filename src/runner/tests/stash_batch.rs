use super::*;
use std::collections::BTreeMap;

/// Extracts the object literal assigned to `const <name> = ` by scanning for a
/// balanced JSON object. Generated scripts embed these as `JSON.pretty_generate`
/// output, so the contents are valid JSON once the braces are found.
fn object_after(source: &str, marker: &str) -> Option<serde_json::Value> {
    let start = source.find(marker)? + marker.len();
    let bytes = source.as_bytes();
    let mut index = start;
    while bytes
        .get(index)
        .is_some_and(|byte| byte.is_ascii_whitespace())
    {
        index += 1;
    }
    if bytes.get(index) != Some(&b'{') {
        return None;
    }
    let begin = index;
    let mut depth = 0_i32;
    let mut in_string = false;
    let mut escaped = false;
    while index < bytes.len() {
        let byte = bytes[index];
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
        } else {
            match byte {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        let text = &source[begin..=index];
                        return serde_json::from_str(text).ok();
                    }
                }
                _ => {}
            }
        }
        index += 1;
    }
    None
}

fn generated_xpath_sources() -> Vec<(String, String)> {
    let mut sources = Vec::new();
    for entry in fs::read_dir("scripts").unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !name.starts_with("stash_") || !name.ends_with(".js") {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap();
        if source.contains("// Modified: native QuickJS scrapeXPath") {
            sources.push((name.trim_end_matches(".js").to_string(), source));
        }
    }
    sources.sort();
    sources
}

fn as_variables(value: Option<&serde_json::Value>) -> BTreeMap<String, String> {
    value
        .and_then(|value| value.as_object())
        .map(|map| {
            map.iter()
                .map(|(key, value)| (key.clone(), value.as_str().unwrap().to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn check_spec(
    path: &str,
    spec: &serde_json::Value,
    vars: &BTreeMap<String, String>,
    failures: &mut Vec<String>,
) {
    if let Some(selector) = spec.get("selector").and_then(|value| value.as_str())
        && let Err(error) = crate::xpath::evaluate("", selector, vars)
    {
        failures.push(format!("{path}: {selector}: {error}"));
    }
    // A subScraper re-queries the fetched document with the same variables; its
    // selector must parse even though the batch never loads a live page.
    for (index, step) in spec
        .get("post")
        .and_then(|value| value.as_array())
        .into_iter()
        .flatten()
        .enumerate()
    {
        if let Some(nested) = step.get("subScraper") {
            check_spec(
                &format!("{path}.subScraper[{index}]"),
                nested,
                vars,
                failures,
            );
        }
    }
}

fn check_fields(
    id: &str,
    fields: &serde_json::Value,
    vars: &BTreeMap<String, String>,
    failures: &mut Vec<String>,
) {
    for (field, spec) in fields.as_object().unwrap() {
        check_spec(&format!("{id} {field}"), spec, vars, failures);
    }
}

#[test]
fn generated_xpath_selectors_parse_and_evaluate_on_an_empty_document() {
    let sources = generated_xpath_sources();
    assert!(sources.len() >= 190, "unexpected XPath batch size");
    let mut failures = Vec::new();
    for (id, source) in sources {
        if let Some(scenes) = object_after(&source, "const SCENES = ") {
            let scenes = scenes.as_object().unwrap();
            for (name, scene) in scenes {
                if scene.get("action").and_then(|value| value.as_str()) != Some("scrapeXPath") {
                    continue;
                }
                let vars = as_variables(scene.get("variables"));
                let fields = scene
                    .get("fields")
                    .unwrap_or_else(|| panic!("{id}/{name}: missing fields"));
                check_fields(&format!("{id}/{name}"), fields, &vars, &mut failures);
            }
        } else {
            let fields = object_after(&source, "const FIELDS = ")
                .unwrap_or_else(|| panic!("{id}: missing FIELDS or SCENES"));
            let vars = as_variables(object_after(&source, "const VARIABLES = ").as_ref());
            check_fields(&id, &fields, &vars, &mut failures);
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn generated_xpath_scripts_reject_foreign_urls_or_empty_markup() {
    for (id, _) in generated_xpath_sources() {
        let url = fixture_run(
            &id,
            "url",
            json!({"url": "https://foreign.invalid/videos/1"}),
            |_, _| Ok(response(json!("<html><body></body></html>"))),
        );
        assert!(
            url.is_err(),
            "{id} accepted a foreign URL or returned an empty-document record"
        );
        let fragment = fixture_run(
            &id,
            "fragment",
            json!({"filename": "sample-123", "title": "Sample 123"}),
            |_, _| Ok(response(json!("<html><body></body></html>"))),
        );
        assert!(
            fragment.is_err(),
            "{id} returned an empty-document record from a fragment query"
        );
    }
}
