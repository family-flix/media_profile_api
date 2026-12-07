import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import vm from "node:vm";

test("Swagger bootstrap uses same-origin docs, supports PUT and keeps tokens in memory", () => {
  let initialize;
  let options;
  const bundle = config => { options = config; return { ready: true }; };
  bundle.presets = { apis: {} };
  const context = {
    window: { addEventListener: (event, callback) => { assert.equal(event, "DOMContentLoaded"); initialize = callback; } },
    SwaggerUIBundle: bundle,
  };
  vm.runInNewContext(readFileSync(new URL("../../docs/swagger/swagger-init.js", import.meta.url), "utf8"), context);
  initialize();
  assert.equal(options.url, "/openapi.json");
  assert(options.supportedSubmitMethods.includes("put"));
  assert.equal(options.persistAuthorization, false);
  assert.equal(options.queryConfigEnabled, false);
  assert.equal(options.validatorUrl, null);
  assert.equal(options.tryItOutEnabled, false);
  assert.equal(context.window.ui.ready, true);
});
