import { declareType, nullable } from "./catalog-types.mjs";

const initialisms = new Map(["url", "id", "cdp", "js", "ip", "http", "json", "dom", "html", "api", "uuid", "csp", "spa", "ms"].map(word => [word, word.toUpperCase()]));

export function goName(raw) {
  const words = raw.replace(/([a-z0-9])([A-Z])/g, "$1_$2").split(/[^A-Za-z0-9]+/).filter(Boolean);
  return words.map(word => initialisms.get(word.toLowerCase()) ?? word[0].toUpperCase() + word.slice(1)).join("");
}

const comment = (text, indent = "") => {
  const words = text.replace(/\s+/g, " ").trim().split(" ");
  const lines = [];
  let line = "";
  for (const word of words) {
    if (line.length + word.length + 1 > 76 && line !== "") {
      lines.push(line);
      line = word;
    } else line = line === "" ? word : `${line} ${word}`;
  }
  if (line !== "") lines.push(line);
  return lines.map(part => `${indent}// ${part}`).join("\n");
};

const sentence = text => {
  const trimmed = text.replace(/\s+/g, " ").trim().replace(/\.$/, "");
  return trimmed === "" ? "" : trimmed[0].toLowerCase() + trimmed.slice(1);
};

const handWritten = Object.fromEntries([["ActionResult", "OperationRecord"], ["ActionReceipt", "Receipt"], ...["ErrorDetail", "AgentObservation", "AgentControl", "ScreenshotClip", "ScriptFailedStep", "ScriptRunResult", "ScriptSaveResult", "ScriptStepSummary", "ScriptTrace"].map(name => [name, name])].map(([schema, go]) => [schema, `eoka.${go}`]));

export function generateGoOperations({ bundle, catalog, reserved, header }) {
  const types = new Map();

  function goType(schema, root, context) {
    if (schema === true || schema === undefined || schema === null) return "json.RawMessage";
    const inner = nullable(schema);
    if (inner !== undefined) {
      const type = goType(inner, root, context);
      return type.startsWith("[]") || type.startsWith("map[") || type === "json.RawMessage" || type === "any" ? type : `*${type}`;
    }
    if (schema.$ref !== undefined) {
      const name = schema.$ref.replace("#/$defs/", "");
      return goType({ ...root.$defs[name], title: name }, root, { ...context, title: name });
    }
    if (schema.oneOf !== undefined || schema.anyOf !== undefined || schema.allOf !== undefined) return "json.RawMessage";
    if (schema.enum !== undefined || schema.const !== undefined) return "string";
    switch (schema.type) {
      case "string": return "string";
      case "boolean": return "bool";
      case "integer": return schema.minimum !== undefined && schema.minimum >= 0 ? "uint64" : "int64";
      case "number": return "float64";
      case "array": return `[]${goType(schema.items, root, { ...context, title: `${context.title ?? "Item"}Item` })}`;
      case "object": {
        const properties = Object.entries(schema.properties ?? {});
        if (properties.length === 0) {
          if (schema.additionalProperties && typeof schema.additionalProperties === "object") return `map[string]${goType(schema.additionalProperties, root, context)}`;
          return "json.RawMessage";
        }
        return struct(schema.title ?? context.title, schema, root, context);
      }
      default: return "json.RawMessage";
    }
  }

  function struct(title, schema, root, context) {
    if (Object.hasOwn(handWritten, title)) return handWritten[title];
    const required = new Set(schema.required ?? []);
    const fields = Object.entries(schema.properties ?? {})
      .filter(([name]) => !(context.input && name === "pageId"))
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([name, property]) => {
        let type = name === "expect" ? "*eoka.Expectation" : goType(property, root, { ...context, title: `${title}_${name}` });
        const optional = !required.has(name);
        if (context.input && optional && !type.startsWith("*") && !type.startsWith("[]") && !type.startsWith("map[") && type !== "json.RawMessage" && type !== "string") type = `*${type}`;
        const tag = `\`json:"${name}${optional ? ",omitempty" : ""}"\``;
        const description = property.description ?? (property.$ref ? root.$defs?.[property.$ref.replace("#/$defs/", "")]?.description : undefined);
        const fallback = `the ${JSON.stringify(name)} field${context.input ? (optional ? "; leave it unset for the server default" : "; required") : (optional ? "; absent when the server omits it" : "")}`;
        return { field: goName(name), type, tag, description: description ?? fallback };
      });
    const declared = goName(title);
    return declareType(types, reserved.has(declared) ? `Op${declared}` : declared, context.prefix, name => {
      const lines = [`// ${name} is ${schema.description ? sentence(schema.description) : `part of ${context.input ? "the " + context.method + " operation's input" : "an operation's result"}`}.`, `type ${name} struct {`];
      for (const field of fields) lines.push(comment(`${field.field} is ${sentence(field.description)}.`, "\t"), `\t${field.field} ${field.type} ${field.tag}`);
      lines.push("}");
      return lines.join("\n");
    });
  }

  const methods = catalog.map(method => {
    const name = goName(method);
    const { params, result } = bundle.methods[method];
    const hasInput = Object.keys(params.properties ?? {}).some(key => key !== "pageId");
    const input = hasInput ? struct(`${name}Input`, { ...params, description: undefined }, params, { method, input: true, prefix: name }) : undefined;
    let output = goType(result, result, { method, input: false, prefix: name, title: result.title && !result.title.startsWith("Array_of_") ? result.title : `${name}Result` });
    if (output.startsWith("*")) output = output.slice(1);
    return { method, name, input, output };
  });

  const typeBlock = [...types.values()].join("\n\n");
  const methodBlock = methods.map(({ method, name, input, output }) => {
    const signature = input === undefined ? "ctx context.Context" : `ctx context.Context, input ${input}`;
    const params = input === undefined ? "nil" : "params";
    const encode = input === undefined ? "" : `\tparams, err := encode(input)\n\tif err != nil {\n\t\treturn result, err\n\t}\n`;
    return `// ${name} calls the catalog operation ${JSON.stringify(method)} on the page.
func (c Client) ${name}(${signature}) (${output}, error) {
\tvar result ${output}
${encode}\terr${input === undefined ? " :" : " "}= c.page.Invoke(ctx, Method${name}, ${params}, &result)
\treturn result, err
}`;
  }).join("\n\n");

  return `${header}

// Package ops exposes every eoka catalog operation (the operations of the eoka
// CLI) as a typed method on one page. Prefer eoka.Page's own verified methods
// where one exists: catalog actions return their record without verifying the
// outcome.
package ops

import (
\t"context"
\t"encoding/json"

\teoka "github.com/shrimp-software/eoka-tools/clients/go"
)

// Client calls catalog operations on one page.
type Client struct {
\tpage *eoka.Page
}

// New returns a Client for page.
func New(page *eoka.Page) Client { return Client{page: page} }

const (
${methods.map(({ method, name }) => `\t// Method${name} is the catalog method ${JSON.stringify(method)}, for eoka.Page.Invoke.\n\tMethod${name} = ${JSON.stringify(method)}`).join("\n\n")}
)

// Methods lists every catalog method this package was generated against.
func Methods() []string {
\treturn []string{
${methods.map(({ name }) => `\t\tMethod${name},`).join("\n")}
\t}
}

func encode(input any) (map[string]any, error) {
\tdata, err := json.Marshal(input)
\tif err != nil {
\t\treturn nil, err
\t}
\tvar params map[string]any
\terr = json.Unmarshal(data, &params)
\treturn params, err
}

${methodBlock}

${typeBlock}
`;
}
