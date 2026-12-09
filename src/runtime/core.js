// Host bridges expose JSON only; providers have no filesystem, process, or Node APIs.
function unwrap(raw) {
  const result = JSON.parse(raw);
  if (result.error) throw new Error(result.error);
  return result.data;
}

// --- WASM 沙箱辅助 -------------------------------------------------------
// 宿主全局 __wasm 只收发 JSON 字符串，所以模块与二进制数据以 base64 传递。
// QuickJS 没有 TextEncoder/atob，这里提供纯 JS 的 UTF-8 + base64 编解码。
const BASE64_ALPHABET = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

export function base64_encode(input) {
  let bytes;
  if (input instanceof Uint8Array) {
    bytes = input;
  } else if (typeof input === "string") {
    const utf8 = [];
    for (const ch of input) {
      const cp = ch.codePointAt(0);
      if (cp < 0x80) utf8.push(cp);
      else if (cp < 0x800) utf8.push(0xc0 | (cp >> 6), 0x80 | (cp & 0x3f));
      else if (cp < 0x10000) utf8.push(0xe0 | (cp >> 12), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
      else utf8.push(0xf0 | (cp >> 18), 0x80 | ((cp >> 12) & 0x3f), 0x80 | ((cp >> 6) & 0x3f), 0x80 | (cp & 0x3f));
    }
    bytes = Uint8Array.from(utf8);
  } else if (Array.isArray(input)) {
    bytes = Uint8Array.from(input);
  } else {
    throw new Error("base64_encode 需要字符串、数字数组或 Uint8Array");
  }
  let out = "";
  for (let i = 0; i < bytes.length; i += 3) {
    const n = (bytes[i] << 16) | ((bytes[i + 1] || 0) << 8) | (bytes[i + 2] || 0);
    out += BASE64_ALPHABET[(n >> 18) & 63];
    out += BASE64_ALPHABET[(n >> 12) & 63];
    out += i + 1 < bytes.length ? BASE64_ALPHABET[(n >> 6) & 63] : "=";
    out += i + 2 < bytes.length ? BASE64_ALPHABET[n & 63] : "=";
  }
  return out;
}

export function base64_decode(text) {
  const clean = String(text).replace(/\s+/g, "");
  if (clean.length % 4 !== 0) throw new Error("base64 长度必须是 4 的倍数");
  const out = [];
  for (let i = 0; i < clean.length; i += 4) {
    const last = i + 4 === clean.length;
    let n = 0;
    let pad = 0;
    for (let j = 0; j < 4; j++) {
      const ch = clean[i + j];
      let value;
      if (ch === "=") {
        if (!last || j < 2) throw new Error("base64 填充位置无效");
        pad += 1;
        value = 0;
      } else {
        value = BASE64_ALPHABET.indexOf(ch);
        if (value < 0) throw new Error(`base64 字符无效: ${JSON.stringify(ch)}`);
      }
      n = (n << 6) | value;
    }
    out.push((n >> 16) & 0xff);
    if (pad < 2) out.push((n >> 8) & 0xff);
    if (pad < 1) out.push(n & 0xff);
  }
  return Uint8Array.from(out);
}

// 在受限的 WASI 沙箱里运行 base64 编码的 WASM 命令模块（默认入口 _start）。
// 返回 { stdout, stderr, stdout_len, stderr_len, exit_code, fuel_left }。
export function wasm_run(module, input = "", options = {}) {
  const source = typeof module === "string" ? module : base64_encode(module);
  const stdin = options.stdin_base64 === true
    ? (typeof input === "string" ? input : base64_encode(input))
    : (input instanceof Uint8Array ? base64_encode(input) : String(input ?? ""));
  return unwrap(__wasm(source, stdin, JSON.stringify(options)));
}

// Run a read-only SQL query against the configured PostgreSQL bridge. Parameters
// are bound positionally ($1..) and returned rows come back as plain objects.
export function sql_query(sql, params = []) {
  const list = Array.isArray(params) ? params : [params];
  return unwrap(__sql(String(sql), JSON.stringify(list)));
}

export const Result = {
  Ok: data => ({ data, error: null }),
  Err: (error, code = "UPSTREAM_INVALID_RESPONSE") => ({ data: null, error: { message: String(error?.message || error), code } }),
};
export class RSSScript { run(ctx) { return this.fetch(ctx); } }

export const cookie_config_schema = {
  type: "object", additionalProperties: false, properties: {
    cookie: { type: "string", title: "站点 Cookie", description: "可选，仅填写该来源站点的 Cookie", writeOnly: true, minLength: 1, maxLength: 16384 },
    user_agent: { type: "string", title: "站点 User-Agent", description: "可选，填写与该 Cookie 匹配的浏览器 User-Agent", writeOnly: true, minLength: 1, maxLength: 512 },
  },
};

export function select(node, selector) {
  return unwrap(__select(typeof node === "string" ? node : node?.html || "", selector));
}
export function field(node, selector) { return clean(select(node, selector)[0]?.text); }
export function attribute(node, selector, name) { return select(node, selector)[0]?.attrs[name] || ""; }
// Controlled XPath 1.0 subset for converted Stash `scrapeXPath` rules. `variables`
// maps `$name` to another expression (Stash `common` selectors). Unsupported
// expressions fail loudly in the host bridge instead of returning empty results.
export function xpath(node, expression, variables = {}) {
  const html = typeof node === "string" ? node : node?.html || "";
  const scope = variables && Object.keys(variables).length ? JSON.stringify(variables) : "";
  return unwrap(__xpath(html, String(expression ?? ""), scope));
}
export function xpath_text(node, expression, variables = {}) {
  return clean(xpath(node, expression, variables)[0]?.text);
}
export function absolute(value, base = "") {
  if (!value) return "";
  return unwrap(__url(String(value).replace(/^\/\//, "https://"), base));
}
export function clean(value) {
  return String(value ?? "").replace(/<[^>]*>/g, "").replace(/&(?:amp|quot|lt|gt|apos|#39|#039|nbsp);/g, entity => ({"&amp;":"&","&quot;":'"',"&lt;":"<","&gt;":">","&apos;":"'","&#39;":"'","&#039;":"'","&nbsp;":" "})[entity]).replace(/\s+/g, " ").trim();
}
export async function http(ctx, url, options = {}) {
  const headers = { ...options.headers };
  if (ctx.config?.cookie && !Object.keys(headers).some(name => name.toLowerCase() === "cookie")) headers.Cookie = ctx.config.cookie;
  if (ctx.config?.user_agent && !Object.keys(headers).some(name => name.toLowerCase() === "user-agent")) headers["User-Agent"] = ctx.config.user_agent;
  const response = unwrap(__fetch(url, JSON.stringify({ ...options, headers })));
  return options.include_headers ? response : response.text;
}
export async function json(ctx, url, options = {}) {
  const text = await http(ctx, url, options);
  try { return JSON.parse(text); } catch { throw new Error("upstream did not return valid JSON"); }
}
// Returns the domain-matched cookie header loaded from COOKIE_FILE for `url`, or
// null. `http()` already replays these automatically; this is for scripts that
// need the raw value (the URL must be an HTTPS:443 host the source declares).
export function cookies_for(url) {
  return unwrap(__cookies(String(url))) ?? null;
}

// HTTP control plane for the persistent sandbox browser. The host owns the
// configured hostname and management token; no upstream fetch or CDP is used.
export class OuterBrowser {
  constructor(options = {}) {
    if (typeof options === "string") options = { hostname: options };
    this.hostname = options.hostname ?? "";
    this.sandbox = options.sandbox ?? "";
  }
  call(operation, args = {}) {
    return unwrap(__outer_browser(JSON.stringify({ hostname: this.hostname, sandbox: this.sandbox }), operation, JSON.stringify(args)));
  }
  health() { return this.call("health"); }
  list_sandboxes() { return this.call("list_sandboxes"); }
  get_sandbox() { return this.call("get_sandbox"); }
  navigate(url, options = {}) { return this.call("navigate", { flaresolverr: 1, ...options, url }); }
  solve(url, options = {}) { return this.call("solve", { ...options, url }); }
  content(options = {}) { return this.call("content", options); }
  screenshot(options = {}) { return this.call("screenshot", options); }
  actions(actions, options = {}) { return this.call("actions", { ...options, actions }); }
  diagnose() { return this.call("diagnose"); }
  cdp_ticket(options = {}) { return this.call("cdp_ticket", options); }
}

// Browser helpers backed by a real CDP browser (`SANDBROWSER_*` or `CDP_URL`).
// They are registered for every script by the HTTP API; calling them without a
// configured browser raises the host error instead of silently falling back to
// `http()`.
export function cdp(method, params = {}, session_id = "") {
  return unwrap(__cdp(String(method), JSON.stringify(params ?? {}), String(session_id ?? "")));
}
export function browser_open(url, options = {}) {
  return unwrap(__browser("open", JSON.stringify({ ...options, url })));
}
export function browser_eval(expression, options = {}) {
  return unwrap(__browser("eval", JSON.stringify({ ...options, expression })));
}
export function browser_cookies(urls) {
  return unwrap(__browser("cookies", JSON.stringify(urls ? { urls } : {})));
}
export function browser_set_cookies(cookies, url = "") {
  return unwrap(__browser("set_cookies", JSON.stringify(url ? { cookies, url } : { cookies })));
}
export function browser_screenshot(options = {}) {
  return unwrap(__browser("screenshot", JSON.stringify(options)));
}
// Solve a challenge (e.g. Cloudflare) for `url` and return the cookies plus the
// User-Agent that set them: `{url, user_agent, cookies}`. With the sandbrowser
// backend this uses its FlareSolverr runtime; a direct CDP endpoint only gets a
// best-effort navigate-and-read.
export function browser_solve(url) {
  return unwrap(__browser("solve", JSON.stringify({ url: String(url) })));
}
// Same shape as `http()` but renders the page in a real browser. `ctx.config`
// cookies and User-Agent are applied unless the script set them explicitly;
// a `Cookie` header becomes a CDP cookie and `User-Agent` becomes a UA override.
export async function browser_http(ctx, url, options = {}) {
  const headers = { ...options.headers };
  if (ctx.config?.cookie && !Object.keys(headers).some(name => name.toLowerCase() === "cookie")) headers.Cookie = ctx.config.cookie;
  if (ctx.config?.user_agent && !Object.keys(headers).some(name => name.toLowerCase() === "user-agent")) headers["User-Agent"] = ctx.config.user_agent;
  const request = { ...options, url, headers: { ...headers } };
  for (const name of Object.keys(headers)) {
    const lower = name.toLowerCase();
    if (lower === "cookie" && request.cookies == null) request.cookies = headers[name];
    if (lower === "user-agent" && request.user_agent == null) request.user_agent = headers[name];
    if (lower === "cookie" || lower === "user-agent") delete request.headers[name];
  }
  const response = unwrap(__browser("source", JSON.stringify(request)));
  return options.include_headers ? response : response.text;
}
export async function browser_json(ctx, url, options = {}) {
  const text = await browser_http(ctx, url, options);
  try { return JSON.parse(text); } catch { throw new Error("upstream did not return valid JSON"); }
}
export function query(values) { return Object.entries(values).map(([key,value]) => encodeURIComponent(key) + "=" + encodeURIComponent(value)).join("&"); }

// GJSON-compatible subset used by converted Stash JSON scrapers. Supports dot
// paths, `|` pipes, `#(cond)` (first) / `#(cond)#` (all) queries, `#` length and
// `#.field` projection, `[a,b]` multi-paths, `{k:p}` object queries, array
// indices, and the `@flatten`, `@reverse`, `@values`, `@tostr` modifiers.
// Unsupported modifiers fail loudly instead of silently returning empty data.
function split_top(text, separator) {
  const parts = [];
  let depth = 0, quote = null, start = 0;
  for (let index = 0; index < text.length; index++) {
    const char = text[index];
    if (quote) { if (char === quote) quote = null; continue; }
    if (char === '"' || char === "'") { quote = char; continue; }
    if (char === "(" || char === "[" || char === "{") { depth++; continue; }
    if (char === ")" || char === "]" || char === "}") { depth--; continue; }
    if (char === separator && depth === 0) { parts.push(text.slice(start, index)); start = index + 1; }
  }
  parts.push(text.slice(start));
  return parts;
}

function tokenize_path(text) {
  return split_top(text, ".").filter(token => token.length);
}

function strip_quotes(text) {
  return (text.startsWith('"') && text.endsWith('"')) || (text.startsWith("'") && text.endsWith("'")) ? text.slice(1, -1) : text;
}

function find_top_colon(text) {
  let depth = 0, quote = null;
  for (let index = 0; index < text.length; index++) {
    const char = text[index];
    if (quote) { if (char === quote) quote = null; continue; }
    if (char === '"' || char === "'") { quote = char; continue; }
    if (char === "(" || char === "[" || char === "{") { depth++; continue; }
    if (char === ")" || char === "]" || char === "}") { depth--; continue; }
    if (char === ":" && depth === 0) return index;
  }
  return -1;
}

function gjson_key(selector) {
  const tokens = tokenize_path(selector).filter(token =>
    token !== "#" && !token.startsWith("#(") && !token.startsWith("@") && !/^\d+$/.test(token));
  return strip_quotes(tokens.length ? tokens[tokens.length - 1] : selector);
}

function gjson_modifier(current, token) {
  switch (token) {
    case "@flatten": {
      if (!Array.isArray(current)) return null;
      const out = [];
      for (const item of current) { if (Array.isArray(item)) out.push(...item); else out.push(item); }
      return out;
    }
    case "@reverse": return Array.isArray(current) ? current.slice().reverse() : null;
    case "@values": return current && typeof current === "object" ? Object.values(current) : null;
    case "@tostr": return typeof current === "string" ? current : JSON.stringify(current);
    default: throw new Error("unsupported GJSON modifier: " + token);
  }
}

function gjson_literal(text) {
  const value = text.trim();
  if ((value.startsWith('"') && value.endsWith('"')) || (value.startsWith("'") && value.endsWith("'"))) return value.slice(1, -1);
  if (value === "null") return null;
  if (value === "true") return true;
  if (value === "false") return false;
  if (/^-?\d+(?:\.\d+)?$/.test(value)) return Number(value);
  return value;
}

function gjson_compare(left, right, operator) {
  if (operator === "==" || operator === "!=") {
    const equal = right === null ? left === null || left === undefined : left !== null && left !== undefined && String(left) === String(right);
    return operator === "==" ? equal : !equal;
  }
  const a = Number(left), b = Number(right);
  if (Number.isNaN(a) || Number.isNaN(b)) return false;
  if (operator === ">") return a > b;
  if (operator === "<") return a < b;
  if (operator === ">=") return a >= b;
  return a <= b;
}

function gjson_condition(element, condition) {
  const operators = ["==", "!=", ">=", "<=", ">", "<"];
  let depth = 0, quote = null, at = -1, operator = null;
  for (let index = 0; index < condition.length && !operator; index++) {
    const char = condition[index];
    if (quote) { if (char === quote) quote = null; continue; }
    if (char === '"' || char === "'") { quote = char; continue; }
    if (char === "(" || char === "[" || char === "{") { depth++; continue; }
    if (char === ")" || char === "]" || char === "}") { depth--; continue; }
    if (depth !== 0) continue;
    for (const candidate of operators) {
      if (condition.startsWith(candidate, index)) { at = index; operator = candidate; break; }
    }
  }
  if (!operator) return false;
  const leftText = condition.slice(0, at).trim();
  const left = leftText ? gjson_eval(element, tokenize_path(leftText), 0) : element;
  return gjson_compare(left, gjson_literal(condition.slice(at + operator.length)), operator);
}

function gjson_property(current, token) {
  if (current === null || current === undefined) return undefined;
  // A property name may be quoted (`{"a.b":x}`); unquote before lookup.
  if (typeof current === "object") {
    const key = strip_quotes(token);
    return Array.isArray(current) && /^\d+$/.test(key) ? current[Number(key)] : current[key];
  }
  return undefined;
}

function gjson_eval(current, tokens, index) {
  if (index >= tokens.length) return current;
  if (current === undefined) current = null;
  if (current === null) return null;
  const token = tokens[index];
  const last = index === tokens.length - 1;
  if (token === "#") {
    if (!Array.isArray(current)) return null;
    return last ? current.length : current.map(element => gjson_eval(element, tokens, index + 1));
  }
  if (token.startsWith("#(")) {
    const multi = token.endsWith(")#");
    const condition = token.slice(2, multi ? -2 : -1);
    if (!Array.isArray(current)) return null;
    const matches = current.filter(element => gjson_condition(element, condition));
    if (multi) return last ? matches : matches.map(element => gjson_eval(element, tokens, index + 1));
    if (!matches.length) return null;
    return last ? matches[0] : gjson_eval(matches[0], tokens, index + 1);
  }
  if (token.startsWith("@")) return gjson_eval(gjson_modifier(current, token), tokens, index + 1);
  if (token.startsWith("[")) {
    const values = split_top(token.slice(1, -1), ",").map(part => {
      const text = part.trim();
      return text ? gjson_eval(current, tokenize_path(text), 0) : null;
    });
    return gjson_eval(values, tokens, index + 1);
  }
  if (token.startsWith("{")) {
    const object = {};
    for (const part of split_top(token.slice(1, -1), ",")) {
      const piece = part.trim();
      if (!piece) continue;
      const colon = find_top_colon(piece);
      const selector = (colon >= 0 ? piece.slice(colon + 1) : piece).trim();
      // Without an explicit `"key":` the key is the last path segment, so
      // `{a,clips.#.title}` yields `{a,title}` (GJSON object shorthand).
      const key = colon >= 0 ? strip_quotes(piece.slice(0, colon).trim()) : gjson_key(selector);
      const value = gjson_eval(current, tokenize_path(selector), 0);
      object[key] = value === undefined ? null : value;
    }
    return gjson_eval(object, tokens, index + 1);
  }
  return gjson_eval(gjson_property(current, token), tokens, index + 1);
}

export function gjson(value, path) {
  const text = String(path ?? "").trim();
  if (!text) return value ?? null;
  let current = value;
  for (const stage of split_top(text, "|")) {
    const expression = stage.trim();
    if (expression) current = gjson_eval(current, tokenize_path(expression), 0);
  }
  if (current === undefined || current === null) return null;
  // Stash consumes GJSON as text: an object result becomes its JSON encoding so
  // a `javascript` post-processor can `JSON.parse` it. Arrays stay arrays.
  if (typeof current === "object" && !Array.isArray(current)) return JSON.stringify(current);
  return current;
}

export function strings(value) {
  const out = [];
  const walk = item => {
    if (item === null || item === undefined || item === "") return;
    if (Array.isArray(item)) item.forEach(walk); else out.push(String(item));
  };
  walk(value);
  return out;
}

export function replace(value, rules) {
  let text = String(value ?? "");
  for (const rule of rules) {
    // Rule flags come from Go/RE2 inline flags (e.g. (?i)=(?s)); always keep g+u.
    const extra = String(rule.flags ?? "").replace(/[gu]/g, "");
    text = text.replace(new RegExp(rule.regex, "gu" + extra), rule.with ?? "");
  }
  return text;
}

// Ports of the `py_common.util` helpers that the imperative rules import. They
// operate on already-parsed JSON so converted scripts never need Python.
function is_plain_object(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
const DIG_MISSING = Symbol("dig missing");
// Nested lookup. Each key is a string/number, or an array whose members are
// tried in order (py_common uses tuples for "first present" fallbacks).
export function dig(value, ...keys) {
  const step = (current, key) => {
    if (current === DIG_MISSING) return DIG_MISSING;
    const candidates = Array.isArray(key) ? key : [key];
    if (is_plain_object(current)) {
      for (const name of candidates) if (Object.hasOwn(current, name)) return current[name];
      return DIG_MISSING;
    }
    if (Array.isArray(current)) {
      for (const index of candidates) {
        if (typeof index === "number" && -current.length <= index && index < current.length) {
          return current[index < 0 ? current.length + index : index];
        }
      }
      return DIG_MISSING;
    }
    return DIG_MISSING;
  };
  let result = value;
  for (const key of keys) {
    result = step(result, key);
    if (result === DIG_MISSING) break;
  }
  return result === DIG_MISSING ? null : result;
}
// Rebuilds a nested object, applying `replacement` to every value under `key`.
// A list under that key has each item replaced individually.
export function replace_all(value, key, replacement) {
  if (!is_plain_object(value)) return value;
  const out = {};
  for (const [name, item] of Object.entries(value)) {
    if (name === key) out[name] = Array.isArray(item) ? item.map(entry => replacement(entry)) : replacement(item);
    else if (is_plain_object(item)) out[name] = replace_all(item, key, replacement);
    else if (Array.isArray(item)) out[name] = item.map(entry => replace_all(entry, key, replacement));
    else out[name] = item;
  }
  return out;
}
// Rebuilds a nested object, applying `replacement` only at the given key path.
export function replace_at(value, keys, replacement) {
  const walk = (current, depth) => {
    if (!is_plain_object(current) || !Object.hasOwn(current, keys[depth])) return current;
    if (depth === keys.length - 1) {
      const item = current[keys[depth]];
      return { ...current, [keys[depth]]: Array.isArray(item) ? item.map(entry => replacement(entry)) : replacement(item) };
    }
    return { ...current, [keys[depth]]: walk(current[keys[depth]], depth + 1) };
  };
  return keys.length ? walk(value, 0) : value;
}
// lodash-style kebab slug used for URLs built from API titles. Approximates the
// Python `AyloAPI/slugger.py` port for the titles the rules emit.
export function slugify(value) {
  const cleaned = String(value ?? "").normalize("NFD").replace(/\p{M}/gu, "").replace(/['’]/g, "");
  const words = cleaned
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/([A-Z]+)([A-Z][a-z])/g, "$1 $2")
    .match(/[\p{L}\p{N}]+/gu) || [];
  return words.join("-").toLowerCase();
}

const MONTHS = { january:1, jan:1, february:2, feb:2, march:3, mar:3, april:4, apr:4, may:5, june:6, jun:6, july:7, jul:7, august:8, aug:8, september:9, sep:9, sept:9, october:10, oct:10, november:11, nov:11, december:12, dec:12 };
const DATE_TOKENS = [
  ["Z07:00", "tz"], ["-0700", "tz"],
  ["2006", "year4"], ["January", "monthfull"], ["Jan", "monthshort"],
  ["15", "hour"], ["04", "minute"], ["05", "second"],
  ["01", "month"], ["06", "year2"], ["02", "day"], ["_2", "dayspace"],
  ["1", "month"], ["2", "day"],
];
const pad = number => String(number).padStart(2, "0");

function date_layout(layout) {
  let pattern = "^";
  const groups = [];
  let index = 0;
  while (index < layout.length) {
    let matched = false;
    for (const [token, kind] of DATE_TOKENS) {
      if (!layout.startsWith(token, index)) continue;
      if (kind === "year4") pattern += "(\\d{4})";
      else if (kind === "year2") pattern += "(\\d{2})";
      else if (kind === "monthfull") pattern += "([A-Za-z]+)";
      else if (kind === "monthshort") pattern += "([A-Za-z]+)\\.?";
      else if (kind === "dayspace") pattern += "(?:\\s?(\\d{1,2}))";
      else if (kind === "month" || kind === "day") pattern += "(\\d{1,2})";
      else if (kind === "hour" || kind === "minute" || kind === "second") pattern += "(\\d{2})";
      else if (kind === "tz") pattern += "([+-]\\d{4}|Z|[+-]\\d{2}:\\d{2})";
      groups.push(kind);
      index += token.length;
      matched = true;
      break;
    }
    if (!matched) {
      pattern += layout[index].replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      index += 1;
    }
  }
  return { pattern: pattern + "$", groups };
}

export function parse_date(value, layout) {
  if (value === null || value === undefined || String(value).trim() === "") return null;
  const text = String(value).trim();
  if (layout === "unix") {
    if (!/^\d+$/.test(text)) throw new Error("date is not a unix timestamp");
    return new Date(Number(text) * 1000).toISOString().slice(0, 10);
  }
  const { pattern, groups } = date_layout(layout);
  const match = new RegExp(pattern).exec(text);
  if (!match) throw new Error("date " + JSON.stringify(text) + " does not match layout " + layout);
  let year = null, month = null, day = 1;
  groups.forEach((kind, index) => {
    const raw = match[index + 1];
    if (kind === "year4") year = Number(raw);
    else if (kind === "year2") { const short = Number(raw); year = short >= 69 ? 1900 + short : 2000 + short; }
    else if (kind === "month") month = Number(raw);
    else if (kind === "day" || kind === "dayspace") day = Number(raw);
    else if (kind === "monthfull" || kind === "monthshort") month = MONTHS[raw.toLowerCase().replace(/\.$/, "")];
  });
  if (!year || !month || !day) throw new Error("layout lacks year, month, or day: " + layout);
  return `${year}-${pad(month)}-${pad(day)}`;
}
// Stash `subtractDays` post-processor: the value is a whole number of days,
// subtracted from today's UTC date to recover an absolute release date.
export function subtract_days(value) {
  const text = String(value ?? "").trim();
  if (!/^\d+$/.test(text)) throw new Error("subtractDays expects a whole number of days");
  const now = new Date();
  const base = Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), now.getUTCDate());
  return new Date(base - Number(text) * 86_400_000).toISOString().slice(0, 10);
}
export function require_array(value, label = "upstream list") {
  if (!Array.isArray(value)) throw new Error(label + " is missing or invalid");
  return value;
}
export function date(value) {
  if (value == null || value === "") return null;
  const match = /^(\d{4}-\d{2}-\d{2})(?:T[^\s]+)?$/.exec(String(value));
  if (!match) throw new Error("date must be YYYY-MM-DD or an ISO timestamp");
  return match[1];
}
export function item(id, name, homepage, extra = {}) {
  if (id == null || !String(id).trim() || !clean(name) || !homepage) throw new Error("upstream item is missing ID, name, or homepage");
  const media_type = extra.media_type || "video";
  if (!["movie", "tv", "video", "music", "book"].includes(media_type)) throw new Error("invalid media_type");
  return {
    ...extra, id: String(id), media_type, homepage: absolute(homepage),
    overview: clean(extra.overview) || null, poster_path: absolute(extra.poster_path) || null,
    backdrop_path: absolute(extra.backdrop_path) || null,
    ...(media_type === "tv"
      ? { name: clean(name), original_name: extra.original_name ?? null, first_air_date: date(extra.first_air_date) }
      : { title: clean(name), original_title: extra.original_title ?? null, release_date: date(extra.release_date) }),
    year: extra.year == null || extra.year === "" ? null : Number(extra.year),
  };
}
export function episode(id, name, homepage, extra = {}) {
  if (id == null || !String(id).trim() || !clean(name) || !homepage) throw new Error("upstream episode is missing ID, name, or homepage");
  return { ...extra, id: String(id), name: clean(name), homepage: absolute(homepage),
    overview: clean(extra.overview) || null, still_path: absolute(extra.still_path) || null,
    air_date: date(extra.air_date), season_number: extra.season_number ?? null };
}
export function credits(names = []) {
  return { cast: require_array(names).map((name,order) => ({ id: null, name: clean(name), character: null, order, profile_path: null })), crew: [] };
}
export function tv_details(summary, episodes, extra = {}) {
  if (summary.media_type !== "tv") throw new Error("tv_details requires a TV summary");
  const season_number = extra.season_number ?? null;
  return { ...summary, ...extra, seasons: episodes.length ? [{
    id: summary.id, name: summary.name, season_number, overview: summary.overview,
    poster_path: summary.poster_path, air_date: summary.first_air_date,
    episode_count: episodes.length, episodes: episodes.map(row => ({ ...row, season_number })),
  }] : [] };
}
export function context(ctx, params = {}) {
  return { ...ctx, params, query: { page: ctx.page || 1 }, log() {} };
}
export function from_result(result) {
  if (result.error) throw new Error(result.error.code + ": " + result.error.message);
  return result.data;
}
export function from_feed(feed, id) {
  const summary = item(id, feed.title.replace(/ · 剧集更新$/, ""), feed.link, {
    overview: feed.description, poster_path: feed.image, media_type: feed.media_type || "tv",
  });
  const warnings = feed.episode_error ? [feed.episode_error] : [];
  if (summary.media_type !== "tv") return { ...summary, warnings };
  const episodes = require_array(feed.items).slice().reverse().map((row,index) => episode(row.id, row.title, row.link, {
    overview: row.description, still_path: row.image, episode_number: index + 1, air_date: row.published,
  }));
  return tv_details(summary, episodes, { warnings });
}
export function match_id(value, pattern, label) {
  const match = pattern.exec(String(value));
  if (!match) throw new Error("invalid " + label);
  return match[1] || match[0];
}
export function check_page(html) {
  const title = field(html, "title");
  if (/just a moment|attention required|age verification|verify (?:your|you are)|验证|驗證|captcha|access denied/i.test(title) || select(html, "#challenge-form, #challenge-error-text").length) throw new Error("upstream requires verification or a valid Cookie");
}

// Site-specific selectors and URL rules live in each replaceable provider module.
export function html_source(options) {
  const { origin, search_path, cards, link, title, id_pattern, detail_path, link_base = origin, fetch: fetch_page } = options;
  // Callers may supply their own page loader (e.g. one that bootstraps cookies
  // through a real browser after a 403); otherwise use the plain HTTP bridge.
  const load = fetch_page || ((ctx, url, opts) => http(ctx, url, opts));
  function local_url(value) {
    const url = absolute(value, link_base);
    if (!url.startsWith(origin + "/")) throw new Error("upstream returned a link for a different source");
    return url;
  }
  function read_item(card) {
    const anchor = select(card, link).find(node => {
      const href = absolute(node.attrs.href, link_base);
      return href.startsWith(origin + "/") && id_pattern.test(href.slice(origin.length));
    });
    if (!anchor) throw new Error("upstream card has no media link");
    const url = local_url(anchor.attrs.href);
    const path = url.slice(origin.length);
    if (!id_pattern.test(path)) throw new Error("upstream media link format changed");
    const image = select(card, "img")[0]?.attrs || {};
    const name = field(card, title) || anchor.attrs.title || image.title || image.alt;
    const cover = image["data-src"] || image["data-original"] || image["data-image"] || image["data-poster"] || image.src;
    return item(path, name, url, { poster_path: absolute(/^data:/i.test(cover || "") ? "" : cover, origin), media_type: options.media_type || "video" });
  }
  return {
    async search(ctx) {
      const response = await load(ctx, origin + search_path(ctx.keyword, ctx.page), {
        headers: { Referer: origin + "/" }, include_headers: true, allow_not_found: !!options.empty_search,
      });
      const html = response.text;
      check_page(html);
      if (options.empty_search) {
        const message = field(html, options.empty_search.selector);
        if (message && options.empty_search.pattern.test(message)) return [];
      }
      if (response.status === 404) throw new Error("upstream returned HTTP 404; search page has no confirmed empty-result marker");
      const rows = select(html, cards);
      if (!rows.length && !/no (?:videos|results|matching)|nothing found|没有(?:找到|相关|影片|视频)|沒有(?:找到|相關|影片|視頻)|搜索结果为空/i.test(clean(html))) throw new Error("upstream search markup changed or requires verification");
      const seen = new Set();
      return rows.map(read_item).filter(row => !seen.has(row.id) && seen.add(row.id));
    },
    async details(ctx) {
      const path = String(ctx.id).startsWith(origin + "/") ? ctx.id.slice(origin.length) : String(ctx.id);
      if (!id_pattern.test(path)) throw new Error("invalid media ID; use the id returned by search");
      const url = local_url(detail_path ? detail_path(path) : path);
      const html = await load(ctx, url, { headers: { Referer: origin + "/" } });
      check_page(html);
      const structured = [];
      function collect(value) {
        if (Array.isArray(value)) value.forEach(collect);
        else if (value && typeof value === "object") { structured.push(value); if (value["@graph"]) collect(value["@graph"]); }
      }
      for (const node of select(html, 'script[type="application/ld+json"]')) {
        try { collect(JSON.parse(node.text)); } catch { /* Other metadata can still identify the film. */ }
      }
      const movie = structured.find(row => ["VideoObject", "Movie", "TVSeries"].includes(row["@type"])) || {};
      const name = movie.name || attribute(html, 'meta[property="og:title"]', "content") || field(html, options.detail_title || "h1, #video_title h3");
      if (!name) throw new Error("upstream detail page has no identifiable media title");
      const image = movie.thumbnailUrl || movie.image || attribute(html, 'meta[property="og:image"]', "content") || attribute(html, "#video_jacket_img, .bigImage img", "src");
      const media_type = movie["@type"] === "TVSeries" ? "tv" : movie["@type"] === "Movie" ? "movie" : options.media_type || "video";
      const published = date(movie.uploadDate || movie.datePublished || field(html, "#video_date .text"));
      const summary = item(path, name, url, {
        media_type, overview: clean(movie.description || attribute(html, 'meta[name="description"], meta[property="og:description"]', "content")),
        poster_path: absolute(Array.isArray(image) ? image[0] : typeof image === "object" ? image?.url : image, origin),
        ...(media_type === "tv" ? { first_air_date: published } : { release_date: published }),
        credits: credits(select(html, options.actors || ".star-name a, .performer-container a, .cast a").map(node => clean(node.text)).filter(Boolean)),
      });
      return media_type === "tv" ? tv_details(summary, []) : summary;
    },
  };
}

// Small compatibility surface for the metadata parsers adapted from findrss-scripts.
export const utils = {
  plain_text: clean,
  identity(value) { return typeof value === "number" && !Number.isSafeInteger(value) ? Result.Err("unsafe numeric ID") : value == null ? Result.Err("missing ID") : Result.Ok(String(value)); },
  absolute_url(value, base) { try { return Result.Ok(absolute(value, base)); } catch(error) { return Result.Err(error); } },
  timestamp(value) {
    if (!value) return Result.Ok(null);
    const date = new Date(value);
    return Number.isNaN(date.getTime()) ? Result.Err("invalid upstream date") : Result.Ok(date.toISOString());
  },
  async request_text(ctx, url, options) { try { return Result.Ok(await http(ctx, url, options)); } catch(error) { return Result.Err(error); } },
  async request_json(ctx, url, options) { try { return Result.Ok(await json(ctx, url, options)); } catch(error) { return Result.Err(error); } },
};

// Shared port of the upstream AyloAPI Python client (`scrapers/AyloAPI/scrape.py`)
// used by the 35 project1service.com network scrapers. Each site script supplies a
// config object (`search` domain labels plus optional postprocess/filter functions)
// and the helpers below perform token discovery, API calls, conversion to the
// upstream Stash record shape, and finally the native media/performer/gallery model.
const AYLO_API = "https://site-api.project1service.com";
const AYLO_UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:79.0) Gecko/20100101 Firefox/79.0";
// Tag IDs that Aylo labels neutrally but are gender-specific in practice.
const AYLO_TAGS = {
  90:"Athletic Woman",107:"White Woman",112:"Black Woman",113:"European Woman",121:"Latina Woman",
  125:"Black Hair (Female)",126:"Blond Hair (Female)",127:"Brown Hair (Female)",128:"Red Hair (Female)",
  215:"Rimming Him",274:"Rimming Her",374:"Black Man",376:"European Man",377:"Latino Man",378:"White Man",
  379:"Black Hair (Male)",380:"Blond Hair (Male)",381:"Brown Hair (Male)",383:"Red Hair (Male)",
  385:"Shaved Head",386:"Short Hair (Male)",
};
const AYLO_GENDERS = new Set(["male","female","transgender_male","transgender_female","intersex","non_binary","unknown"]);

function aylo_date(value) {
  if (value == null || value === "") return null;
  const match = /^(\d{4}-\d{2}-\d{2})/.exec(String(value));
  return match ? match[1] : null;
}
function aylo_unescape(value) {
  return String(value ?? "").replace(/&(#x?[0-9a-fA-F]+|[a-zA-Z]+);/g, (match, body) => {
    if (body[0] === "#") {
      const code = body[1] === "x" || body[1] === "X" ? parseInt(body.slice(2), 16) : parseInt(body.slice(1), 10);
      return Number.isFinite(code) ? String.fromCodePoint(code) : match;
    }
    const named = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " };
    return Object.hasOwn(named, body) ? named[body] : match;
  });
}
function aylo_site(url) {
  const resolved = absolute(String(url));
  const match = /^https?:\/\/([^/?#]+)/i.exec(resolved);
  if (!match) throw new Error("无效的来源链接");
  const host = match[1].replace(/^[^@]*@/, "").replace(/:\d+$/, "").toLowerCase();
  const parts = host.split(".");
  return parts.length > 1 ? parts[parts.length - 2] : host;
}
function aylo_full_size(image) { return String(image ?? "").replace(/\/m=[^/]+/, ""); }
function aylo_country(birth_place) {
  const value = String(birth_place ?? "").trim();
  if (!value) return null;
  const parts = value.split(",").map(part => part.trim()).filter(Boolean);
  const country = parts.length ? parts[parts.length - 1] : value;
  return country ? country.slice(0, 128) : null;
}
function aylo_gender(value) {
  if (!value) return null;
  const normalized = String(value).trim().toLowerCase().replace(/[\s-]+/g, "_");
  return AYLO_GENDERS.has(normalized) ? normalized : null;
}
function aylo_construct_url(obj) {
  if (!obj || obj.brand == null || obj.brand === "leviproductions") return null;
  if (obj.id == null || !obj.type || !obj.title) return null;
  return `https://www.${obj.brand}.com/${obj.type}/${obj.id}/${slugify(obj.title)}`;
}
function aylo_construct_performer_url(obj, site) {
  if (obj.id == null || !obj.name) return null;
  return `https://www.${site}.com/model/${obj.id}/${slugify(obj.name)}`;
}
function aylo_get_studio(obj) {
  const studio = String(dig(obj, "collections", 0, "name") || "").trim();
  const parent = String(dig(obj, "brandMeta", ["displayName", "name", "shortName"]) || "").trim();
  if (studio) return parent && parent.toLowerCase() !== studio.toLowerCase() ? { name: studio, parent: { name: parent } } : { name: studio };
  return parent ? { name: parent } : null;
}
function aylo_to_tag(obj) {
  const name = Object.hasOwn(AYLO_TAGS, String(obj.id)) ? AYLO_TAGS[String(obj.id)] : String(obj.name ?? "");
  return { name: name.trim() };
}
function aylo_to_tags(obj) {
  const tags = Array.isArray(obj.tags) ? obj.tags : [];
  return tags
    .filter(tag => tag && (tag.name != null || Object.hasOwn(AYLO_TAGS, String(tag.id))))
    .map(aylo_to_tag)
    .filter(tag => tag.name);
}
function aylo_to_performer(performer, site) {
  if (performer.brand != null && !["actorsandtags", "phpactors"].includes(performer.brand)) throw new Error("Aylo 返回的演员数据无效");
  const name = String(performer.name ?? "").trim();
  if (!name) throw new Error("Aylo 演员缺少名称");
  const out = { name, gender: performer.gender ?? null };
  const aliases = (performer.aliases || []).filter(alias => alias && alias.toLowerCase() !== name.toLowerCase());
  if (aliases.length) out.aliases = aliases.join(", ");
  if (performer.bio) out.details = performer.bio;
  const height = Number(performer.height);
  if (height && height > 5) out.height = String(Math.round(height * 2.54));
  const weight = Number(performer.weight);
  if (weight) out.weight = String(Math.round(weight / 2.205));
  if (performer.birthday) { const birth = aylo_date(performer.birthday); if (birth) out.birthdate = birth; }
  if (performer.birthPlace) { const country = aylo_country(performer.birthPlace); if (country) out.country = country; }
  if (performer.measurements) out.measurements = performer.measurements;
  const images = dig(performer, "images", "master_profile") || {};
  const urls = [];
  for (const alt of Object.values(images)) {
    const url = dig(alt, ["xx", "xl", "lg", "md", "sm"], "url");
    if (url) urls.push(url);
  }
  if (urls.length) out.images = urls;
  const tags = aylo_to_tags(performer);
  if (tags.length) out.tags = tags;
  if (site) { const url = aylo_construct_performer_url(performer, site); if (url) out.urls = [url]; }
  return out;
}
function aylo_to_group(group) {
  if (!["movie", "serie"].includes(group.type)) throw new Error("Aylo 条目不是影片或剧集");
  const out = { name: String(group.title ?? "").trim() };
  const url = aylo_construct_url(group); if (url) out.urls = [url];
  if (group.description) out.synopsis = group.description;
  const cover = dig(group, "images", "cover", 0, "xx", "url");
  const poster = dig(group, "images", "poster", 0, "xx", "url");
  if (cover) out.front_image = aylo_full_size(cover); else if (poster) out.front_image = aylo_full_size(poster);
  if (group.dateReleased) { const date = aylo_date(group.dateReleased); if (date) out.date = date; }
  const studio = aylo_get_studio(group); if (studio) out.studio = studio;
  return out;
}
function aylo_to_scene(scene) {
  if (scene.type !== "scene") throw new Error("Aylo 返回的条目不是场景");
  const title = String(scene.title ?? "").trim();
  if (!title) throw new Error("Aylo 场景缺少标题");
  const out = {
    title, code: String(scene.id), date: aylo_date(scene.dateReleased),
    performers: (scene.actors || []).map(actor => aylo_to_performer(actor, scene.brand)),
    tags: aylo_to_tags(scene),
  };
  const url = aylo_construct_url(scene); if (url) out.urls = [url];
  let details = dig(scene, "description") || dig(scene, "parent", "description");
  if (details) {
    out.details = aylo_unescape(String(details)).split("\n")
      .map(line => line.trim().split(/\s+/).filter(Boolean).join(" ")).join("\n");
  }
  const image = dig(scene, "images", ["poster", "poster_fallback"], 0, ["xx", "xl", "lg", "md", "sm", "xs"], "url");
  if (image) out.image = aylo_full_size(image);
  const length = Number(dig(scene, "videos", "mediabook", "length"));
  if (length && length >= 10) out.duration = length;
  if (["movie", "serie"].includes(dig(scene, "parent", "type"))) out.groups = [aylo_to_group(scene.parent)];
  const studio = aylo_get_studio(scene); if (studio) out.studio = studio;
  return out;
}
function aylo_to_gallery(scene) {
  return {
    title: scene.title || null, code: scene.code || null, details: scene.details || null,
    urls: scene.urls || null, date: scene.date || null, studio: scene.studio || null,
    tags: scene.tags && scene.tags.length ? scene.tags : null,
    performers: scene.performers && scene.performers.length ? scene.performers : null,
  };
}

// Native model mappers: stash-shaped record -> TMDB-style / performer / gallery model.
function aylo_to_media(scene) {
  const homepage = (scene.urls && scene.urls[0]) || "";
  const extra = {
    media_type: "video", catalog_number: scene.code || null,
    overview: scene.details || null, release_date: scene.date || null,
    poster_path: scene.image || null, runtime: scene.duration || null,
    genres: (scene.tags || []).map(tag => ({ id: null, name: tag.name })),
    production_companies: scene.studio ? [{ id: null, name: scene.studio.name, logo_path: null, origin_country: null }] : [],
    credits: {
      cast: (scene.performers || []).map((performer, order) => ({
        id: null, name: performer.name, order, character: null,
        profile_path: (performer.images && performer.images[0]) || null,
      })),
      crew: [],
    },
  };
  return item(scene.code || homepage, scene.title, homepage, extra);
}
function aylo_to_gallery_details(scene) {
  return {
    id: String(scene.code || (scene.urls && scene.urls[0]) || scene.title),
    title: scene.title || null,
    homepage: (scene.urls && scene.urls[0]) || null,
    overview: scene.details || null,
    image: scene.image || null,
    date: scene.date || null,
    studio: scene.studio ? scene.studio.name : null,
    tags: (scene.tags || []).map(tag => tag.name),
    performer_ids: [],
    performers: (scene.performers || []).map(performer => ({
      id: null, name: performer.name, image: (performer.images && performer.images[0]) || null,
    })),
    warnings: [],
  };
}
function aylo_to_performer_details(performer) {
  return {
    id: String(performer.id ?? (performer.urls && performer.urls[0]) ?? performer.name),
    name: performer.name,
    aliases: performer.aliases ? String(performer.aliases).split(", ").filter(Boolean) : [],
    urls: performer.urls || [],
    image: (performer.images && performer.images[0]) || null,
    gender: aylo_gender(performer.gender),
    birth_date: performer.birthdate || null,
    country: performer.country || null,
    height: performer.height ? Number(performer.height) || null : null,
    weight: performer.weight ? Number(performer.weight) || null : null,
    measurements: performer.measurements || null,
    overview: performer.details || null,
    warnings: [],
  };
}

// difflib.SequenceMatcher.ratio approximation via longest common subsequence.
function aylo_similarity(left, right) {
  const a = String(left ?? "").toLowerCase();
  const b = String(right ?? "").toLowerCase();
  if (!a.length || !b.length) return a.length === b.length ? 1 : 0;
  let previous = new Array(b.length + 1).fill(0);
  let current = new Array(b.length + 1).fill(0);
  for (let i = 1; i <= a.length; i++) {
    for (let j = 1; j <= b.length; j++) {
      current[j] = a[i - 1] === b[j - 1] ? previous[j - 1] + 1 : Math.max(previous[j], current[j - 1]);
    }
    [previous, current] = [current, previous];
  }
  return Math.round((2 * previous[b.length]) / (a.length + b.length) * 1000) / 1000;
}

async function aylo_token(ctx, domain, cache) {
  if (cache.has(domain)) return cache.get(domain);
  const response = await http(ctx, `https://www.${domain}.com`, {
    headers: { "User-Agent": AYLO_UA }, include_headers: true, allow_not_found: true,
  });
  let token = null;
  for (const [name, value] of response.headers || []) {
    if (String(name).toLowerCase() !== "set-cookie") continue;
    const match = /(?:^|;\s*)instance_token=([^;]+)/.exec(String(value));
    if (match) { token = match[1]; break; }
  }
  if (!token) {
    const match = /"jwt":"(eyJ[^"]+)"/.exec(response.text || "");
    if (match) token = match[1];
  }
  if (!token) throw new Error(`无法从 ${domain} 取得 Aylo 实例令牌`);
  cache.set(domain, token);
  return token;
}
async function aylo_api(ctx, url, domain, cache) {
  const token = await aylo_token(ctx, domain, cache);
  const text = await http(ctx, url, {
    headers: { Instance: token, "User-Agent": AYLO_UA, Origin: `https://${domain}`, Referer: `https://${domain}` },
    allow_not_found: true,
  });
  let body;
  try { body = JSON.parse(text); } catch { throw new Error("Aylo API 未返回 JSON"); }
  if (!body || typeof body !== "object" || Array.isArray(body) || !Object.hasOwn(body, "result")) return null;
  return body.result;
}
function aylo_apply(post, value, raw) { return post ? post(value, raw) || value : value; }
function aylo_first(value, config) { return config && config.redirect ? config.redirect(value) : value; }

async function aylo_release(ctx, target, config) {
  const match = /(\d+)/.exec(target);
  if (!match) throw new Error("无法从链接解析场景 ID，请确认链接来自该来源站点");
  const raw = await aylo_api(ctx, `${AYLO_API}/v2/releases/${match[1]}`, aylo_site(target), new Map());
  if (!raw) throw new Error("上游未返回场景数据");
  const scene = raw.type !== "scene" && dig(raw, "parent", "type") === "scene" ? raw.parent : raw;
  return aylo_apply(config.scene, aylo_to_scene(scene), scene);
}
async function aylo_scene_from_url(ctx, url, config) {
  const target = aylo_first(String(url ?? "").trim(), config);
  try {
    return await aylo_release(ctx, target, config);
  } catch (error) {
    // Some network sites only expose cross-listed scenes through the shared hub token.
    if (!config.hub) throw error;
    const hub = target.replace(/\/\/[^/]+/, `//www.${config.hub}.com`);
    if (hub === target) throw error;
    return aylo_release(ctx, hub, config);
  }
}
async function aylo_find_scene(ctx, query, config) {
  const minimum = config.minimumRatio ?? 0.75;
  const cache = new Map();
  const url = `${AYLO_API}/v2/releases?search=${encodeURIComponent(query)}&type=scene`;
  for (const domain of config.search || []) {
    let list;
    try { list = await aylo_api(ctx, url, domain, cache); } catch { continue; }
    if (!list || !list.length) continue;
    let best = null, ratio = -1;
    for (const candidate of list) {
      const score = aylo_similarity(query, String(candidate.title ?? ""));
      if (score > ratio) { ratio = score; best = candidate; }
    }
    if (!best || ratio < minimum) continue;
    try { return aylo_apply(config.scene, aylo_to_scene(best), best); } catch { continue; }
  }
  return null;
}
async function aylo_find_performer(ctx, query, config) {
  const minimum = config.performerRatio ?? 0.9;
  const cache = new Map();
  const url = `${AYLO_API}/v1/actors?search=${encodeURIComponent(query)}`;
  for (const domain of config.search || []) {
    let list;
    try { list = await aylo_api(ctx, url, domain, cache); } catch { continue; }
    if (!list || !list.length) continue;
    let best = null, ratio = -1;
    for (const candidate of list) {
      const score = aylo_similarity(query, String(candidate.name ?? ""));
      if (score > ratio) { ratio = score; best = candidate; }
    }
    if (!best || ratio < minimum) continue;
    try { return aylo_apply(config.performer, aylo_to_performer(best, domain), best); } catch { continue; }
  }
  return null;
}

export const aylo = {
  async scene_url(ctx, config) {
    return aylo_to_media(await aylo_scene_from_url(ctx, ctx.url, config));
  },
  async gallery_url(ctx, config) {
    return aylo_to_gallery_details(aylo_to_gallery(await aylo_scene_from_url(ctx, ctx.url, config)));
  },
  async performer_url(ctx, config) {
    const target = aylo_first(String(ctx.url ?? "").trim(), config);
    const match = /(\d+)/.exec(target);
    if (!match) throw new Error("无法从链接解析演员 ID，请确认链接来自该来源站点");
    const raw = await aylo_api(ctx, `${AYLO_API}/v1/actors/${match[1]}`, aylo_site(target), new Map());
    if (!raw) throw new Error("上游未返回演员数据");
    return aylo_to_performer_details(aylo_apply(config.performer, aylo_to_performer(raw), raw));
  },
  async scene_search(ctx, config) {
    const query = String(ctx.keyword ?? "").trim();
    if (!query) throw new Error("搜索关键词不能为空");
    const cache = new Map();
    const url = `${AYLO_API}/v2/releases?search=${encodeURIComponent(query)}&type=scene&limit=10`;
    const found = [], seen = new Set();
    for (const domain of config.search || []) {
      let list;
      try { list = await aylo_api(ctx, url, domain, cache); } catch { continue; }
      if (!list) continue;
      for (const candidate of list) {
        const id = String(candidate?.id ?? "");
        if (!candidate || candidate.type !== "scene" || seen.has(id)) continue;
        seen.add(id);
        let scene;
        try { scene = aylo_apply(config.scene, aylo_to_scene(candidate), candidate); } catch { continue; }
        if (config.filter && !config.filter(scene)) continue;
        if (aylo_similarity(query, scene.title) > 0.5) found.push({ scene, ratio: aylo_similarity(query, scene.title) });
      }
      if (found.length >= 10) break;
    }
    found.sort((left, right) => right.ratio - left.ratio);
    return found.map(entry => { try { return aylo_to_media(entry.scene); } catch { return null; } }).filter(Boolean);
  },
  async performer_search(ctx, config) {
    const query = String(ctx.keyword ?? "").trim();
    if (!query) throw new Error("搜索关键词不能为空");
    const cache = new Map();
    const url = `${AYLO_API}/v1/actors?search=${encodeURIComponent(query)}&limit=10`;
    const found = [], seen = new Set();
    for (const domain of config.search || []) {
      let list;
      try { list = await aylo_api(ctx, url, domain, cache); } catch { continue; }
      if (!list) continue;
      for (const candidate of list) {
        const name = String(candidate?.name ?? "");
        if (!name || seen.has(name)) continue;
        seen.add(name);
        let performer;
        try { performer = aylo_apply(config.performer, aylo_to_performer(candidate, domain), candidate); } catch { continue; }
        if (aylo_similarity(query, name) > 0.5) found.push({ performer, ratio: aylo_similarity(query, name) });
      }
      if (found.length >= 10) break;
    }
    found.sort((left, right) => right.ratio - left.ratio);
    return found.map(entry => aylo_to_performer_details(entry.performer));
  },
  async scene_fragment(ctx, config) {
    const query = String(ctx.title || ctx.filename || ctx.catalog_number || ctx.fingerprint || "").trim();
    if (!query) throw new Error("片段缺少标题或链接");
    const scene = await aylo_find_scene(ctx, query, config);
    if (!scene) throw new Error("未找到匹配的场景");
    if (config.filter && !config.filter(scene)) throw new Error("结果不属于该来源");
    return aylo_to_media(scene);
  },
  async gallery_fragment(ctx, config) {
    const query = String(ctx.title || ctx.filename || ctx.catalog_number || ctx.fingerprint || "").trim();
    if (!query) throw new Error("片段缺少标题或链接");
    const scene = await aylo_find_scene(ctx, query, config);
    if (!scene) throw new Error("未找到匹配的图库");
    if (config.filter && !config.filter(scene)) throw new Error("结果不属于该来源");
    return aylo_to_gallery_details(aylo_to_gallery(scene));
  },
  async performer_fragment(ctx, config) {
    const query = String(ctx.title || ctx.filename || ctx.catalog_number || ctx.fingerprint || "").trim();
    if (!query) throw new Error("片段缺少演员名称或链接");
    const performer = await aylo_find_performer(ctx, query, config);
    if (!performer) throw new Error("未找到匹配的演员");
    return aylo_to_performer_details(performer);
  },
};

// Shared port of the upstream Altwolia Algolia client (`scrapers/Altwolia/scrape.py`)
// used by the 34 sites that run a shared Algolia index. Each site script supplies a
// config object (`site`, `retired` sub-sites, optional postprocess functions) and the
// helpers below discover the Algolia app/key from the site homepage, run the index
// query, convert hits to the upstream Stash record shape, and finally the native
// media/performer/gallery model. The dynamic Algolia host `<app>-dsn.algolia.net` is
// matched through the `*.algolia.net` wildcard domain in each manifest.
const ALTWOLIA_IMAGE_CDN = "https://images03-fame.gammacdn.com";
const ALTWOLIA_TRANSFORM_CDN = "https://transform.gammacdn.com";
const ALTWOLIA_UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:79.0) Gecko/20100101 Firefox/79.0";
const ALTWOLIA_PARTNER_STUDIOS = {
  "3rdDegreeFilms": "3rd Degree", "Addicted2Girls": "Addicted 2 Girls", "AdultTime": "Adult Time",
  "Adulttime": "Adult Time", "ASGmax": "ASGmax Originals", "Chaos Men": "ChaosMen", "Chaosmen": "ChaosMen",
  "Gloryhole": "GloryHole", "Hardx": "HardX", "ZeroToleranceFilms": "Zero Tolerance Films",
};
const ALTWOLIA_NOT_A_PARTNER = new Set(["Bonus Content"]);
const ALTWOLIA_US_STATES = new Set([
  "ak","al","ar","az","ca","co","ct","dc","de","fl","ga","hi","ia","id","il","in","ks","ky","la","ma","md","me",
  "mi","mn","mo","ms","mt","nc","nd","ne","nh","nj","nm","nv","ny","oh","ok","or","pa","ri","sc","sd","tn","tx",
  "ut","va","vt","wa","wi","wv","wy",
]);

function altwolia_slugify(text) {
  return String(text ?? "").replace(/[^a-zA-Z0-9 +-]/g, "").replace(/ /g, "-");
}
function altwolia_headers(home) {
  return { "User-Agent": ALTWOLIA_UA, "Origin": home, "Referer": home };
}
function altwolia_strip_tags(text) {
  return String(text ?? "")
    .replace(/<[^>]*>/g, "")
    .replace(/&(?:amp|quot|lt|gt|apos|#39|#039|nbsp);/g, entity => ({
      "&amp;": "&", "&quot;": '"', "&lt;": "<", "&gt;": ">", "&apos;": "'", "&#39;": "'", "&#039;": "'", "&nbsp;": " ",
    })[entity]);
}
function altwolia_clean_text(text) {
  const value = String(text ?? "").replace(/\\/g, "").replace(/<\s*\/?br\s*\/?\s*>/gi, "\n");
  return altwolia_strip_tags(value);
}
function altwolia_guess_nationality(country) {
  const value = String(country ?? "");
  const parts = value.split(",");
  for (let i = 0; i < parts.length; i++) {
    const part = parts[i].trim().toLowerCase();
    if (i && ALTWOLIA_US_STATES.has(part)) return "USA";
  }
  return value;
}
function altwolia_site_label(url) {
  const resolved = absolute(String(url ?? ""));
  const match = /^https?:\/\/([^/?#]+)/i.exec(resolved);
  if (!match) return "";
  const host = match[1].replace(/^[^@]*@/, "").replace(/:\d+$/, "").toLowerCase();
  const parts = host.split(".");
  return parts.length > 1 ? parts[parts.length - 2] : host;
}
function altwolia_id_from_url(url) {
  const match = /\/(\d+)$/.exec(String(url ?? ""));
  return match ? match[1] : null;
}
function altwolia_scene_url(site, sitename, urlTitle, clipId) {
  return `https://www.${String(site).toLowerCase()}.com/en/video/${String(sitename).toLowerCase()}/${urlTitle}/${clipId}`;
}
function altwolia_gallery_url(site, urlTitle, setId) {
  return `https://www.${site}.com/en/photo/${urlTitle}/${setId}`;
}
function altwolia_performer_url(site, urlName, actorId) {
  return `https://www.${site}.com/en/pornstar/view/${urlName}/${actorId}`;
}
function altwolia_own_site_url(raw, site) {
  if (raw && raw.sitename && raw.url_title && raw.clip_id) {
    return altwolia_scene_url(site, raw.sitename, raw.url_title, raw.clip_id);
  }
  return null;
}
function altwolia_has_own(site, config) {
  return !((config && config.retired) || []).includes(site);
}
function altwolia_performer_site(raw, site, config) {
  const available = (raw && raw.availableOnSite) || [];
  if (available.includes(site)) return site;
  return available.find(other => altwolia_has_own(other, config)) || site;
}
function altwolia_hub_performer_url(raw, site, hub, config) {
  const available = (raw && raw.availableOnSite) || [];
  if (
    available.some(Boolean) &&
    !available.includes(altwolia_performer_site(raw, site, config)) &&
    raw.url_name && raw.actor_id
  ) {
    return altwolia_performer_url(hub, raw.url_name, raw.actor_id);
  }
  return null;
}
function altwolia_partner_studio(raw) {
  for (const channel of (raw && raw.channels) || []) {
    const name = String((channel && channel.name) || "").trim();
    if (channel && channel.type === "Partner Channel" && name && !ALTWOLIA_NOT_A_PARTNER.has(name)) {
      return { name: ALTWOLIA_PARTNER_STUDIOS[name] || name };
    }
  }
  return null;
}
function altwolia_name_values_as_csv(objects) {
  return (objects || []).map(obj => obj && obj.name).filter(Boolean).join(", ");
}
function altwolia_actors_to_performers(actors, site) {
  return (actors || []).map(actor => {
    const performer = { name: String(actor.name ?? "").trim(), gender: String(actor.gender ?? "").toUpperCase() };
    if (actor.url_name && actor.actor_id) performer.urls = [altwolia_performer_url(site, actor.url_name, actor.actor_id)];
    return performer;
  });
}
function altwolia_largest_scene_image(raw) {
  const images = dig(raw, "pictures", ["nsfw", "sfw"], "top");
  if (images && typeof images === "object") {
    const values = Object.values(images);
    return values.length ? values[0] : null;
  }
  return null;
}
function altwolia_to_performer(raw, site, config) {
  const performer = { name: String(raw.name ?? "").trim() };
  if (raw.gender) performer.gender = String(raw.gender).trim().toUpperCase();
  if (raw.description) performer.details = altwolia_clean_text(raw.description);
  const attributes = raw.attributes || {};
  if (attributes.eye_color) performer.eye_color = String(attributes.eye_color).trim();
  if (attributes.hair_color) performer.hair_color = String(attributes.hair_color).trim();
  if (attributes.ethnicity) performer.ethnicity = String(attributes.ethnicity).trim();
  if (attributes.alternate_names) performer.aliases = String(attributes.alternate_names).trim();
  if (attributes.height) { const cm = altwolia_imperial_to_cm(String(attributes.height).trim()); if (cm) performer.height = cm; }
  if (attributes.weight) { const kg = altwolia_lb_to_kg(String(attributes.weight).trim()); if (kg) performer.weight = kg; }
  if (attributes.home) performer.country = altwolia_guess_nationality(String(attributes.home).trim());
  if (raw.has_pictures && raw.pictures) {
    const values = Object.values(raw.pictures);
    if (values.length) performer.images = [`${ALTWOLIA_IMAGE_CDN}/actors${values[values.length - 1]}`];
  }
  if (raw.url_name && raw.actor_id) {
    performer.urls = [altwolia_performer_url(altwolia_performer_site(raw, site, config), raw.url_name, raw.actor_id)];
  }
  return performer;
}
function altwolia_imperial_to_cm(value) {
  if (!value) return "";
  const pattern = /(\d+(?:\.\d+)?)\s*((?:''|’’|``|["”″]|inch(?:es)?\b|in\b)|(?:['’′`]|f(?:oo|ee)?t\b))?/gi;
  const parts = [];
  let match;
  while ((match = pattern.exec(value)) !== null) {
    if (!match[1]) continue;
    const unit = match[2] || "";
    const feet = /^(?:['’′`]|f(?:oo|ee)?t\b)/i.test(unit);
    parts.push([Number(match[1]), feet]);
  }
  if (!parts.length) return "";
  let inches;
  if (parts.length === 2 && !parts[0][1] && !parts[1][1]) inches = parts[0][0] * 12 + parts[1][0];
  else inches = parts.reduce((total, [number, feet]) => total + number * (feet ? 12 : 1), 0);
  const rounded = Math.round(inches * 2.54);
  return rounded > 0 ? String(rounded) : "";
}
function altwolia_lb_to_kg(value) {
  if (!value) return "";
  const direct = Number(value);
  let pounds = Number.isFinite(direct) && String(value).trim() === String(direct) ? direct : null;
  if (pounds === null) {
    const match = /(\d+(?:\.\d+)?)/.exec(value);
    if (!match) return "";
    pounds = Number(match[1]);
  }
  const rounded = Math.round(pounds * 0.45359237);
  return rounded > 0 ? String(rounded) : "";
}
function altwolia_to_scene(raw, site, config) {
  const scene = {};
  if (raw.clip_id) scene.code = String(raw.clip_id);
  if (raw.title) scene.title = String(raw.title).trim();
  if (raw.description) scene.details = altwolia_clean_text(raw.description);
  const urls = altwolia_scene_urls(raw, config);
  if (urls.length) scene.urls = urls;
  if (raw.release_date) scene.date = raw.release_date;
  const image = altwolia_largest_scene_image(raw);
  if (image) scene.image = `${ALTWOLIA_IMAGE_CDN}/movies${image}`;
  if (raw.studio_name) scene.studio = { name: raw.studio_name };
  if (raw.length && raw.length >= 10) scene.duration = raw.length;
  const tags = (raw.categories || []).map(obj => ({ name: (obj && obj.name) ?? "" }))
    .concat((raw.content_tags || []).map(name => ({ name })));
  if (tags.length) scene.tags = tags;
  if (raw.actors) scene.performers = altwolia_actors_to_performers(raw.actors, site);
  const director = altwolia_name_values_as_csv(raw.directors);
  if (director) scene.director = director;
  return scene;
}
function altwolia_scene_urls(raw, config) {
  if (raw.url_title && raw.sitename && raw.clip_id && Array.isArray(raw.availableOnSite) && raw.availableOnSite.length) {
    return raw.availableOnSite.filter(site => altwolia_has_own(site, config))
      .map(site => altwolia_scene_url(site, raw.sitename, raw.url_title, raw.clip_id));
  }
  return [];
}
function altwolia_to_gallery(raw, site) {
  const gallery = {};
  const title = raw.photoset_name || raw.title;
  if (title) gallery.title = String(title).trim();
  if (raw.description) gallery.details = altwolia_clean_text(raw.description);
  const urls = [];
  if (raw.photoset_id && raw.photoset_url_name) {
    gallery.code = raw.photoset_id;
    urls.push(altwolia_gallery_url(site, raw.photoset_url_name, raw.photoset_id));
  }
  if (raw.set_id && raw.url_title) {
    gallery.code = String(raw.set_id);
    urls.push(altwolia_gallery_url(site, raw.url_title, raw.set_id));
  }
  if (raw.clip_title && raw.sitename && raw.clip_id) {
    urls.push(altwolia_scene_url(site, raw.sitename, altwolia_slugify(raw.clip_title), raw.clip_id));
  }
  if (urls.length) gallery.urls = urls;
  if (raw.date_online || raw.release_date) gallery.date = raw.date_online || raw.release_date;
  if (raw.studio_name) gallery.studio = { name: raw.studio_name };
  if (raw.categories) gallery.tags = raw.categories.map(obj => ({ name: (obj && obj.name) ?? "" }));
  if (raw.actors) gallery.performers = altwolia_actors_to_performers(raw.actors, site);
  const photographer = altwolia_name_values_as_csv(raw.directors);
  if (photographer) gallery.photographer = photographer;
  return gallery;
}

// Closeness-of-match ranking used to pick the best fragment/search hit.
function altwolia_match_ratio(a, b) {
  if (!a || !b) return null;
  return aylo_similarity(a, b);
}
function altwolia_sort_by_match(list, scorer) {
  const score = obj => {
    const values = scorer(obj).filter(value => value !== null && value !== undefined);
    return values.length ? values.reduce((sum, value) => sum + value, 0) / values.length : 0;
  };
  return list.slice().sort((left, right) => score(right) - score(left));
}
function altwolia_sort_scenes_by_match(list, fragment) {
  if (!fragment) return list;
  return altwolia_sort_by_match(list, scene => [
    altwolia_match_ratio(String(fragment.title || "").toLowerCase(), String(scene.title || "").toLowerCase()),
    altwolia_match_ratio(fragment.date, scene.release_date),
    altwolia_match_ratio(fragment.director, altwolia_name_values_as_csv(scene.directors)),
    altwolia_match_ratio(fragment.details, altwolia_clean_text(scene.description || "")),
  ]);
}
function altwolia_sort_photosets_by_match(list, fragment) {
  if (!fragment) return list;
  return altwolia_sort_by_match(list, photoset => [
    altwolia_match_ratio(String(fragment.title || "").toLowerCase(), String(photoset.title || "").toLowerCase()),
    altwolia_match_ratio(fragment.date, photoset.date_online),
    altwolia_match_ratio(fragment.photographer, altwolia_name_values_as_csv(photoset.directors)),
    altwolia_match_ratio(fragment.details, altwolia_clean_text(photoset.description || "")),
  ]);
}
function altwolia_sort_actors_by_match(list, name) {
  if (!name) return list;
  return altwolia_sort_by_match(list, actor => [altwolia_match_ratio(String(name).toLowerCase(), String(actor.name || "").toLowerCase())]);
}

// Scene-number disambiguation shared with the Altwolia utils module.
function altwolia_normalized(title) {
  return String(title || "").toLowerCase().replace(/[^a-z0-9]+/g, " ").replace(/\b0+(\d)/g, "$1").trim();
}
function altwolia_same_title(a, b) {
  return altwolia_normalized(a).replace(/ /g, "") === altwolia_normalized(b).replace(/ /g, "");
}
function altwolia_without_scene_number(title) {
  return String(title || "").replace(/\s*[,-]\s*Scene\s*#?\s*\d+\s*$/i, "") || String(title || "");
}
function altwolia_append_scene_number(scene, raw, separator = ", ") {
  if (
    scene && scene.title &&
    !/\bScene\s*#?\s*\d+\b/i.test(scene.title) &&
    altwolia_normalized(scene.title) === altwolia_normalized((raw && raw.movie_title) || "")
  ) {
    const match = /_(\d+)$/.exec(String((raw && raw.clip_path) || ""));
    if (match) scene.title = `${scene.title}${separator}Scene ${parseInt(match[1], 10)}`;
  }
  return scene;
}

async function altwolia_apply(post, value, raw, ctx, config) {
  if (!post) return value;
  const result = await post(value, raw, ctx, config);
  return result || value;
}
function altwolia_home(site, config) {
  return (config && config.homepage) || `https://www.${site}.com`;
}
async function altwolia_auth(ctx, site, config, cache) {
  const home = altwolia_home(site, config);
  const key = `${home}|${(config && config.token) || "env"}`;
  if (cache.has(key)) return cache.get(key);
  const text = await http(ctx, home, { headers: altwolia_headers(home), allow_not_found: true });
  let pair = null;
  if (config && config.token === "data") {
    const match = /data-algolia-app-id="([^"]+)"\s+data-algolia-search-key="([^"]+)"/.exec(text);
    if (match) pair = { app: match[1], key: match[2], home };
  } else {
    const match = /window\.env\s*=\s*(.+);/.exec(text);
    if (match) {
      let env = null;
      try { env = JSON.parse(match[1]); } catch { env = null; }
      const app = env && env.api && env.api.algolia && env.api.algolia.applicationID;
      const apiKey = env && env.api && env.api.algolia && env.api.algolia.apiKey;
      if (app && apiKey) pair = { app, key: apiKey, home };
    }
  }
  if (!pair) throw new Error(`无法从 ${home} 取得 Algolia 认证`);
  cache.set(key, pair);
  return pair;
}
async function altwolia_query(ctx, site, index, params, config, cache) {
  const auth = await altwolia_auth(ctx, site, config, cache);
  const url = `https://${auth.app}-dsn.algolia.net/1/indexes/${encodeURIComponent(index)}/query`;
  const body = JSON.stringify({ ...params, attributesToHighlight: params.attributesToHighlight || [] });
  const text = await http(ctx, url, {
    method: "POST",
    headers: { ...altwolia_headers(auth.home), "X-Algolia-Application-Id": auth.app, "X-Algolia-API-Key": auth.key, "Content-Type": "application/json" },
    body, allow_not_found: true,
  });
  let data;
  try { data = JSON.parse(text); } catch { throw new Error("Algolia 未返回 JSON"); }
  return {
    hits: data && Array.isArray(data.hits) ? data.hits : [],
    nbHits: (data && data.nbHits) || 0,
  };
}
async function altwolia_scene_raw_from_id(ctx, site, clipId, config, cache, fragment) {
  const { hits } = await altwolia_query(ctx, site, "all_scenes", { filters: `clip_id:${clipId}`, hitsPerPage: 1 }, config, cache);
  if (!hits.length) return null;
  return altwolia_sort_scenes_by_match(hits, fragment)[0];
}
async function altwolia_scene_from_id(ctx, site, clipId, config, cache, fragment) {
  const raw = await altwolia_scene_raw_from_id(ctx, site, clipId, config, cache, fragment);
  if (!raw) throw new Error("未找到匹配的场景");
  return altwolia_apply(config.scene, altwolia_to_scene(raw, site, config), raw, ctx, config);
}
async function altwolia_gallery_from_set_id(ctx, site, setId, config, cache) {
  const { hits } = await altwolia_query(ctx, site, "all_photosets", { filters: `set_id:${setId}`, hitsPerPage: 1 }, config, cache);
  if (!hits.length) throw new Error("未找到匹配的图库");
  const raw = hits[0];
  return altwolia_apply(config.gallery, altwolia_to_gallery(raw, site), raw, ctx, config);
}
async function altwolia_gallery_from_scene_id(ctx, site, clipId, config, cache) {
  const raw = await altwolia_scene_raw_from_id(ctx, site, clipId, config, cache);
  if (!raw) throw new Error("未找到匹配的场景");
  if (raw.photoset_id) {
    try {
      const gallery = await altwolia_gallery_from_set_id(ctx, site, String(raw.photoset_id), config, cache);
      if (!("details" in gallery) && raw.description) gallery.details = altwolia_clean_text(raw.description);
      return gallery;
    } catch { /* fall back to the scene-derived gallery */ }
  }
  return altwolia_apply(config.gallery, altwolia_to_gallery(raw, site), raw, ctx, config);
}
async function altwolia_gallery_from_url(ctx, site, url, config, cache) {
  const id = altwolia_id_from_url(url);
  if (!id) throw new Error("无法从链接解析 ID");
  if (String(url).includes("/photo/")) return altwolia_gallery_from_set_id(ctx, site, id, config, cache);
  if (String(url).includes("/video/")) return altwolia_gallery_from_scene_id(ctx, site, id, config, cache);
  throw new Error("无法识别的图库链接");
}
async function altwolia_performer_from_url(ctx, site, url, config, cache) {
  const actor = altwolia_id_from_url(url);
  if (!actor) throw new Error("无法从链接解析演员 ID");
  const { hits } = await altwolia_query(ctx, site, "all_actors_latest_desc", { filters: `actor_id:${actor}`, hitsPerPage: 1 }, config, cache);
  if (!hits.length) throw new Error("未找到匹配的演员");
  const raw = hits[0];
  return altwolia_apply(config.performer, altwolia_to_performer(raw, site, config), raw, ctx, config);
}
async function altwolia_scene_search_raw(ctx, site, query, config, cache, fragment) {
  const { hits } = await altwolia_query(ctx, site, "all_scenes", { query, hitsPerPage: 20 }, config, cache);
  return altwolia_sort_scenes_by_match(hits, fragment);
}
async function altwolia_gallery_search_raw(ctx, site, query, config, cache, fragment) {
  const { hits } = await altwolia_query(ctx, site, "all_photosets", { query, hitsPerPage: 20 }, config, cache);
  return altwolia_sort_photosets_by_match(hits, fragment);
}
async function altwolia_performer_search_raw(ctx, site, query, config, cache) {
  const { hits } = await altwolia_query(ctx, site, "all_actors_latest_desc", { query, hitsPerPage: 20 }, config, cache);
  return hits;
}
async function altwolia_convert_scenes(ctx, site, raws, config) {
  const out = [];
  for (const raw of raws) {
    try { out.push(aylo_to_media(await altwolia_apply(config.scene, altwolia_to_scene(raw, site, config), raw, ctx, config))); } catch { /* skip invalid hit */ }
  }
  return out;
}
async function altwolia_convert_performers(ctx, site, raws, config) {
  const out = [];
  for (const raw of raws) {
    try { out.push(aylo_to_performer_details(await altwolia_apply(config.performer, altwolia_to_performer(raw, site, config), raw, ctx, config))); } catch { /* skip invalid hit */ }
  }
  return out;
}

export const altwolia = {
  async scene_url(ctx, config) {
    const cache = new Map();
    const id = altwolia_id_from_url(ctx.url);
    if (!id) throw new Error("无法从链接解析场景 ID，请确认链接来自该来源站点");
    return aylo_to_media(await altwolia_scene_from_id(ctx, config.site, id, config, cache));
  },
  async gallery_url(ctx, config) {
    const cache = new Map();
    return aylo_to_gallery_details(await altwolia_gallery_from_url(ctx, config.site, ctx.url, config, cache));
  },
  async performer_url(ctx, config) {
    const cache = new Map();
    return aylo_to_performer_details(await altwolia_performer_from_url(ctx, config.site, ctx.url, config, cache));
  },
  async scene_search(ctx, config) {
    const query = String(ctx.keyword ?? "").trim();
    if (!query) throw new Error("搜索关键词不能为空");
    const raws = await altwolia_scene_search_raw(ctx, config.site, query, config, new Map(), ctx);
    return altwolia_convert_scenes(ctx, config.site, raws, config);
  },
  async performer_search(ctx, config) {
    const query = String(ctx.keyword ?? "").trim();
    if (!query) throw new Error("搜索关键词不能为空");
    const raws = await altwolia_performer_search_raw(ctx, config.site, query, config, new Map());
    return altwolia_convert_performers(ctx, config.site, raws, config);
  },
  async scene_fragment(ctx, config) {
    const cache = new Map();
    if (ctx.catalog_number) return aylo_to_media(await altwolia_scene_from_id(ctx, config.site, String(ctx.catalog_number), config, cache, ctx));
    const title = String(ctx.title || "").trim();
    if (!title) throw new Error("片段缺少标题或编号");
    const raws = await altwolia_scene_search_raw(ctx, config.site, altwolia_without_scene_number(title), config, cache, ctx);
    const scenes = await altwolia_convert_scenes(ctx, config.site, raws, config);
    if (!scenes.length) throw new Error("未找到匹配的场景");
    return scenes.find(scene => altwolia_same_title(scene.title || "", title)) || scenes[0];
  },
  async gallery_fragment(ctx, config) {
    const cache = new Map();
    if (ctx.catalog_number) return aylo_to_gallery_details(await altwolia_gallery_from_set_id(ctx, config.site, String(ctx.catalog_number), config, cache));
    const title = String(ctx.title || "").trim();
    if (!title) throw new Error("片段缺少标题或编号");
    const raws = await altwolia_gallery_search_raw(ctx, config.site, title, config, cache, ctx);
    if (!raws.length) throw new Error("未找到匹配的图库");
    const raw = raws[0];
    return aylo_to_gallery_details(await altwolia_apply(config.gallery, altwolia_to_gallery(raw, config.site), raw, ctx, config));
  },
  async performer_fragment(ctx, config) {
    const name = String(ctx.title || "").trim();
    if (!name) throw new Error("片段缺少演员名称");
    const raws = await altwolia_performer_search_raw(ctx, config.site, name, config, new Map());
    for (const raw of raws) {
      try {
        const performer = await altwolia_apply(config.performer, altwolia_to_performer(raw, config.site, config), raw, ctx, config);
        if (String(performer.name || "").toLowerCase() === name.toLowerCase() && performer.urls && performer.urls[0]) {
          return aylo_to_performer_details(await altwolia_performer_from_url(ctx, config.site, performer.urls[0], config, new Map()));
        }
      } catch { /* skip invalid hit */ }
    }
    throw new Error("无法匹配演员：没有链接且没有同名结果");
  },
  // Exposed for postprocess functions.
  own_site_url: altwolia_own_site_url,
  partner_studio: altwolia_partner_studio,
  hub_performer_url: altwolia_hub_performer_url,
  append_scene_number: altwolia_append_scene_number,
  same_title: altwolia_same_title,
  without_scene_number: altwolia_without_scene_number,
  slugify: altwolia_slugify,
  clean_text: altwolia_clean_text,
  build_scene_url: altwolia_scene_url,
  build_gallery_url: altwolia_gallery_url,
  build_performer_url: altwolia_performer_url,
  async api_scene_from_id(ctx, site, clipId, config) {
    return altwolia_scene_raw_from_id(ctx, site, clipId, config, new Map());
  },
};

// Shared port of the upstream FAKNetwork client (`scrapers/FAKNetwork/scrape.py`)
// used by the 5 `api.faknetworks.com` sites (FaKings, MadLifes, Nigged, PepePorn,
// PornerMates). Each site script supplies its product slug plus the slice of the
// upstream `sites.py` slug/studio tables it needs. Note: renamed old slugs (which
// upstream recovers by reading a same-origin redirect Location) are not recovered
// because the runner follows redirects without exposing the final URL.
const FAKNETWORKS_IMAGE_URL = "https://almacen-faknetworks.b-cdn.net/videos";

function faknetworks_clean(text) {
  return String(text ?? "")
    .replace(/<[^>]+>/g, "")
    .replace(/&(?:amp|quot|lt|gt|apos|#39|#039|nbsp);/g, entity => ({
      "&amp;": "&", "&quot;": '"', "&lt;": "<", "&gt;": ">", "&apos;": "'", "&#39;": "'", "&#039;": "'", "&nbsp;": " ",
    })[entity]);
}
function faknetworks_quote(text) {
  return encodeURIComponent(String(text ?? "")).replace(/%2F/g, "/");
}
function faknetworks_unquote(text) {
  try { return decodeURIComponent(String(text)); } catch { return String(text); }
}
function faknetworks_has(object, key) {
  return Object.prototype.hasOwnProperty.call(object || {}, key);
}
function faknetworks_parse_url(url) {
  const text = String(url ?? "");
  const at = text.indexOf("/video/");
  if (at === -1) return null;
  const match = /^([-\w]+)/.exec(text.slice(at + "/video/".length));
  if (!match) return null;
  const before = text.slice(0, at);
  const langMatch = /(?:^|\/)([A-Za-z]{2})$/.exec(before);
  return { lang: langMatch ? langMatch[1] : "en", slug: match[1] };
}
async function faknetworks_tag_map(ctx, site, lang, cache) {
  const key = `${site}|${lang}`;
  if (cache.has(key)) return cache.get(key);
  const map = {};
  try {
    const response = await http(ctx, `https://api.faknetworks.com/v1/categories?product=${encodeURIComponent(site)}&lang=${encodeURIComponent(lang)}&page=1&take=1000`, { include_headers: true, allow_not_found: true });
    if (response.status === 200) {
      const data = JSON.parse(response.text);
      for (const category of (data && data.results) || []) map[String(category.id)] = category.title;
    }
  } catch { /* treat as no tag map, matching upstream's empty-result fallback */ }
  cache.set(key, map);
  return map;
}
function faknetworks_to_performer(api) {
  const performer = { name: String(api.name ?? ""), images: [`https://almacen.fakings.com/almacen/actrices/${api.profilePhoto}`] };
  const urls = [];
  const product = dig(api, "product");
  if (product) urls.push(`https://${product}.com/actrices-porno/${api.slug}`);
  const loverfans = dig(api, "loverfansUrl");
  if (loverfans) urls.push(loverfans);
  if (urls.length) performer.urls = urls;
  return performer;
}
function faknetworks_to_studio(data, config) {
  const serie = (data && data.serie) || {};
  const unknown = { name: serie.title };
  const slugIndex = (config && config.slugIndex) || {};
  if (!faknetworks_has(slugIndex, serie.slug)) return unknown;
  const seriesId = String(slugIndex[serie.slug]);
  const studioMap = (config && config.studioMap) || {};
  const byLang = faknetworks_has(studioMap, seriesId) ? studioMap[seriesId] : {};
  const studio = (byLang && byLang.en) || unknown;
  const out = {};
  for (const key of Object.keys(studio)) if (studio[key]) out[key] = studio[key];
  return out;
}
async function faknetworks_head_ok(ctx, url) {
  try {
    const response = await http(ctx, url, { method: "HEAD", include_headers: true, allow_not_found: true });
    return response.status === 200;
  } catch { return false; }
}
async function faknetworks_cover(ctx, data) {
  const candidates = [];
  if (dig(data, "screenshot")) candidates.push(`${FAKNETWORKS_IMAGE_URL}/${faknetworks_quote(faknetworks_unquote(data.screenshot))}`);
  if (dig(data, "profile")) candidates.push(`${FAKNETWORKS_IMAGE_URL}/portada_${faknetworks_quote(faknetworks_unquote(data.profile))}`);
  if (dig(data, "horizontalProfile")) candidates.push(`https://player.faknetworks.com/almacen/videos/listado_horizontal_${data.horizontalProfile}`);
  for (let index = 0; index + 1 < candidates.length; index++) {
    if (await faknetworks_head_ok(ctx, candidates[index])) return candidates[index];
  }
  return candidates.length ? candidates[candidates.length - 1] : null;
}
async function faknetworks_to_scene(ctx, data, lang, config, cache) {
  const site = data.product;
  const tagMap = await faknetworks_tag_map(ctx, site, lang, cache);
  const scene = {
    title: data.title,
    date: data.date,
    tags: (data.categories || []).map(category => ({
      name: faknetworks_has(tagMap, String(category.id)) ? tagMap[String(category.id)] : category.title,
    })),
    performers: (data.performers || []).map(faknetworks_to_performer),
    urls: [`https://${site}.com/${lang}/video/${data.slug}`],
  };
  if (data.filename) scene.code = data.filename;
  if (data.description) scene.details = faknetworks_clean(data.description);
  const image = await faknetworks_cover(ctx, data);
  if (image) scene.image = image;
  scene.studio = faknetworks_to_studio(data, config);
  return scene;
}
async function faknetworks_scene_by_url(ctx, url, config, cache) {
  const parsed = faknetworks_parse_url(url);
  if (!parsed) return null;
  let response;
  try {
    response = await http(ctx, `https://api.faknetworks.com/v1/public/videos/${encodeURIComponent(parsed.slug)}?lang=${encodeURIComponent(parsed.lang)}`, { include_headers: true, allow_not_found: true });
  } catch { return null; }
  if (response.status !== 200) return null;
  let data;
  try { data = JSON.parse(response.text); } catch { return null; }
  return faknetworks_to_scene(ctx, data, parsed.lang, config, cache);
}
async function faknetworks_scene_search(ctx, query, config, cache) {
  const site = config.site;
  let response;
  try {
    response = await http(ctx, `https://api.faknetworks.com/v1/search?query=${encodeURIComponent(query)}&product=${encodeURIComponent(site)}&lang=en&limit=10`, { include_headers: true, allow_not_found: true });
  } catch { return []; }
  if (response.status !== 200) return [];
  let data;
  try { data = JSON.parse(response.text); } catch { return []; }
  const out = [];
  for (const video of (data && data.videos) || []) {
    try { out.push(await faknetworks_to_scene(ctx, video, "en", config, cache)); } catch { /* skip invalid hit */ }
  }
  return out;
}
async function faknetworks_scene_fragment(ctx, config, cache) {
  const url = String(ctx.url || "");
  if (url) {
    const scene = await faknetworks_scene_by_url(ctx, url, config, cache);
    if (scene) return scene;
  }
  // Codes are filenames upstream, which the API cannot look up, but it still tries
  // the value as a URL slug before giving up.
  const code = String(ctx.catalog_number || "").trim();
  if (code) {
    const scene = await faknetworks_scene_by_url(ctx, `/video/${code}`, config, cache);
    if (scene) return scene;
  }
  return null;
}

export const faknetworks = {
  async scene_url(ctx, config) {
    const scene = await faknetworks_scene_by_url(ctx, ctx.url, config, new Map());
    if (!scene) throw new Error("未找到匹配的场景");
    return aylo_to_media(scene);
  },
  async scene_search(ctx, config) {
    const query = String(ctx.keyword ?? "").trim();
    if (!query) throw new Error("搜索关键词不能为空");
    const scenes = await faknetworks_scene_search(ctx, query, config, new Map());
    return scenes.map(aylo_to_media);
  },
  async scene_fragment(ctx, config) {
    const scene = await faknetworks_scene_fragment(ctx, config, new Map());
    if (!scene) throw new Error("片段缺少可用的链接或编号");
    return aylo_to_media(scene);
  },
};

// Shared port of the upstream VirtualRealPorn client (`scrapers/VirtualRealPorn/
// VirtualRealPorn.py`). The whole network shares one Algolia app/key discovered from
// `virtualrealporn.com`; each site keeps its own `vrn_<site>_videos` / `_models` index.
const VRP_SITES = {
  virtualrealgay: { video: "vr-gay-porn-video", actor: "vr-models", studio: "VirtualRealGay" },
  virtualrealjapan: { video: "vr-japanese-video", actor: "vr-models", studio: "VirtualRealJapan" },
  virtualrealpassion: { video: "vr-female-pov-video", actor: "vr-models", studio: "VirtualRealPassion" },
  virtualrealporn: { video: "vr-porn-video", actor: "vr-pornstars", studio: "VirtualRealPorn" },
  virtualrealtrans: { video: "vr-trans-porn-video", actor: "vr-models", studio: "VirtualRealTrans" },
};
const VRP_GENDERS = { "MALE": "MALE", "FEMALE": "FEMALE", "FEMALE_TRANS": "TRANSGENDER_FEMALE", "SHEMALE": "TRANSGENDER_FEMALE" };
const VRP_EYE_COLORS = { "BLACK": "Black", "BLUE": "Blue", "BLUE_GRAY": "Blue-Gray", "BROWN": "Brown", "GRAY": "Grey", "GREEN": "Green", "HAZEL": "Hazel" };
const VRP_HAIR_COLORS = { "AUBURN": "Auburn", "BLACK": "Black", "BLOND": "Blonde", "BROWN": "Brunette", "CHESTNUT": "Chestnut", "GRAY_AND_WHITE": "Gray and White", "RED": "Red" };
const VRP_CONFIG = { homepage: "https://virtualrealporn.com", token: "data" };
const VRP_ALL_SITES = Object.keys(VRP_SITES);

function vrp_color(code, map) {
  if (map[code]) return map[code];
  return String(code || "").replace(/_/g, " ").replace(/^./, c => c.toUpperCase());
}
function vrp_video_url(site, slug) { return `https://${site}.com/${VRP_SITES[site].video}/${slug}/`; }
function vrp_actor_url(site, slug) { return `https://${site}.com/${VRP_SITES[site].actor}/${slug}/`; }
function vrp_site_from_url(url) {
  return altwolia_site_label(url);
}
function vrp_slug_from_url(url) {
  const resolved = absolute(String(url ?? ""));
  const match = /^https?:\/\/[^/?#]+(\/[^?#]*)?/i.exec(resolved);
  let path = (match && match[1]) || "";
  path = path.replace(/\/+$/, "");
  const segment = path.split("/").pop() || "";
  try { return decodeURIComponent(segment); } catch { return segment; }
}
function vrp_slug_query(slug) { return String(slug || "").replace(/-/g, " "); }
function vrp_sort_scenes(raws, fragment) {
  if (!fragment) return raws;
  return altwolia_sort_by_match(raws, scene => [
    altwolia_match_ratio(String(fragment.title || "").toLowerCase(), String(scene.title || "").toLowerCase()),
    altwolia_match_ratio(fragment.date, String(scene.published_at || "").slice(0, 10)),
    altwolia_match_ratio(fragment.details, altwolia_clean_text(scene.description || "")),
  ]);
}
function vrp_sort_actors(raws, name) {
  if (!name) return raws;
  return altwolia_sort_by_match(raws, actor => [altwolia_match_ratio(String(name).toLowerCase(), String(actor.name || "").toLowerCase())]);
}
function vrp_scene_actors(actors, site) {
  return (actors || []).map(actor => {
    const performer = { name: String(actor.name ?? "").trim() };
    if (actor.slug) performer.urls = [vrp_actor_url(site, actor.slug)];
    return performer;
  });
}
function vrp_to_scene(raw) {
  const site = raw.site_slug || "";
  const scene = {};
  if (raw.objectID) scene.code = String(raw.objectID);
  if (raw.title) scene.title = String(raw.title).trim();
  if (raw.description) scene.details = altwolia_clean_text(raw.description);
  if (raw.url_slug && VRP_SITES[site]) scene.urls = [vrp_video_url(site, raw.url_slug)];
  if (raw.published_at) scene.date = String(raw.published_at).slice(0, 10);
  if (raw.duration) scene.duration = raw.duration;
  if (raw.cover_url) scene.image = raw.cover_url;
  else if (raw.poster_conversion_url) scene.image = String(raw.poster_conversion_url).replace("/conversions/", "/").replace("-video-list", "");
  if (VRP_SITES[site]) scene.studio = { name: VRP_SITES[site].studio, parent: { name: "VirtualRealPorn Network" } };
  const tags = (raw.categories || []).map(name => ({ name })).concat([{ name: "Virtual Reality" }]);
  scene.tags = tags;
  if (raw.actors) scene.performers = vrp_scene_actors(raw.actors, site);
  return scene;
}
function vrp_to_gallery(raw) {
  const scene = vrp_to_scene(raw);
  const gallery = {};
  for (const key of ["title", "details", "urls", "date", "studio", "tags", "performers", "code"]) {
    if (scene[key] !== undefined) gallery[key] = scene[key];
  }
  return gallery;
}
function vrp_to_performer(raw) {
  const site = raw.site_slug || "";
  const performer = { name: String(raw.name ?? "").trim() };
  if (raw.gender && VRP_GENDERS[raw.gender]) performer.gender = VRP_GENDERS[raw.gender];
  if (raw.description) performer.details = altwolia_clean_text(raw.description);
  if (raw.eyes_color) performer.eye_color = vrp_color(raw.eyes_color, VRP_EYE_COLORS);
  if (raw.hair_color) performer.hair_color = vrp_color(raw.hair_color, VRP_HAIR_COLORS);
  if (raw.country_code) performer.country = altwolia_guess_nationality(String(raw.country_code).trim());
  if (raw.avatar_url) performer.images = [raw.avatar_url];
  if (raw.slug) performer.urls = [vrp_actor_url(site, raw.slug)];
  return performer;
}
async function vrp_query_site(ctx, site, index, params, cache) {
  return altwolia_query(ctx, "virtualrealporn", index, params, VRP_CONFIG, cache);
}
async function vrp_videos_search(ctx, sites, query, length) {
  const cache = new Map();
  const hits = [];
  for (const site of sites) {
    if (!VRP_SITES[site]) continue;
    try {
      const { hits: found } = await vrp_query_site(ctx, site, `vrn_${site}_videos`, { query, hitsPerPage: length }, cache);
      for (const hit of found) { if (hit && hit.site_slug == null) hit.site_slug = site; hits.push(hit); }
    } catch { /* skip unavailable index */ }
  }
  return hits;
}
async function vrp_videos_from_id(ctx, sites, objectId) {
  const cache = new Map();
  const hits = [];
  for (const site of sites) {
    if (!VRP_SITES[site]) continue;
    try {
      const { hits: found } = await vrp_query_site(ctx, site, `vrn_${site}_videos`, { filters: `objectID:${objectId}`, hitsPerPage: 1 }, cache);
      for (const hit of found) { if (hit && hit.site_slug == null) hit.site_slug = site; hits.push(hit); }
    } catch { /* skip unavailable index */ }
  }
  return hits;
}
async function vrp_performers_search(ctx, sites, query, length) {
  const cache = new Map();
  const hits = [];
  for (const site of sites) {
    if (!VRP_SITES[site]) continue;
    try {
      const { hits: found } = await vrp_query_site(ctx, site, `vrn_${site}_models`, { query, hitsPerPage: length }, cache);
      for (const hit of found) { if (hit && hit.site_slug == null) hit.site_slug = site; hits.push(hit); }
    } catch { /* skip unavailable index */ }
  }
  return hits;
}
async function vrp_scene_from_url(ctx, url) {
  const site = vrp_site_from_url(url);
  const slug = vrp_slug_from_url(url);
  const candidates = [slug, slug.replace(/-\d+$/, "")].filter((value, index, all) => value && all.indexOf(value) === index);
  for (const candidate of candidates) {
    const hits = await vrp_videos_search(ctx, [site], vrp_slug_query(candidate), 20);
    const raw = hits.find(hit => { try { return decodeURIComponent(String(hit.url_slug || "")) === slug; } catch { return false; } });
    if (raw) return raw;
  }
  throw new Error(`未在 ${site} 找到 slug 为 ${slug} 的场景`);
}
function vrp_scene_raw_from_id(ctx, sites, objectId, fragment) {
  return vrp_videos_from_id(ctx, sites, objectId).then(hits => hits.length ? vrp_sort_scenes(hits, fragment)[0] : null);
}

export const vrp = {
  async scene_url(ctx) {
    return aylo_to_media(vrp_to_scene(await vrp_scene_from_url(ctx, ctx.url)));
  },
  async gallery_url(ctx) {
    return aylo_to_gallery_details(vrp_to_gallery(await vrp_scene_from_url(ctx, ctx.url)));
  },
  async performer_url(ctx) {
    const site = vrp_site_from_url(ctx.url);
    const hits = await vrp_performers_search(ctx, [site], vrp_slug_query(vrp_slug_from_url(ctx.url)), 20);
    const raws = vrp_sort_actors(hits, vrp_slug_query(vrp_slug_from_url(ctx.url)));
    if (!raws.length) throw new Error("未找到匹配的演员");
    return aylo_to_performer_details(vrp_to_performer(raws[0]));
  },
  async scene_search(ctx) {
    const query = String(ctx.keyword ?? "").trim();
    if (!query) throw new Error("搜索关键词不能为空");
    const hits = await vrp_videos_search(ctx, VRP_ALL_SITES, query, 20);
    return vrp_sort_scenes(hits, ctx).map(raw => aylo_to_media(vrp_to_scene(raw)));
  },
  async performer_search(ctx) {
    const query = String(ctx.keyword ?? "").trim();
    if (!query) throw new Error("搜索关键词不能为空");
    const hits = await vrp_performers_search(ctx, VRP_ALL_SITES, query, 20);
    return vrp_sort_actors(hits, query).map(raw => aylo_to_performer_details(vrp_to_performer(raw)));
  },
  async scene_fragment(ctx) {
    if (ctx.catalog_number) {
      const raw = await vrp_scene_raw_from_id(ctx, VRP_ALL_SITES, String(ctx.catalog_number), ctx);
      if (!raw) throw new Error("未找到匹配的场景");
      return aylo_to_media(vrp_to_scene(raw));
    }
    const title = String(ctx.title || "").trim();
    if (!title) throw new Error("片段缺少标题或编号");
    const hits = await vrp_videos_search(ctx, VRP_ALL_SITES, title, 20);
    const sorted = vrp_sort_scenes(hits, ctx);
    if (!sorted.length) throw new Error("未找到匹配的场景");
    return aylo_to_media(vrp_to_scene(sorted[0]));
  },
  async gallery_fragment(ctx) {
    if (ctx.catalog_number) {
      const raw = await vrp_scene_raw_from_id(ctx, VRP_ALL_SITES, String(ctx.catalog_number), ctx);
      if (!raw) throw new Error("未找到匹配的图库");
      return aylo_to_gallery_details(vrp_to_gallery(raw));
    }
    const title = String(ctx.title || "").trim();
    if (!title) throw new Error("片段缺少标题或编号");
    const hits = await vrp_videos_search(ctx, VRP_ALL_SITES, title, 20);
    const sorted = vrp_sort_scenes(hits, ctx);
    if (!sorted.length) throw new Error("未找到匹配的图库");
    return aylo_to_gallery_details(vrp_to_gallery(sorted[0]));
  },
  async performer_fragment(ctx) {
    const name = String(ctx.title || "").trim();
    if (!name) throw new Error("片段缺少演员名称");
    const hits = await vrp_performers_search(ctx, VRP_ALL_SITES, name, 20);
    const sorted = vrp_sort_actors(hits, name);
    if (!sorted.length) throw new Error("未找到匹配的演员");
    return aylo_to_performer_details(vrp_to_performer(sorted[0]));
  },
  transform_cdn: ALTWOLIA_TRANSFORM_CDN,
};
