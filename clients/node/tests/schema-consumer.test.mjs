import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";
import Ajv2020 from "ajv/dist/2020.js";

const bundle = JSON.parse(await readFile(new URL("../src/generated/schema-bundle.json", import.meta.url), "utf8"));
const compile = (schema) => new Ajv2020({ strict: false, validateFormats: false }).compile({ ...schema, $defs: bundle.$defs });

test("canonical method schemas reject invalid arguments and preserve null optionals", () => {
  const evaluate = compile(bundle.methods["eval"].params);
  assert.equal(evaluate({ pageId: "page-1", code: "()=>42", function: true }), true);
  assert.equal(evaluate({ code: "()=>42" }), false);
  assert.equal(evaluate({ pageId: 7, code: "()=>42" }), false);
  assert.equal(evaluate({ pageId: "page-1", code: 42 }), false);
  const list = compile(bundle.methods["operations.list"].params);
  assert.equal(list({ limit: 10, before_ms: null }), true);
  assert.equal(list({ limit: -1 }), false);
  assert.equal(list({ before_ms: Number.MAX_SAFE_INTEGER + 1 }), false);
});

test("browser session metadata requires truthful ownership and version fields", () => {
  for (const method of ["browser.launch", "browser.connect"]) {
    const session = compile(bundle.methods[method].result);
    for (const ownership of ["owned", "borrowed"]) {
      assert.equal(session({ ownership, browserVersion: "Chrome/156.0.8078.80" }), true);
    }
    for (const result of [{}, { ownership: "owned" }, { ownership: "unknown", browserVersion: "Chrome/155" }]) {
      assert.equal(session(result), false);
    }
  }
});

test("viewport schemas reject malformed CSS dimensions and device scale factors", () => {
  const viewport = compile(bundle.methods["emulate"].params);
  const valid = { pageId: "page-1", width: 640, height: 360, dpr: 2, desktop: true };
  assert.equal(viewport(valid), true);
  assert.equal(viewport({ pageId: "page-1", reset: true }), true);
  for (const invalid of [
    { ...valid, height: -1 },
    { ...valid, width: 1.5 },
    { ...valid, width: 4294967296 },
    { ...valid, dpr: "2" },
    { ...valid, desktop: "yes" },
  ]) assert.equal(viewport(invalid), false);
});
