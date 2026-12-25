const annotations = new Set([
  "$schema", "$id", "$comment", "title", "description", "default", "examples",
  "deprecated", "readOnly", "writeOnly", "format", "contentEncoding", "contentMediaType",
  "minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum", "multipleOf",
  "minLength", "maxLength", "pattern", "minItems", "maxItems", "uniqueItems",
  "minProperties", "maxProperties",
]);
const structural = new Set([
  "$ref", "$defs", "type", "enum", "const", "anyOf", "oneOf",
  "allOf", "properties", "required", "additionalProperties", "items",
]);
const identifier = /^[A-Za-z_$][A-Za-z0-9_$]*$/;
const own = (value, key) => Object.hasOwn(value, key);
const compareEntries = ([a], [b]) => a < b ? -1 : a > b ? 1 : 0;
const sortedEntries = (value) => Object.entries(value).sort(compareEntries);

export function stableJson(value) {
  if (Array.isArray(value)) return value.map(stableJson);
  if (value !== null && typeof value === "object") {
    return Object.fromEntries(sortedEntries(value).map(([key, item]) => [key, stableJson(item)]));
  }
  return value;
}

export function expandBundle(bundle) {
  const standalone = (schema) => {
    const target = schema.title === undefined ? undefined : `#/$defs/${schema.title}`;
    const reached = new Set();
    const visit = (value) => {
      if (Array.isArray(value)) return value.forEach(visit);
      if (value === null || typeof value !== "object") return;
      const name = typeof value.$ref === "string" && value.$ref !== target && value.$ref.startsWith("#/$defs/") ? value.$ref.slice(8) : undefined;
      if (name !== undefined && !reached.has(name)) {
        reached.add(name);
        visit(bundle.$defs[name]);
      }
      Object.values(value).forEach(visit);
    };
    visit(schema);
    const restore = (value) => {
      if (Array.isArray(value)) return value.map(restore);
      if (value === null || typeof value !== "object") return value;
      return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, key === "$ref" && item === target ? "#" : restore(item)]));
    };
    const defs = Object.fromEntries([...reached].sort().map((name) => [name, restore(bundle.$defs[name])]));
    return reached.size === 0 ? restore(schema) : { ...restore(schema), $defs: defs };
  };
  const { $defs: _, ...rest } = bundle;
  return {
    ...rest,
    methods: Object.fromEntries(Object.entries(bundle.methods).map(([method, { params, result }]) => [method, { params: standalone(params), result: standalone(result) }])),
    types: Object.fromEntries(Object.entries(bundle.types).map(([name, schema]) => [name, standalone(schema)])),
  };
}

function literal(value) {
  if (value === null || ["string", "boolean", "number"].includes(typeof value)) {
    return JSON.stringify(value);
  }
  if (Array.isArray(value)) return `[${value.map(literal).join(", ")}]`;
  if (typeof value === "object") {
    return `{ ${sortedEntries(value).map(([key, item]) => `${JSON.stringify(key)}: ${literal(item)};`).join(" ")} }`;
  }
  throw new Error("Unsupported JSON literal");
}

function union(parts) {
  return parts.length === 1 ? parts[0] : `(${parts.join(" | ")})`;
}

export function schemaDeclarations(root, name) {
  if (!identifier.test(name)) throw new Error(`Invalid declaration name: ${name}`);
  const declarations = [];
  const definitions = new Map();
  const symbols = new Set([name]);
  for (const [key, schema] of sortedEntries(root.$defs ?? {})) {
    const suffix = key.replace(/[^A-Za-z0-9_$]/g, (character) => `_u${character.codePointAt(0).toString(16)}_`);
    const symbol = `${name}__${suffix}`;
    if (symbols.has(symbol)) throw new Error(`${name}: definition name collision at ${key}`);
    symbols.add(symbol);
    definitions.set(`#/$defs/${key.replaceAll("~", "~0").replaceAll("/", "~1")}`, { symbol, schema });
  }

  function convert(schema, path) {
    if (schema === true) return "unknown";
    if (schema === false) return "never";
    for (const keyword of Object.keys(schema)) {
      if (!annotations.has(keyword) && !structural.has(keyword)) {
        throw new Error(`${path}: unsupported JSON Schema keyword ${keyword}`);
      }
    }
    if (path !== name && own(schema, "$defs")) {
      throw new Error(`${path}: nested schema definitions are unsupported`);
    }
    const parts = [];
    if (own(schema, "$ref")) {
      if (schema.$ref === "#") parts.push(name);
      else {
        const definition = definitions.get(schema.$ref);
        if (!definition) throw new Error(`${path}: unresolved or unsupported reference ${schema.$ref}`);
        parts.push(definition.symbol);
      }
    }
    if (own(schema, "const")) parts.push(literal(schema.const));
    if (own(schema, "enum")) parts.push(union(schema.enum.map(literal)));
    for (const key of ["anyOf", "oneOf", "allOf"]) {
      if (!own(schema, key)) continue;
      const values = schema[key].map((item, index) => convert(item, `${path}.${key}[${index}]`));
      const discriminated = Object.keys(schema[key][0]?.properties ?? {}).some((field) =>
        schema[key].every((item) => own(item?.properties?.[field] ?? {}, "const")));
      if (key !== "allOf" && !discriminated && schema[key].every((item) => item?.type === "object" && (item.additionalProperties ?? false) === false)) {
        const keys = [...new Set(schema[key].flatMap((item) => Object.keys(item.properties ?? {})))];
        for (let index = 0; index < values.length; index += 1) {
          const properties = schema[key][index].properties ?? {};
          const excluded = keys.filter((field) => !own(properties, field));
          if (excluded.length > 0) {
            values[index] = `(${values[index]} & { ${excluded.map((field) => `${JSON.stringify(field)}?: never;`).join(" ")} })`;
          }
        }
      }
      parts.push(key === "allOf" ? `(${values.join(" & ")})` : union(values));
    }
    const scalar = (type) => ["string", "number", "integer", "boolean", "null"].includes(type);
    const literalOnly = (own(schema, "const") || own(schema, "enum"))
      && (Array.isArray(schema.type) ? schema.type.every(scalar) : !own(schema, "type") || scalar(schema.type));
    if (!literalOnly && Array.isArray(schema.type)) {
      parts.push(union(schema.type.map((type) => primitive({ ...schema, type }, path))));
    } else if (!literalOnly && own(schema, "type")) {
      parts.push(primitive(schema, path));
    } else if (own(schema, "properties") || own(schema, "additionalProperties") || own(schema, "required")) {
      parts.push(object(schema, path));
    } else if (own(schema, "items")) {
      parts.push(array(schema, path));
    }
    return parts.length === 0 ? "unknown" : parts.length === 1 ? parts[0] : `(${parts.join(" & ")})`;
  }

  function primitive(schema, path) {
    switch (schema.type) {
      case "null": return "null";
      case "boolean": return "boolean";
      case "integer":
      case "number": return "number";
      case "string": return "string";
      case "object": return object(schema, path);
      case "array": return array(schema, path);
      default: throw new Error(`${path}: unsupported schema type ${JSON.stringify(schema.type)}`);
    }
  }

  function object(schema, path) {
    const properties = schema.properties ?? {};
    const requiredKeys = new Set(schema.required ?? []);
    const fields = new Map(Object.entries(properties));
    for (const key of requiredKeys) if (!fields.has(key)) fields.set(key, true);
    const additional = schema.additionalProperties ?? true;
    const extra = convert(additional, `${path}.additionalProperties`);
    if (fields.size > 0 && additional !== true && additional !== false) {
      throw new Error(`${path}: typed additionalProperties alongside named properties cannot be represented faithfully`);
    }
    if (fields.size === 0) return `Record<string, ${extra}>`;
    const rows = [...fields].sort(compareEntries).map(([key, value]) => {
      const optional = requiredKeys.has(key) ? "" : "?";
      return `${JSON.stringify(key)}${optional}: ${convert(value, `${path}.properties.${key}`)};`;
    });
    if (own(schema, "additionalProperties") && additional !== false) rows.push(`[key: string]: ${extra};`);
    return `{ ${rows.join(" ")} }`;
  }

  function array(schema, path) {
    return `Array<${convert(schema.items ?? true, `${path}.items`)}>`;
  }

  declarations.push(`export type ${name} = ${convert(root, name)};`);
  for (const { symbol, schema } of definitions.values()) {
    declarations.push(`export type ${symbol} = ${convert(schema, `${name}.${symbol}`)};`);
  }
  return declarations;
}

function methodName(method) {
  return method.split(/[^A-Za-z0-9]+/).map((part) => part.charAt(0).toUpperCase() + part.slice(1)).join("");
}

const typeDocs = {
  AgentMode: "How `agent.step` runs its action: `verify` (the default) needs proof that it worked, `explore` may end with `outcome_unknown`.",
  Artifact: "A file eoka-server wrote, such as a finished recording.",
  ArtifactContainer: "The container format of a recording artifact.",
  DetailCode: "Every precise snake_case error reason the server can report.",
  ErrorCode: "Every PascalCase error class the server can report.",
  OperationState: "Where an operation is in its life: running, finished, interrupted or expired.",
  PageBlocker: "What kept a page from answering: an open JavaScript dialog or a navigation that has not committed.",
  RecordingFailure: "Why a native recording failed, and at which stage.",
  RecordingFailureStage: "The stage at which a native recording failed.",
  RecordingRecord: "The state of a native recording, as the server reports it.",
  RecordingState: "Where a native recording is in its life.",
  ScreenshotClip: "A page region to capture, in CSS pixels.",
  ScreenshotFormat: "A screenshot image format.",
  ServerError: "An error exactly as eoka-server sends it.",
};

function typeDoc(name, schema) {
  const text = (typeof schema?.description === "string" && schema.description.trim()) || typeDocs[name] || `The protocol type ${name}, generated from the eoka-protocol schema.`;
  return `/** ${text.replace(/\*\//g, "*\\/").replace(/\s*\n\s*/g, " ")} */`;
}

export function generateProtocol(bundle) {
  const lines = [];
  const symbols = new Set(["MethodParams", "MethodResults", "MethodName", "ProtocolRequest", "ProtocolSuccessResponse", "ProtocolErrorResponse", "ProtocolResponse", "protocolVersion", "methodNames"]);
  function emit(schema, name) {
    if (symbols.has(name)) throw new Error(`Duplicate declaration name: ${name}`);
    for (const line of schemaDeclarations(schema, name)) {
      const symbol = line.match(/^export type ([A-Za-z0-9_$]+)/)[1];
      if (symbols.has(symbol)) throw new Error(`Duplicate declaration name: ${symbol}`);
      symbols.add(symbol);
      if (symbol === name) lines.push(typeDoc(name, schema));
      lines.push(line);
    }
    lines.push("");
  }
  for (const [name, schema] of sortedEntries(bundle.types)) emit(schema, name);
  const methods = sortedEntries(bundle.methods);
  const entries = methods.map(([method, schemas]) => {
    const name = methodName(method);
    const params = `Method${name}Params`;
    const result = `Method${name}Result`;
    emit(schemas.params, params);
    emit(schemas.result, result);
    return { method, params, result };
  });
  lines.push("/** The params of every protocol method, by method name. */", "export type MethodParams = {");
  for (const { method, params } of entries) lines.push(`  ${JSON.stringify(method)}: ${params};`);
  lines.push("};", "", "/** The result of every protocol method, by method name. */", "export type MethodResults = {");
  for (const { method, result } of entries) lines.push(`  ${JSON.stringify(method)}: ${result};`);
  lines.push("};", "", "/** A protocol method name. */", "export type MethodName = keyof MethodParams;", "");
  lines.push("export type ProtocolRequest<M extends MethodName = MethodName> = {", "  [K in M]: { id: number; method: K; params: MethodParams[K] };", "}[M];", "");
  lines.push("export type ProtocolSuccessResponse<M extends MethodName = MethodName> = {", "  [K in M]: { id: number; result: MethodResults[K]; error?: never };", "}[M];", "");
  lines.push("export type ProtocolErrorResponse = { id: number | null; error: ServerError; result?: never };", "", "export type ProtocolResponse<M extends MethodName = MethodName> = ProtocolSuccessResponse<M> | ProtocolErrorResponse;", "");
  lines.push("/** The sidecar protocol version this SDK speaks. */");
  lines.push(`export const protocolVersion = ${JSON.stringify(stableJson(bundle.protocolVersion))} as const;`);
  lines.push("/** Every protocol method name. */");
  lines.push(`export const methodNames = ${JSON.stringify(entries.map(({ method }) => method))} as const;`, "");
  return lines.join("\n");
}
