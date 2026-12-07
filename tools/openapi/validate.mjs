import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import SwaggerParser from "@apidevtools/swagger-parser";
import * as yaml from "js-yaml";

const root = new URL("../../", import.meta.url);
const read = path => readFileSync(new URL(path, root), "utf8");
const api = JSON.parse(read("docs/openapi.json"));
assert.deepEqual(yaml.load(read("docs/openapi.yaml")), api, "JSON and YAML contracts differ");
for (const file of ["docs/openapi.json", "docs/openapi.yaml"]) {
  await SwaggerParser.validate(fileURLToPath(new URL(file, root)), { resolve: { external: false } });
}

// Compare business route + method pairs, including every /api/v1 alias. Page
// routes and the self-hosted documentation assets are not business operations.
const page_routes = new Set(["/", "/profile", "/profile/", "/profile/home/index", "/frontend/index.html", "/frontend/{asset}"]);
const declared = new Set();
const source = read("src/api.rs").split("pub fn router(")[1].split("async fn frontend_page")[0];
for (const [, path, code] of source.matchAll(/\.route\(\s*"([^"]+)"\s*,([\s\S]*?)(?=\n\s*\.(?:route|layer|with_state)|\n\})/g)) {
  if (page_routes.has(path)) continue;
  for (const [, method] of code.matchAll(/\b(get|post|put|delete|patch|head|options)\s*\(/g)) declared.add(`${method} ${path}`);
}
const operations = new Set();
const operation_ids = new Set();
for (const [path, item] of Object.entries(api.paths)) {
  for (const [method, op] of Object.entries(item)) {
    operations.add(`${method} ${path}`);
    assert(!operation_ids.has(op.operationId), `duplicate operationId: ${op.operationId}`);
    operation_ids.add(op.operationId);
    const admin = path.includes("/admin/") || path === "/scripts/{id}";
    assert.deepEqual(op.security, admin ? [{ AdminBearer: [] }] : [], `incorrect security for ${method} ${path}`);
    if (op["x-alias-of"]) {
      const original = structuredClone(api.paths[op["x-alias-of"]][method]);
      delete original.operationId;
      const alias = structuredClone(op);
      delete alias.operationId;
      delete alias["x-alias-of"];
      assert.deepEqual(alias, original, `alias drift: ${path}`);
    }
  }
}
assert(declared.size > 40, "route extraction did not discover the business API");
assert.deepEqual([...operations].sort(), [...declared].sort(), "OpenAPI routes/methods drifted from axum");

// Match serialized model fields, flattening inheritance on both sides. This
// catches additions/removals in models.rs that would otherwise leave stale docs.
const structs = new Map();
for (const [, name, body] of read("src/models.rs").matchAll(/pub struct (\w+) \{([\s\S]*?)\n\}/g)) {
  const fields = [];
  let flatten = false;
  for (const line of body.split("\n")) {
    if (line.includes("#[serde(flatten)]")) flatten = true;
    const field = /pub (\w+): (.+),/.exec(line);
    if (field) { fields.push({ name: field[1], type: field[2], flatten }); flatten = false; }
  }
  structs.set(name, fields);
}
function rust_fields(name) {
  return structs.get(name).flatMap(field => field.flatten ? rust_fields(field.type) : [field.name]);
}
function properties(schema) {
  if (schema.$ref) return properties(api.components.schemas[schema.$ref.split("/").at(-1)]);
  return Object.assign({}, schema.properties, ...(schema.allOf || []).map(properties));
}
for (const name of structs.keys()) {
  assert(api.components.schemas[name], `missing model schema ${name}`);
  const expected = rust_fields(name);
  if (["MovieSummary", "TvSummary", "MovieDetails", "TvDetails"].includes(name)) expected.push("media_type");
  assert.deepEqual(Object.keys(properties(api.components.schemas[name])).sort(), expected.sort(), `serialized fields drifted for ${name}`);
}
console.log(`OpenAPI ${api.openapi}: JSON/YAML validated, ${operations.size} operations match axum, ${structs.size} model schemas match Rust.`);
