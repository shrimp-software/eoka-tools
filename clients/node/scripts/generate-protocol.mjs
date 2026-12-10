import { spawnSync } from "node:child_process";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { expandBundle, generateProtocol, stableJson } from "./schema-to-typescript.mjs";
import { generateGoOperations } from "./go-catalog.mjs";
import { generatePythonCodes, generatePythonOperations, generatePythonWaits } from "./py-catalog.mjs";
import { readdirSync, readFileSync } from "node:fs";

const packageRoot = resolve(import.meta.dirname, "..");
const repositoryRoot = resolve(packageRoot, "../..");
const args = process.argv.slice(2);
let schemaPath;
let check = false;
for (let index = 0; index < args.length; index += 1) {
  if (args[index] === "--check") check = true;
  else if (args[index] === "--schema" && args[index + 1]) schemaPath = resolve(args[++index]);
  else throw new Error(`Unknown or incomplete argument: ${args[index]}`);
}

let input;
if (schemaPath) input = await readFile(schemaPath, "utf8");
else {
  const exportResult = spawnSync("cargo", ["run", "--quiet", "--locked", "-p", "eoka-protocol", "--bin", "export-sidecar-schema"], {
    cwd: repositoryRoot,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
    stdio: ["ignore", "pipe", "inherit"],
  });
  if (exportResult.error) throw exportResult.error;
  if (exportResult.status !== 0) throw new Error(`Schema export exited with status ${exportResult.status}`);
  input = exportResult.stdout;
}
const compact = JSON.parse(input);
const bundle = expandBundle(compact);

const catalog = [...bundle.catalogMethods].sort();
const pascal = method => method.split(/[._]/).map(part => part[0].toUpperCase() + part.slice(1)).join("");
const initialisms = new Map(["url", "id", "cdp", "js", "ip", "http", "json", "dom", "html", "api", "uuid", "spa"].map(word => [word, word.toUpperCase()]));
const goWords = words => words.map(word => initialisms.get(word.toLowerCase()) ?? word[0].toUpperCase() + word.slice(1)).join("");
const goPascal = method => goWords(method.split(/[._]/));
const goWire = code => goWords(code.match(/[A-Z][a-z0-9]*/g) ?? [code]);
const camel = method => pascal(method).replace(/^./, first => first.toLowerCase());
const needsInput = method => (bundle.methods[method].params.required ?? []).some(name => name !== "pageId");
const pyHeader = "# Generated from the eoka operation catalog by clients/node/scripts/generate-protocol.mjs. Do not edit.";
const header = "// Generated from the eoka operation catalog by scripts/generate-protocol.mjs. Do not edit.";

const nodeCatalog = `${header}
import type { CallOptions } from "../client.js";
import type { MethodParams, MethodResults } from "./protocol.js";

export const catalogMethods: readonly CatalogMethod[] = ${JSON.stringify(catalog)};
/** A method name from the eoka operation catalog. */
export type CatalogMethod = ${catalog.map(method => JSON.stringify(method)).join(" | ")};
/** The declared fields of a generated params type, without its index signature. */
export type Declared<T> = { [K in keyof T as string extends K ? never : number extends K ? never : K]: T[K] };
/** An operation's input without the page ID, which the page supplies. */
export type CatalogInput<M extends CatalogMethod> = Omit<Declared<MethodParams[M]>, "pageId">;

export interface CatalogPage {
  readonly id: string;
  invoke<M extends CatalogMethod>(method: M, params: MethodParams[M], options?: CallOptions): Promise<MethodResults[M]>;
}

/** Every catalog operation as a method bound to one page. Inputs and results are the wire types. */
export interface CatalogOperations {
${catalog.map(method => `  /** Calls the catalog operation ${JSON.stringify(method)} on the page. */\n  ${camel(method)}(input${needsInput(method) ? "" : "?"}: CatalogInput<${JSON.stringify(method)}>, options?: CallOptions): Promise<MethodResults[${JSON.stringify(method)}]>;`).join("\n")}
}

export function catalogOperations(page: CatalogPage): CatalogOperations {
  const call = <M extends CatalogMethod>(method: M, input: CatalogInput<M>, options?: CallOptions) =>
    page.invoke(method, { ...input, pageId: page.id } as MethodParams[M], options);
  return {
${catalog.map(method => `    ${camel(method)}: (input: CatalogInput<${JSON.stringify(method)}>${needsInput(method) ? "" : " = {}"}, options?: CallOptions) => call(${JSON.stringify(method)}, input, options),`).join("\n")}
  };
}
`;

const goCatalog = `${header}

package eoka

const (
${(() => { const width = Math.max(...catalog.map(method => goPascal(method).length)) + 2; return catalog.map(method => `\t${`op${goPascal(method)}`.padEnd(width)} = ${JSON.stringify(method)}`).join("\n"); })()}
)
`;

const wireCodes = bundle.types.ErrorCode.enum;
const detailCodes = bundle.types.DetailCode.enum;
const detailName = code => `Code${goWords(code.split("_"))}`;
const goCodeColumn = (names) => Math.max(...names.map(name => name.length)) + 1;
const detailWidth = goCodeColumn(detailCodes.map(detailName));
const detailInfo = new Map(bundle.detailCodes.map(entry => [entry.code, entry]));
const goSentence = text => text.replace(/\s+/g, " ").trim();
const goCodes = `${header.replace("operation catalog", "schema bundle")}

package eoka

const (
${wireCodes.map(code => `\t// Class${goWire(code)} is the protocol error class ${JSON.stringify(code)}. Error.Class holds a\n\t// class; Error.Detail.Code holds the precise Code* reason.\n\tClass${goWire(code)} ErrorClass = ${JSON.stringify(code)}`).join("\n\n")}
)

const (
${detailCodes.map(code => {
  const info = detailInfo.get(code);
  return `\t// ${detailName(code)} is the ${JSON.stringify(code)} reason, reported in class ${info.class}. ${goSentence(info.hint)}\n\t${detailName(code)} Code = ${JSON.stringify(code)}`;
}).join("\n\n")}
)

var codeHints = map[Code]string{
${detailCodes.map(code => `\t${`${detailName(code)}:`.padEnd(detailWidth + 1)}${JSON.stringify(goSentence(detailInfo.get(code).hint))},`).join("\n")}
}

var codeClasses = map[Code]ErrorClass{
${detailCodes.map(code => `\t${`${detailName(code)}:`.padEnd(detailWidth + 1)}Class${goWire(detailInfo.get(code).class)},`).join("\n")}
}
`;

const waitName = /^(?:ms|timeout|settle_ms|\w*timeout_?ms)$/i;
const waitFields = (root, schema, path = []) => {
  const candidate = schema.anyOf?.find(item => item.$ref !== undefined || item.properties !== undefined) ?? schema;
  const definition = candidate.$ref === undefined ? candidate : root.$defs?.[candidate.$ref.replace("#/$defs/", "")] ?? candidate;
  return Object.entries(definition.properties ?? {}).filter(([, property]) => typeof property !== "boolean").flatMap(([name, property]) => {
    if (waitName.test(name)) return [[[...path, name].join("."), typeof property.default === "number" ? property.default : 0]];
    return path.length === 0 ? waitFields(root, property, [name]) : [];
  });
};
const serverWaits = Object.fromEntries(Object.keys(bundle.methods).sort()
  .map(method => [method, Object.fromEntries(waitFields(bundle.methods[method].params, bundle.methods[method].params))])
  .filter(([, fields]) => Object.keys(fields).length > 0));
const goWaitWidth = Math.max(...Object.keys(serverWaits).map(method => JSON.stringify(method).length)) + 2;
const goWaitLines = Object.entries(serverWaits).map(([method, fields]) => `\t${`${JSON.stringify(method)}:`.padEnd(goWaitWidth)}{${Object.entries(fields).map(([path, fallback]) => `${JSON.stringify(path)}: ${fallback}`).join(", ")}},`);
const goWaits = `${header.replace("operation catalog", "schema bundle")}

package eoka

var serverWaits = map[string]map[string]int64{
${goWaitLines.join("\n")}
}
`;
const nodeWaits = `${header.replace("operation catalog", "schema bundle")}
import type { MethodName } from "./protocol.js";

export const serverWaits: { readonly [M in MethodName]?: Readonly<Record<string, number>> } = ${JSON.stringify(serverWaits, null, 2)};
`;

const nodeCodes = `${header.replace("operation catalog", "schema bundle")}
import type { DetailCode, ErrorCode } from "./protocol.js";

export interface DetailCodeInfo { readonly class: ErrorCode; readonly retryable: boolean | null; readonly hint: string }

export const detailCodes: { readonly [C in DetailCode]: DetailCodeInfo } = ${JSON.stringify(Object.fromEntries(bundle.detailCodes.map(entry => [entry.code, { class: entry.class, retryable: entry.retryable, hint: entry.hint }])), null, 2)};
`;

const goDirectory = resolve(packageRoot, "../go");
const goOperations = generateGoOperations({ bundle, catalog, goPascal, reserved: new Set(["Client", "New"]), header });

const artifacts = [
  ["src/generated/protocol.ts", generateProtocol(bundle)],
  ["src/generated/schema-bundle.json", `${JSON.stringify(stableJson(compact), null, 2)}\n`],
  ["src/generated/catalog.ts", nodeCatalog],
  ["src/generated/waits.ts", nodeWaits],
  ["src/generated/codes.ts", nodeCodes],
  ["../go/catalog_generated.go", goCatalog],
  ["../go/codes_generated.go", goCodes],
  ["../go/waits_generated.go", goWaits],
  ["../go/ops/ops_generated.go", goOperations],
  ["../python/src/eoka/_codes.py", generatePythonCodes({ bundle, header: pyHeader.replace("operation catalog", "schema bundle") })],
  ["../python/src/eoka/_waits.py", generatePythonWaits({ serverWaits, header: pyHeader.replace("operation catalog", "schema bundle") })],
  ["../python/src/eoka/ops.py", generatePythonOperations({ bundle, catalog, header: pyHeader })],
];
const docPath = resolve(repositoryRoot, "docs/protocol.md");
const [docStart, docEnd] = ["<!-- generated:methods -->", "<!-- /generated:methods -->"];
const fields = schema => Object.keys(schema.properties ?? {}).sort()
  .map(name => (schema.required ?? []).includes(name) ? `\`${name}\`` : `\`${name}?\``).join(", ") || "none";
const typeName = title => title.replace(/^Array_of_(.+)$/, "$1[]");
const registered = Object.keys(bundle.methods).filter(method => !catalog.includes(method)).sort();
const methodTable = [
  docStart,
  "<!-- Generated from the schema bundle by clients/node/scripts/generate-protocol.mjs. Do not edit. -->",
  "",
  "| Method | Params (`?` optional) | Result |",
  "| --- | --- | --- |",
  ...registered.map(method => `| \`${method}\` | ${fields(bundle.methods[method].params)} | \`${typeName(bundle.methods[method].result.title)}\` |`),
  "",
  `Catalog operations (${catalog.length}), each taking its catalog input plus \`pageId\`: ${catalog.map(method => `\`${method}\``).join(", ")}.`,
  docEnd,
].join("\n");
const doc = await readFile(docPath, "utf8");
const [before, rest] = doc.split(docStart);
if (rest === undefined || !rest.includes(docEnd)) throw new Error(`docs/protocol.md has no ${docStart} block`);
artifacts.push(["../../docs/protocol.md", before + methodTable + rest.slice(rest.indexOf(docEnd) + docEnd.length)]);

for (const [relative, content] of artifacts) {
  const path = resolve(packageRoot, relative);
  if (check) {
    let existing;
    try {
      existing = await readFile(path, "utf8");
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
      throw new Error(`Missing generated artifact: ${relative}; run npm run generate`);
    }
    if (existing !== content) throw new Error(`Stale generated artifact: ${relative}; run npm run generate`);
  } else {
    await mkdir(dirname(path), { recursive: true });
    await writeFile(path, content);
  }
}
