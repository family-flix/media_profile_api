#!/usr/bin/env ruby
# SPDX-License-Identifier: AGPL-3.0-only
# Converts a subset of Stash CommunityScrapers YAML into a native JavaScript
# source. The YAML parser only runs at build time; generated scripts depend on
# @media/core, not on Stash, Python, PowerShell, or a YAML library.

require "date"
require "digest"
require "json"
require "optparse"
require "uri"
require "yaml"

COMMIT = "1564334cf827c97e9d5c0a247823b6eedac444ca"
SUPPORTED_ACTIONS = %w[scrapeJson scrapeXPath].freeze
SUPPORTED_POST = %w[replace parseDate map subtractDays javascript subScraper].freeze
SUPPORTED_FIELDS = %w[Title Details Date ProductionDate Image Performers Tags Studio Director Code URL URLs].freeze

# Inline `javascript` postProcessors are collected here as they are encountered
# and emitted as a `JS_STEPS` array of functions in the generated module.
$js_steps = []

def js_step(code)
  $js_steps << code.to_s
  $js_steps.length - 1
end

options = { commit: COMMIT, version: "1.0.0", output: nil, upstream: nil }
OptionParser.new do |parser|
  parser.banner = "usage: ruby tools/stash_convert.rb <rule.yml> <source-id> [options]"
  parser.on("--output PATH", "Write to PATH instead of scripts/<id>.js") { |value| options[:output] = value }
  parser.on("--upstream PATH", "Upstream repository path recorded in the header") { |value| options[:upstream] = value }
  parser.on("--commit SHA", "Upstream commit recorded in the header") { |value| options[:commit] = value }
  parser.on("--version VERSION", "Generated manifest version") { |value| options[:version] = value }
end.parse!

abort "expected <rule.yml> <source-id>" unless ARGV.length == 2
rule_path, source_id = ARGV
abort "invalid source ID: #{source_id}" unless source_id.match?(/\A[a-z0-9_-]{1,64}\z/)
abort "missing rule: #{rule_path}" unless File.file?(rule_path)
abort "source IDs converted by this tool must start with stash_" unless source_id.start_with?("stash_")

# YAML parses bare Go time layouts such as `2006-01-02T15:04:05` as timestamp
# values, which stringify with the wrong separator and timezone. Quote those
# scalars before parsing so the literal layout survives.
source = File.read(rule_path).gsub(/^(\s*(?:-\s+)?parseDate:\s*)([^#\n]*)(\s*(?:#.*)?)$/) do
  prefix, raw, tail = Regexp.last_match(1), Regexp.last_match(2), Regexp.last_match(3)
  value = raw.strip
  if !value.empty? && !value.start_with?('"', "'") && value.match?(/\A\d{4}-\d{2}-\d{2}[Tt ]\d{2}:\d{2}/)
    "#{prefix}#{value.dump}#{tail}"
  else
    Regexp.last_match(0)
  end
end
rule = YAML.safe_load(source, permitted_classes: [Date, Time, Symbol], aliases: true)
digest = Digest::SHA256.file(rule_path).hexdigest

def abort_conversion(message)
  abort "cannot convert #{ARGV[0]}: #{message}"
end

def entries(value)
  return [] if value.nil?
  list = value.is_a?(Array) ? value : [value]
  list.map do |entry|
    abort_conversion("expected a mapping entry, got #{entry.class}") unless entry.is_a?(Hash)
    entry
  end
end

def host_of(url)
  match = %r{\Ahttps://([^/]+)}.match(url.to_s)
  abort_conversion("query URL must be HTTPS with a host: #{url}") unless match
  match[1]
end

# Normalises a URL fragment or template host into a bare lowercase hostname.
# Returns nil for values that are only placeholders (for example `www.{filename}`)
# so they do not end up as bogus manifest domains.
def normalize_domain(value)
  text = value.to_s.strip
  text = text.sub(%r{\A[./]+}, "")
  text = text.sub(%r{\Ahttps?://}i, "")
  text = text.split("/").first.to_s
  text = text.split("@").last.to_s
  text = text.sub(/:\d+\z/, "")
  text = text.gsub(/\{[^}]*\}/, "")
  text = text.downcase
  return nil unless text.match?(/\A[a-z0-9.-]+\z/) && text.include?(".") && !text.start_with?(".") && !text.end_with?(".")
  text
end

# Hosts that postProcess `replace` rules rewrite values into, for example the
# absolute URL a following `subScraper` loads. Only static absolute URLs count;
# placeholders (`$1`, `{filename}`) normalise away or are rejected.
def replace_hosts(fields)
  hosts = []
  walk = lambda do |spec|
    next unless spec.is_a?(Hash)
    Array(spec["post"]).each do |step|
      Array(step["replace"]).each do |rule|
        next unless rule.is_a?(Hash)
        next unless rule["with"].to_s.match?(%r{\Ahttps?://}i)
        host = normalize_domain(rule["with"])
        hosts << host if host
      end
      walk.call(step["subScraper"])
    end
  end
  fields.each_value { |spec| walk.call(spec) }
  hosts
end

# Resolves Stash `common` variables (`$name: path`) so a selector such as
# `$contents.scene_name` expands to the referenced JSON path. Variables may
# reference other variables; resolve to a fixed point with a small guard.
def resolve_variables(variables)
  resolved = variables.transform_values { |value| repair_xpath(value.to_s) }
  10.times do
    before = resolved.dup
    resolved.each_key do |name|
      resolved[name] = substitute_variables(resolved[name], resolved)
    end
    break resolved if resolved == before
  end
  resolved
end

def substitute_variables(text, variables)
  text.to_s.gsub(/\$([A-Za-z_][A-Za-z0-9_]*)/) do
    name = Regexp.last_match(1)
    variables.key?(name) ? variables[name] : Regexp.last_match(0)
  end
end

def substitute_fields(fields, variables)
  return fields if variables.empty?
  walk = lambda do |spec|
    next unless spec.is_a?(Hash)
    spec["selector"] = repair_xpath(substitute_variables(spec["selector"], variables)) if spec.key?("selector")
    Array(spec["post"]).each do |step|
      walk.call(step["subScraper"]) if step.is_a?(Hash) && step["subScraper"].is_a?(Hash)
    end
  end
  fields.each_value { |spec| walk.call(spec) }
  fields
end

# `queryURLReplace` rules may rewrite a placeholder into an absolute URL on a
# different host (for example `{url}` -> `https://www.example.com/wp-json/...`).
# Those target hosts must be declared so the runtime allows the request.
def query_replace_hosts(operations)
  hosts = []
  operations.each_value do |branches|
    list = branches.is_a?(Array) ? branches : [branches]
    list.each do |spec|
      next unless spec.is_a?(Hash)
      (spec["replace"] || {}).each_value do |rules|
        Array(rules).each do |rule|
          next unless rule.is_a?(Hash)
          next unless rule["with"].to_s.match?(%r{\Ahttps?://}i)
          host = normalize_domain(rule["with"])
          hosts << host if host
        end
      end
    end
  end
  hosts
end

def escape_go_regex(pattern)
  pattern.to_s.gsub(/\\x\{([0-9a-fA-F]+)\}/) { "\\u{#{Regexp.last_match(1)}}" }
end

def go_replace(value)
  value.to_s.gsub(/\$\{(\d+)\}/) { "$#{Regexp.last_match(1)}" }
end

# Some upstream scrapeXPath rules omit the `/` before a `text()` step
# (e.g. `...]text()`); the intended selector is `...]/text()`. Repair the typo so
# the local XPath engine, which rejects invalid location steps, can evaluate it.
def repair_xpath(selector)
  selector.to_s.gsub(/\]text\(\)/, "]/text()")
end

# Go/RE2 inline flags like (?i) or (?s) are not legal JavaScript group syntax, so
# hoist them out of the pattern and expose them as real RegExp flags on the rule.
# The converter only emits i/s/m inline flags (JS supports all three as flags).
def strip_inline_flags(pattern)
  flags = +""
  cleaned = pattern.gsub(/\(\?([ims]+)\)/) do
    flags << Regexp.last_match(1)
    ""
  end
  [cleaned, flags.chars.uniq.sort.join]
end

# Go/Python named groups use (?P<name>...) and $name in the replacement. JavaScript
# spells them (?<name>...) and $<name>, and throws on the Go/Python form, so rewrite
# both parts whenever the pattern declares named groups.
def translate_named_groups(regex, replacement)
  names = regex.scan(/\(\?P<([A-Za-z_][A-Za-z0-9_]*)>/).flatten
  return [regex, replacement] if names.empty?
  regex = regex.gsub(/\(\?P<([A-Za-z_][A-Za-z0-9_]*)>/, '(?<\1>')
  names.each do |name|
    replacement = replacement.gsub(/\$#{Regexp.escape(name)}(?![A-Za-z0-9_])/, "$<#{name}>")
  end
  [regex, replacement]
end

def replace_rules(value)
  return nil if value.nil?
  list = value.is_a?(Array) ? value : [value]
  list.map do |rule|
    abort_conversion("replace rule must be a mapping") unless rule.is_a?(Hash)
    regex, with = translate_named_groups(escape_go_regex(rule.fetch("regex")), go_replace(rule["with"]))
    regex, flags = strip_inline_flags(regex)
    spec = { "regex" => regex, "with" => with }
    spec["flags"] = flags unless flags.empty?
    spec
  end
end

def field_spec(node)
  case node
  when String
    { "selector" => repair_xpath(node) }
  when Hash
    unknown = node.keys - %w[selector fixed concat split postProcess]
    abort_conversion("unsupported field keys: #{unknown.join(', ')}") unless unknown.empty?
    spec = {}
    spec["fixed"] = node["fixed"] if node.key?("fixed")
    spec["selector"] = repair_xpath(node["selector"]) if node.key?("selector")
    spec["concat"] = node["concat"] if node.key?("concat")
    spec["split"] = node["split"] if node.key?("split")
    if node["postProcess"]
      spec["post"] = node["postProcess"].map do |step|
        abort_conversion("postProcess entry must be a mapping") unless step.is_a?(Hash)
        abort_conversion("postProcess must contain exactly one action") unless step.length == 1
        name, argument = step.first
        abort_conversion("unsupported postProcess: #{name}") unless SUPPORTED_POST.include?(name)
        case name
        when "replace" then { "replace" => replace_rules(argument) }
        when "map"
          abort_conversion("map postProcess must be a mapping") unless argument.is_a?(Hash)
          { "map" => argument.to_h { |key, value| [key.to_s, value.to_s] } }
        when "subtractDays" then { "subtractDays" => true }
        when "javascript" then { "js" => js_step(argument) }
        when "subScraper"
          nested = argument.is_a?(String) ? { "selector" => argument } : argument
          abort_conversion("subScraper must be a selector or a mapping") unless nested.is_a?(Hash)
          { "subScraper" => field_spec(nested) }
        else { "parseDate" => argument.to_s }
        end
      end
    end
    spec
  else
    abort_conversion("unsupported field value: #{node.class}")
  end
end

def name_spec(node)
  return nil if node.nil?
  node = node["Name"] if node.is_a?(Hash) && node.key?("Name")
  field_spec(node)
end

def build_fields(scene)
  fields = {}
  %w[Title Details Date ProductionDate Image Code URL URLs].each do |name|
    fields[name] = field_spec(scene[name]) if scene.key?(name)
  end
  %w[Performers Tags Director].each do |name|
    spec = name_spec(scene[name])
    fields[name] = spec if spec
  end
  fields["Studio"] = name_spec(scene["Studio"]) if scene.key?("Studio")
  fields
end

def scene_parts(rule, action, scraper)
  case action
  when "scrapeJson"
    node = rule.dig("jsonScrapers", scraper)
    abort_conversion("missing jsonScrapers.#{scraper}.scene") unless node.is_a?(Hash) && node["scene"].is_a?(Hash)
    variables = {}
    (node["common"] || {}).each do |key, value|
      abort_conversion("jsonScraper common keys must start with '$': #{key}") unless key.to_s.start_with?("$")
      variables[key.to_s.delete_prefix("$")] = value.to_s
    end
    [node["scene"], variables]
  when "scrapeXPath"
    node = rule.dig("xPathScrapers", scraper)
    abort_conversion("missing xPathScrapers.#{scraper}") unless node.is_a?(Hash)
    # A scraper definition may also carry gallery/performer nodes; this tool only
    # converts the scene resource, so ignore the others instead of aborting the
    # whole scene conversion.
    abort_conversion("missing xPathScrapers.#{scraper}.scene") unless node["scene"].is_a?(Hash)
    variables = {}
    (node["common"] || {}).each do |key, value|
      abort_conversion("xPathScraper common keys must start with '$': #{key}") unless key.to_s.start_with?("$")
      variables[key.to_s.delete_prefix("$")] = value.to_s
    end
    [node["scene"], variables]
  end
end

def branch_spec(entry, default_template)
  action = entry["action"]
  template = entry["queryURL"]
  if template.nil?
    abort_conversion("scrapeJson entries require queryURL") if action == "scrapeJson"
    template = default_template
  end
  raw = entry["queryURLReplace"]
  abort_conversion("queryURLReplace must be a mapping") unless raw.nil? || raw.is_a?(Hash)
  replace = (raw || {}).to_h do |placeholder, rules|
    [placeholder.to_s, replace_rules(rules) || []]
  end
  {
    "scraper" => entry["scraper"],
    "template" => template,
    "replace" => replace,
    "accept" => entry["url"] && Array(entry["url"]),
  }
end

def uses_subtract_days?(fields)
  fields.values.any? do |spec|
    spec.is_a?(Hash) && Array(spec["post"]).any? { |step| step.key?("subtractDays") }
  end
end

# Inline `javascript` postProcessors run as `function(value) { ... }` bodies.
# Stash wraps the snippet in `(function(){ ... })()` with `value` in scope, so a
# function parameter is equivalent without needing a runtime `eval`.
def js_steps_source(steps)
  body = steps.each_with_index.map do |code, _index|
    indented = code.to_s.lines.map { |line| "      #{line}" }.join.chomp
    "    function (value) {\n#{indented}\n    }"
  end
  "const JS_STEPS = [\n#{body.join(",\n")}\n];\n\n"
end

def console_stub_source(steps)
  return "" unless steps.any? { |code| code.to_s.include?("console.") }
  "const console = { debug() {}, log() {}, warn() {}, error() {} };\n\n"
end

def apply_helpers_source
  <<~JS
    async function apply_steps(value, steps, parse) {
      for (const step of steps) {
        if (step.replace) value = replace(value, step.replace);
        if (step.parseDate) { const current = String(value ?? ""); if (!/^\\d{4}-\\d{2}-\\d{2}/.test(current)) value = parse_date(value, step.parseDate); }
        if (step.map) value = apply_map(value, step.map);
        if (step.subtractDays) value = subtract_days(value);
        if (step.js !== undefined) value = JS_STEPS[step.js](String(value ?? ""));
        if (step.subScraper) value = await subscrape(value, step.subScraper, parse);
      }
      return value;
    }

    async function subscrape(url, spec, parse) {
      const target = String(url ?? "").trim().replace(/^http:\\/\\//i, "https://");
      if (!target) return "";
      let doc;
      try { doc = await parse.load(target); } catch { return ""; }
      const found = parse.query(doc, spec.selector);
      if (!found.length) return "";
      const result = Object.hasOwn(spec, "concat") ? found.join(spec.concat) : found[0];
      return apply_steps(result, spec.post || [], parse);
    }
  JS
end

def xpath_reader_source(fetch: "http", options: "{ headers: HEADERS }")
  <<~JS
    async function read_xpath(data, spec, variables, ctx) {
      if (!spec) return null;
      if (Object.hasOwn(spec, "fixed")) return spec.fixed;
      const parse = {
        load: url => #{fetch}(ctx, url, #{options}),
        query: (doc, selector) => xpath(doc, selector, variables).map(row => clean(row.text)).filter(Boolean),
      };
      let value = xpath(data, spec.selector, variables).map(row => clean(row.text));
      if (Object.hasOwn(spec, "concat")) value = value.join(spec.concat);
      if (Object.hasOwn(spec, "split")) value = String(value ?? "").split(spec.split).map(part => part.trim()).filter(Boolean);
      const steps = spec.post || [];
      if (Array.isArray(value)) {
        const out = [];
        for (const part of value) out.push(await apply_steps(part, steps, parse));
        return out;
      }
      return apply_steps(value, steps, parse);
    }
  JS
end

def json_reader_source(fetch: "json", options: '{ headers: { Accept: "application/json", ...HEADERS } }')
  <<~JS
    async function read_json(data, spec, ctx) {
      if (!spec) return null;
      if (Object.hasOwn(spec, "fixed")) return spec.fixed;
      const parse = {
        load: url => #{fetch}(ctx, url, #{options}),
        query: (doc, selector) => strings(gjson(doc, selector)),
      };
      let value = gjson(data, spec.selector);
      if (Object.hasOwn(spec, "concat")) value = strings(value).join(spec.concat);
      if (Object.hasOwn(spec, "split")) value = String(value ?? "").split(spec.split).map(part => part.trim()).filter(Boolean);
      const steps = spec.post || [];
      if (Array.isArray(value)) {
        const out = [];
        for (const part of value) out.push(await apply_steps(part, steps, parse));
        return out;
      }
      return apply_steps(value, steps, parse);
    }
  JS
end

url_entries = entries(rule["sceneByURL"])
fragment_entries = entries(rule["sceneByFragment"])
abort_conversion("no sceneByURL or sceneByFragment entries") if url_entries.empty? && fragment_entries.empty?
all_entries = url_entries + fragment_entries
actions = all_entries.map { |entry| entry["action"] }.uniq
abort_conversion("only #{SUPPORTED_ACTIONS.join('/')} is supported, found #{actions.join(', ')}") unless actions.all? { |action| SUPPORTED_ACTIONS.include?(action) }
scraper_names = all_entries.map { |entry| entry["scraper"] }.uniq
abort_conversion("every entry must name a scraper") if scraper_names.any?(&:nil?)

multi = url_entries.length > 1 || fragment_entries.length > 1 || scraper_names.length > 1

headers = {}
Array(rule.dig("driver", "headers")).each do |header|
  abort_conversion("driver header must be a mapping") unless header.is_a?(Hash)
  value = header.fetch("Value").to_s
  # Empty placeholder headers in upstream driver blocks (for example a blank
  # User-Agent/Cookie) would otherwise shadow the per-user config values.
  next if value.empty?
  headers[header.fetch("Key")] = value
end

# Stash's `driver` block asks the old TypeScript service to render the page in a
# real browser (puppeteer); the Rust host exposes that as the `browser_*`
# helpers. Carry its cookies/sleep into the browser fetch options.
use_cdp = rule.dig("driver", "useCDP") == true
driver_sleep = rule.dig("driver", "sleep")
browser_wait_ms = driver_sleep.nil? ? nil : (Float(driver_sleep) * 1000).round
browser_cookies = Array(rule.dig("driver", "cookies")).flat_map do |entry|
  next [] unless entry.is_a?(Hash)
  Array(entry["Cookies"]).filter_map do |cookie|
    next unless cookie.is_a?(Hash)
    name = cookie["Name"].to_s
    next if name.empty?
    "#{name}=#{cookie["Value"]}"
  end
end.join("; ")
browser_option_parts = ["headers: HEADERS"]
browser_option_parts << "cookies: #{browser_cookies.inspect}" unless browser_cookies.empty?
browser_option_parts << "wait_ms: #{browser_wait_ms}" unless browser_wait_ms.nil?
browser_options = "{ #{browser_option_parts.join(', ')} }"

url_hosts = url_entries.flat_map do |entry|
  Array(entry["url"]).filter_map { |fragment| normalize_domain(fragment) }
end

# action label used in the header comment; the batch checker keys off the
# literal "native QuickJS scrapeXPath" prefix, so keep scrapeXPath first.
action_label =
  if actions.include?("scrapeXPath")
    actions.include?("scrapeJson") ? "scrapeXPath+scrapeJson" : "scrapeXPath"
  else
    "scrapeJson"
  end

if multi
  scenes = {}
  scraper_names.each do |name|
    entry = all_entries.find { |item| item["scraper"] == name }
    scene, variables = scene_parts(rule, entry["action"], name)
    # Group membership maps to the group resource, which this service does not
    # model; drop it rather than aborting the whole scene conversion.
    scene = scene.reject { |key, _| key == "Groups" }
    unknown_fields = scene.keys - SUPPORTED_FIELDS
    abort_conversion("unsupported scene fields in #{name}: #{unknown_fields.join(', ')}") unless unknown_fields.empty?
    abort_conversion("missing Title in #{name}") unless scene["Title"]
    fields = build_fields(scene)
    if entry["action"] == "scrapeJson"
      fields = substitute_fields(fields, resolve_variables(variables))
      variables = {}
    end
    scenes[name] = {
      "action" => entry["action"],
      "variables" => variables,
      "fields" => fields,
    }
  end

  operations = {}
  operations["url"] = url_entries.map { |entry| branch_spec(entry, "{url}") } unless url_entries.empty?
  operations["fragment"] = fragment_entries.map { |entry| branch_spec(entry, "{filename}") } unless fragment_entries.empty?

  template_hosts = operations.values.flatten.filter_map do |spec|
    next nil unless spec["template"].start_with?("https://")
    host = host_of(spec["template"])
    # A placeholder extending the authority (for example `en.example{filename}`)
    # is not a usable hostname; the real domains come from the URL fragments.
    host.include?("{") ? nil : normalize_domain(host)
  end
  sub_hosts = scenes.values.flat_map { |scene| replace_hosts(scene["fields"]) }
  query_hosts = query_replace_hosts(operations)
  domains = (template_hosts + url_hosts + query_hosts + sub_hosts).compact.uniq.sort
  capabilities = operations.keys
  xpath = scenes.values.any? { |scene| scene["action"] == "scrapeXPath" }
  json = scenes.values.any? { |scene| scene["action"] == "scrapeJson" }
  subtract = scenes.values.any? { |scene| uses_subtract_days?(scene["fields"]) }

  xpath_fetch = use_cdp ? "browser_http" : "http"
  json_fetch = use_cdp ? "browser_json" : "json"
  xpath_options = use_cdp ? "BROWSER_OPTIONS" : "{ headers: HEADERS }"
  json_options = use_cdp ? "{ ...BROWSER_OPTIONS, headers: { Accept: \"application/json\", ...HEADERS } }" : "{ headers: { Accept: \"application/json\", ...HEADERS } }"

  import_parts = []
  import_parts << xpath_fetch if xpath
  import_parts << "xpath" if xpath
  import_parts << json_fetch if json
  import_parts << "gjson" if json
  import_parts += %w[parse_date replace strings clean item cookie_config_schema]
  import_parts << "subtract_days"
  imports = import_parts.join(", ")

  readers = []
  readers << apply_helpers_source
  readers << xpath_reader_source(fetch: xpath_fetch, options: xpath_options) if xpath
  readers << json_reader_source(fetch: json_fetch, options: json_options) if json
  console_stub = console_stub_source($js_steps)
  js_steps_const = js_steps_source($js_steps)

  data_expr =
    if use_cdp
      'scene.action === "scrapeJson" ? await browser_json(ctx, target, { ...BROWSER_OPTIONS, headers: { Accept: "application/json", ...HEADERS } }) : await browser_http(ctx, target, BROWSER_OPTIONS)'
    else
      'scene.action === "scrapeJson" ? await json(ctx, target, { headers: { Accept: "application/json", ...HEADERS } }) : await http(ctx, target, { headers: HEADERS })'
    end
  browser_options_const = use_cdp ? "const BROWSER_OPTIONS = #{browser_options};\n\n" : ""

  generated = <<~JS
    // SPDX-License-Identifier: AGPL-3.0-only
    // Adapted from stashapp/CommunityScrapers #{options[:upstream] || File.basename(rule_path)}.
    // Upstream commit: #{options[:commit]}. Upstream sha256: #{digest}.
    // Generated by tools/stash_convert.rb; manual edits are not preserved.
    // Modified: native QuickJS #{action_label} #{capabilities.join(" and ")} operations with TMDB-style output.
    import { #{imports} } from "@media/core";

    export const manifest = {
      id: #{source_id.inspect}, name: #{rule.fetch("name").to_s.inspect}, version: #{options[:version].inspect},
      category: "adult", domains: #{domains.inspect}, default_enabled: false,
      capabilities: { media: #{capabilities.inspect} },
    };
    export { cookie_config_schema as config_schema };

    const SCENES = #{JSON.pretty_generate(scenes)};
    const OPERATIONS = #{JSON.pretty_generate(operations)};
    const HEADERS = #{JSON.pretty_generate(headers)};
    #{browser_options_const}
    function apply_map(value, table) {
      if (value === null || value === undefined) return value;
      return Object.hasOwn(table, String(value)) ? table[String(value)] : value;
    }

    #{console_stub}#{js_steps_const}#{readers.join("\n")}
    function scalar(value) {
      if (Array.isArray(value)) value = value.find(row => row !== null && row !== undefined && String(row).trim() !== "");
      return value === null || value === undefined ? "" : clean(String(value));
    }

    async function scrape(ctx, operation) {
      const branches = OPERATIONS[operation];
      if (!branches || branches.length === 0) throw new Error("unsupported operation: " + operation);
      const key = operation === "url"
        ? String(ctx.url ?? "").trim()
        : String(ctx.filename ?? ctx.title ?? ctx.catalog_number ?? ctx.fingerprint ?? "").trim();
      if (!key) throw new Error("missing " + operation + " input");
      const spec = operation === "url"
        ? branches.find(branch => !branch.accept || branch.accept.some(fragment => key.includes(fragment)))
        : (branches.find(branch => branch.accept && branch.accept.some(fragment => key.includes(fragment))) || branches[0]);
      if (!spec) throw new Error("URL does not belong to this source");
      const scene = SCENES[spec.scraper];
      if (!scene) throw new Error("unknown scraper: " + spec.scraper);
      const read = (data, spec) => scene.action === "scrapeJson" ? read_json(data, spec, ctx) : read_xpath(data, spec, scene.variables, ctx);
      const values = operation === "url" ? { url: key } : {};
      for (const name of Object.keys(spec.replace || {})) {
        let value = name === "url" ? key : String(ctx[name] ?? "").trim();
        if (!value) continue;
        for (const rule of spec.replace[name]) value = value.replace(new RegExp(rule.regex, "gu" + String(rule.flags ?? "").replace(/[gu]/g, "")), rule.with);
        values[name] = value;
      }
      const target = spec.template
        .replace(/\\{([a-z_]+)\\}/g, (match, name) => Object.hasOwn(values, name) ? values[name] : (operation === "url" ? key : String(ctx[name] ?? "").trim()))
        .replace(/\\{\\}/g, () => key);
      if (!target) throw new Error("missing " + operation + " query URL");
      const data = #{data_expr};
      const FIELDS = scene.fields;
      const title = scalar(await read(data, FIELDS.Title));
      if (!title) throw new Error("upstream record has no title");
      const code = scalar(await read(data, FIELDS.Code)) || null;
      const homepage = scalar(await read(data, FIELDS.URL)) || scalar(await read(data, FIELDS.URLs)) || (operation === "url" ? key : "");
      const identity = values[operation === "url" ? "url" : "filename"];
      const id = code || identity || key;
      if (!id) throw new Error("upstream record has no stable ID");
      const studio = scalar(await read(data, FIELDS.Studio));
      return item(id, title, homepage, {
        media_type: "movie", catalog_number: code,
        overview: scalar(await read(data, FIELDS.Details)) || null,
        release_date: (await read(data, FIELDS.Date)) || (await read(data, FIELDS.ProductionDate)) || null,
        poster_path: scalar(await read(data, FIELDS.Image)) || null,
        genres: strings(await read(data, FIELDS.Tags)).map(name => ({ id: null, name: clean(name) })),
        production_companies: studio ? [{ id: null, name: studio, logo_path: null, origin_country: null }] : [],
        credits: {
          cast: strings(await read(data, FIELDS.Performers)).map((name, order) => ({ id: null, name: clean(name), order, character: null, profile_path: null })),
          crew: strings(await read(data, FIELDS.Director)).map(name => ({ id: null, name: clean(name), job: "Director", department: "Directing", profile_path: null })),
        },
      });
    }

    export async function url(ctx) { return scrape(ctx, "url"); }
    export async function fragment(ctx) { return scrape(ctx, "fragment"); }
  JS

  output = options[:output] || File.join("scripts", "#{source_id}.js")
  File.write(output, generated)
  puts "wrote #{output}"
  exit
end

# Single-scraper source: one entry per operation.
action = actions.first
scraper = scraper_names.first
scene, variables = scene_parts(rule, action, scraper)
# Group membership maps to the group resource, which this service does not
# model; drop it rather than aborting the whole scene conversion.
scene = scene.reject { |key, _| key == "Groups" }

unknown_fields = scene.keys - SUPPORTED_FIELDS
abort_conversion("unsupported scene fields: #{unknown_fields.join(', ')}") unless unknown_fields.empty?
abort_conversion("missing Title") unless scene["Title"]

def operation_spec(entry, default_template, action)
  template = entry["queryURL"]
  if template.nil?
    abort_conversion("scrapeJson entries require queryURL") if action == "scrapeJson"
    template = default_template
  end
  raw = entry["queryURLReplace"]
  abort_conversion("queryURLReplace must be a mapping") unless raw.nil? || raw.is_a?(Hash)
  replace = (raw || {}).to_h do |placeholder, rules|
    [placeholder.to_s, replace_rules(rules) || []]
  end
  {
    "template" => template,
    "replace" => replace,
    "accept" => entry["url"] && Array(entry["url"]),
  }
end

operations = {}
operations["url"] = operation_spec(url_entries.first, "{url}", action) unless url_entries.empty?
operations["fragment"] = operation_spec(fragment_entries.first, "{filename}", action) unless fragment_entries.empty?

template_hosts = operations.values.filter_map do |spec|
  next nil unless spec["template"].start_with?("https://")
  host = host_of(spec["template"])
  host.include?("{") ? nil : normalize_domain(host)
end
fields = build_fields(scene)
fields = substitute_fields(fields, resolve_variables(variables)) if action == "scrapeJson"
sub_hosts = replace_hosts(fields)
query_hosts = query_replace_hosts(operations)
domains = (template_hosts + url_hosts + query_hosts + sub_hosts).compact.uniq.sort
subtract = uses_subtract_days?(fields)
capabilities = operations.keys

if action == "scrapeXPath"
  fetch = use_cdp ? "browser_http" : "http"
  reader_options = use_cdp ? "BROWSER_OPTIONS" : "{ headers: HEADERS }"
  reader_func = xpath_reader_source(fetch: fetch, options: reader_options)
  import_parts = [fetch, "xpath"] + %w[parse_date replace strings clean item cookie_config_schema]
  import_parts << "subtract_days"
  imports = import_parts.join(", ")
  reader = "#{apply_helpers_source}\n#{reader_func}\nfunction read(data, spec, ctx) { return read_xpath(data, spec, VARIABLES, ctx); }\n"
  variables_const = "const VARIABLES = #{JSON.pretty_generate(variables)};\n\n"
  fetch_input = use_cdp ? "const data = await browser_http(ctx, target, BROWSER_OPTIONS);" : "const data = await http(ctx, target, { headers: HEADERS });"
else
  fetch = use_cdp ? "browser_json" : "json"
  reader_options = use_cdp ? "{ ...BROWSER_OPTIONS, headers: { Accept: \"application/json\", ...HEADERS } }" : "{ headers: { Accept: \"application/json\", ...HEADERS } }"
  reader_func = json_reader_source(fetch: fetch, options: reader_options)
  import_parts = [fetch, "gjson"] + %w[parse_date replace strings clean item cookie_config_schema]
  import_parts << "subtract_days"
  imports = import_parts.join(", ")
  reader = "#{apply_helpers_source}\n#{reader_func}\nfunction read(data, spec, ctx) { return read_json(data, spec, ctx); }\n"
  variables_const = ""
  fetch_input = use_cdp ? "const data = await browser_json(ctx, target, { ...BROWSER_OPTIONS, headers: { Accept: \"application/json\", ...HEADERS } });" : "const data = await json(ctx, target, { headers: { Accept: \"application/json\", ...HEADERS } });"
end

browser_options_const = use_cdp ? "const BROWSER_OPTIONS = #{browser_options};\n\n" : ""

console_stub = console_stub_source($js_steps)
js_steps_const = js_steps_source($js_steps)

generated = <<~JS
  // SPDX-License-Identifier: AGPL-3.0-only
  // Adapted from stashapp/CommunityScrapers #{options[:upstream] || File.basename(rule_path)}.
  // Upstream commit: #{options[:commit]}. Upstream sha256: #{digest}.
  // Generated by tools/stash_convert.rb; manual edits are not preserved.
  // Modified: native QuickJS #{action} #{capabilities.join(" and ")} operations with TMDB-style output.
  import { #{imports} } from "@media/core";

  export const manifest = {
    id: #{source_id.inspect}, name: #{rule.fetch("name").to_s.inspect}, version: #{options[:version].inspect},
    category: "adult", domains: #{domains.inspect}, default_enabled: false,
    capabilities: { media: #{capabilities.inspect} },
  };
  export { cookie_config_schema as config_schema };

  const FIELDS = #{JSON.pretty_generate(fields)};
  const OPERATIONS = #{JSON.pretty_generate(operations)};
  const HEADERS = #{JSON.pretty_generate(headers)};
  #{browser_options_const}
  function apply_map(value, table) {
    if (value === null || value === undefined) return value;
    return Object.hasOwn(table, String(value)) ? table[String(value)] : value;
  }

  #{console_stub}#{js_steps_const}#{variables_const}#{reader}
  function scalar(value) {
    if (Array.isArray(value)) value = value.find(row => row !== null && row !== undefined && String(row).trim() !== "");
    return value === null || value === undefined ? "" : clean(String(value));
  }

  async function scrape(ctx, operation) {
    const spec = OPERATIONS[operation];
    if (!spec) throw new Error("unsupported operation: " + operation);
    const key = operation === "url"
      ? String(ctx.url ?? "").trim()
      : String(ctx.filename ?? ctx.title ?? ctx.catalog_number ?? ctx.fingerprint ?? "").trim();
    if (!key) throw new Error("missing " + operation + " input");
    if (operation === "url" && spec.accept && !spec.accept.some(fragment => key.includes(fragment))) throw new Error("URL does not belong to this source");
    const values = operation === "url" ? { url: key } : {};
    for (const name of Object.keys(spec.replace || {})) {
      let value = name === "url" ? key : String(ctx[name] ?? "").trim();
      if (!value) continue;
      for (const rule of spec.replace[name]) value = value.replace(new RegExp(rule.regex, "gu" + String(rule.flags ?? "").replace(/[gu]/g, "")), rule.with);
      values[name] = value;
    }
    const target = spec.template
      .replace(/\\{([a-z_]+)\\}/g, (match, name) => Object.hasOwn(values, name) ? values[name] : (operation === "url" ? key : String(ctx[name] ?? "").trim()))
      .replace(/\\{\\}/g, () => key);
    if (!target) throw new Error("missing " + operation + " query URL");
    #{fetch_input}
    const title = scalar(await read(data, FIELDS.Title, ctx));
    if (!title) throw new Error("upstream record has no title");
    const code = scalar(await read(data, FIELDS.Code, ctx)) || null;
    const homepage = scalar(await read(data, FIELDS.URL, ctx)) || scalar(await read(data, FIELDS.URLs, ctx)) || (operation === "url" ? key : "");
    const identity = values[operation === "url" ? "url" : "filename"];
    const id = code || identity || key;
    if (!id) throw new Error("upstream record has no stable ID");
    const studio = scalar(await read(data, FIELDS.Studio, ctx));
    return item(id, title, homepage, {
      media_type: "movie", catalog_number: code,
      overview: scalar(await read(data, FIELDS.Details, ctx)) || null,
      release_date: (await read(data, FIELDS.Date, ctx)) || (await read(data, FIELDS.ProductionDate, ctx)) || null,
      poster_path: scalar(await read(data, FIELDS.Image, ctx)) || null,
      genres: strings(await read(data, FIELDS.Tags, ctx)).map(name => ({ id: null, name: clean(name) })),
      production_companies: studio ? [{ id: null, name: studio, logo_path: null, origin_country: null }] : [],
      credits: {
        cast: strings(await read(data, FIELDS.Performers, ctx)).map((name, order) => ({ id: null, name: clean(name), order, character: null, profile_path: null })),
        crew: strings(await read(data, FIELDS.Director, ctx)).map(name => ({ id: null, name: clean(name), job: "Director", department: "Directing", profile_path: null })),
      },
    });
  }

  export async function url(ctx) { return scrape(ctx, "url"); }
  export async function fragment(ctx) { return scrape(ctx, "fragment"); }
JS

output = options[:output] || File.join("scripts", "#{source_id}.js")
File.write(output, generated)
puts "wrote #{output}"
