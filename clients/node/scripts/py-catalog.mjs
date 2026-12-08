const pyKeywords = new Set(["False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield"]);
const reservedArguments = new Set(["self", "call_timeout"]);

const snake = raw => raw.replace(/([a-z0-9])([A-Z])/g, "$1_$2").replace(/[^A-Za-z0-9]+/g, "_").toLowerCase();
const upper = raw => snake(raw).toUpperCase();
const pascal = raw => snake(raw).split("_").filter(Boolean).map(word => word[0].toUpperCase() + word.slice(1)).join("");

const docLine = text => text.replace(/\s+/g, " ").trim().replace(/"""/g, "'''").replace(/\\/g, "\\\\");
const wrap = (text, indent, width = 88) => {
  const words = docLine(text).split(" ");
  const lines = [];
  let line = "";
  for (const word of words) {
    if (line !== "" && indent.length + line.length + word.length + 1 > width) {
      lines.push(line);
      line = word;
    } else line = line === "" ? word : `${line} ${word}`;
  }
  if (line !== "") lines.push(line);
  return lines;
};
const docstring = (text, indent) => {
  const lines = wrap(text, indent, 84);
  if (lines.length === 1) return `${indent}"""${lines[0]}"""`;
  return [`${indent}"""${lines[0]}`, ...lines.slice(1).map(line => `${indent}${line}`), `${indent}"""`].join("\n");
};
const sentence = text => {
  const trimmed = docLine(text);
  if (trimmed === "") return "";
  return /[.!?]$/.test(trimmed) ? trimmed : `${trimmed}.`;
};
const identifier = name => /^[A-Za-z_][A-Za-z0-9_]*$/.test(name) && !pyKeywords.has(name);

const sdkClasses = [
  ["CapabilityUnavailable", "The server does not offer a capability the call needs."],
  ["Evaluation", "A page script's result could not be decoded."],
  ["Protocol", "eoka-server's reply broke the protocol."],
  ["Transport", "The connection to eoka-server failed or the session ended."],
  ["DeadlineExceeded", "A timeout or the SDK's default deadline ended the call."],
];
const sdkCodes = [
  ["operation_running", "Operation", "An action was still running when its deadline ended; recover it with Browser.wait_operation."],
  ["session_closed", "Transport", "The session ended: after close, or because eoka-server exited or broke the connection. Start a new Browser."],
  ["deadline_exceeded", "DeadlineExceeded", "A timeout or the SDK's default deadline ended the call. For an action, check OperationError.uncertain before retrying."],
  ["capability_unavailable", "CapabilityUnavailable", "The server does not offer a capability the call needs; use a newer eoka-server."],
  ["script_step_failed", "Operation", "A script step did not verify; ScriptRunError.result names the failed step and the steps left."],
];

export function generatePythonCodes({ bundle, header }) {
  const wire = bundle.types.ErrorCode.enum;
  const classes = [...wire.map(code => [code, `The protocol error class ${JSON.stringify(code)}.`]), ...sdkClasses.filter(([code]) => !wire.includes(code))];
  const info = new Map(bundle.detailCodes.map(entry => [entry.code, entry]));
  const detail = bundle.types.DetailCode.enum.map(code => [code, info.get(code).class, info.get(code).hint, info.get(code).retryable]);
  const codes = [...detail, ...sdkCodes.filter(([code]) => !info.has(code)).map(([code, cls, hint]) => [code, cls, hint, null])];
  const pyBool = value => value === true ? "True" : value === false ? "False" : "None";
  return `${header}
from __future__ import annotations

from enum import StrEnum


class ErrorClass(StrEnum):
    """The protocol's coarse error class, such as \`ErrorClass.DIALOG_OPEN\`.

    \`EokaError.error_class\` holds one. Match the precise \`Code\` when you can.
    """

${classes.map(([code, doc]) => `    ${upper(code)} = ${JSON.stringify(code)}\n${docstring(doc, "    ")}`).join("\n")}


class Code(StrEnum):
    """The precise reason for a failure, such as \`Code.DIALOG_OPEN\` (\`"dialog_open"\`).

    \`EokaError.code\` holds one; \`Code.hint\` gives the protocol's recovery advice and
    \`Code.error_class\` the class the server reports it in.
    """

${codes.map(([code, cls, hint]) => `    ${upper(code)} = ${JSON.stringify(code)}\n${docstring(`Reported in class ${cls}. ${sentence(hint)}`, "    ")}`).join("\n")}

    @property
    def hint(self) -> str:
        """The protocol's recovery advice for this code."""
        return _HINTS[self]

    @property
    def error_class(self) -> ErrorClass:
        """The error class the server reports this code in."""
        return _CLASSES[self]

    @property
    def retryable(self) -> bool | None:
        """Whether repeating the call can succeed, when the protocol says."""
        return _RETRYABLE[self]


_HINTS: dict[Code, str] = {
${codes.map(([code, , hint]) => `    Code.${upper(code)}: ${JSON.stringify(docLine(hint))},`).join("\n")}
}

_CLASSES: dict[Code, ErrorClass] = {
${codes.map(([code, cls]) => `    Code.${upper(code)}: ErrorClass.${upper(cls)},`).join("\n")}
}

_RETRYABLE: dict[Code, bool | None] = {
${codes.map(([code, , , retryable]) => `    Code.${upper(code)}: ${pyBool(retryable)},`).join("\n")}
}
`;
}

export function generatePythonWaits({ serverWaits, header }) {
  return `${header}
from __future__ import annotations

SERVER_WAITS: dict[str, dict[str, int]] = {
${Object.entries(serverWaits).map(([method, fields]) => `    ${JSON.stringify(method)}: {${Object.entries(fields).map(([path, fallback]) => `${JSON.stringify(path)}: ${fallback}`).join(", ")}},`).join("\n")}
}
`;
}

export function generatePythonOperations({ bundle, catalog, header }) {
  const types = new Map();
  const order = [];

  function nullable(schema) {
    if (Array.isArray(schema.type) && schema.type.includes("null")) {
      const rest = schema.type.filter(type => type !== "null");
      return { ...schema, type: rest.length === 1 ? rest[0] : rest };
    }
    const variants = schema.anyOf ?? schema.oneOf;
    if (variants?.length === 2 && variants.some(variant => variant.type === "null")) {
      return variants.find(variant => variant.type !== "null");
    }
    return undefined;
  }

  function declare(preferred, fallbackPrefix, render) {
    let name = pascal(preferred);
    if (name === "" || /^[0-9]/.test(name)) name = `${fallbackPrefix}Value`;
    const body = render(name);
    const existing = types.get(name);
    if (existing === undefined) {
      types.set(name, body);
      order.push(name);
      return name;
    }
    if (existing === body) return name;
    const alternative = `${fallbackPrefix}${name}`;
    if (!types.has(alternative)) {
      types.set(alternative, render(alternative));
      order.push(alternative);
    }
    return alternative;
  }

  function literal(values) {
    return `Literal[${values.map(value => JSON.stringify(value)).join(", ")}]`;
  }

  function pyType(schema, root, context) {
    if (schema === true || schema === undefined || schema === null) return "Any";
    const inner = nullable(schema);
    if (inner !== undefined) {
      const type = pyType(inner, root, context);
      return type === "Any" ? type : `${type} | None`;
    }
    if (schema.$ref !== undefined) {
      const name = schema.$ref.replace("#/$defs/", "");
      if (name === "Expectation") return "Expectation";
      if (name === "LocatorSpec") return "Locator | str";
      return pyType({ ...root.$defs[name], title: name }, root, { ...context, title: name });
    }
    if (schema.const !== undefined) return literal([schema.const]);
    if (schema.enum !== undefined) return schema.enum.every(value => typeof value === "string") ? literal(schema.enum) : "Any";
    const variants = schema.oneOf ?? schema.anyOf;
    if (variants !== undefined) {
      if (variants.every(variant => variant.const !== undefined)) return literal(variants.map(variant => variant.const));
      const resolved = variants.map((variant, index) => pyType(variant, root, { ...context, title: variant.title ?? `${context.title ?? "Value"}Variant${index + 1}` }));
      return resolved.includes("Any") ? "Any" : [...new Set(resolved)].join(" | ");
    }
    if (schema.allOf !== undefined) return "Any";
    switch (schema.type) {
      case "string": return "str";
      case "boolean": return "bool";
      case "integer": return "int";
      case "number": return "float";
      case "array": return `list[${pyType(schema.items, root, { ...context, title: `${context.title ?? "Item"}Item` })}]`;
      case "object": {
        const properties = Object.entries(schema.properties ?? {});
        if (properties.length === 0) {
          if (schema.additionalProperties && typeof schema.additionalProperties === "object") return `dict[str, ${pyType(schema.additionalProperties, root, context)}]`;
          return "dict[str, Any]";
        }
        return typedDict(schema.title ?? context.title, schema, root, context);
      }
      default: return "Any";
    }
  }

  function typedDict(title, schema, root, context) {
    const required = new Set(schema.required ?? []);
    const fields = Object.entries(schema.properties ?? {})
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([name, property]) => {
        const type = pyType(property, root, { ...context, title: `${title}_${name}` });
        const description = property.description ?? (property.$ref ? root.$defs?.[property.$ref.replace("#/$defs/", "")]?.description : undefined);
        const fallback = `The ${JSON.stringify(name)} field${context.input ? (required.has(name) ? "; required" : "; leave it out for the server default") : (required.has(name) ? "" : "; absent when the server omits it")}`;
        return { name, type: required.has(name) ? type : `NotRequired[${type}]`, description: description ?? fallback };
      });
    return declare(title, context.prefix, name => {
      const summary = schema.description ? sentence(schema.description) : context.input ? `Part of the ${context.method} operation's input.` : "Part of a catalog operation's result.";
      if (!fields.every(field => identifier(field.name))) {
        return `${name} = TypedDict(${JSON.stringify(name)}, {${fields.map(field => `${JSON.stringify(field.name)}: ${field.type}`).join(", ")}})\n${docstring(summary, "")}`;
      }
      const lines = [`class ${name}(TypedDict):`, docstring(summary, "    "), ""];
      for (const field of fields) {
        lines.push(`    ${field.name}: ${field.type}`);
        if (field.description) lines.push(docstring(sentence(field.description), "    "));
      }
      return lines.join("\n");
    });
  }

  const methods = catalog.map(method => {
    const { params, result } = bundle.methods[method];
    const name = snake(method.replace(/\./g, "_"));
    const required = new Set(params.required ?? []);
    const args = Object.entries(params.properties ?? {})
      .filter(([key]) => key !== "pageId")
      .sort(([a], [b]) => Number(!required.has(a)) - Number(!required.has(b)) || a.localeCompare(b))
      .map(([key, property]) => {
        let python = identifier(key) ? key : `${snake(key)}_`;
        if (reservedArguments.has(python) || pyKeywords.has(python)) python = `${python}_`;
        const type = pyType(property, params, { method, input: true, prefix: pascal(method), title: `${pascal(method)}_${key}` });
        const description = property.description ?? (property.$ref ? params.$defs?.[property.$ref.replace("#/$defs/", "")]?.description : undefined);
        const fallback = required.has(key) ? `The ${JSON.stringify(key)} parameter` : `The ${JSON.stringify(key)} parameter; None leaves it to the server default`;
        return { wire: key, python, type, required: required.has(key), description: description ?? fallback };
      });
    const resultTitle = result.title && !result.title.startsWith("Array_of_") && !["string", "boolean", "integer", "number", "null", "Empty"].includes(result.title) ? result.title : `${pascal(method)}Result`;
    let output = pyType(result, result, { method, prefix: pascal(method), title: resultTitle });
    if (result.title === "Empty" || (result.type === "object" && Object.keys(result.properties ?? {}).length === 0 && !result.additionalProperties)) output = "None";
    return { method, name, args, output, description: bundle.methods[method].description };
  });

  const signature = args => {
    if (args.length === 0) return "self, *, call_timeout: float | None = None";
    const parts = args.map(arg => arg.required ? `${arg.python}: ${arg.type}` : `${arg.python}: ${arg.type.endsWith("| None") || arg.type === "Any" ? arg.type : `${arg.type} | None`} = None`);
    return `self, *, ${parts.join(", ")}, call_timeout: float | None = None`;
  };
  const argDocs = args => args.filter(arg => arg.description).map(arg => `            ${arg.python}: ${wrap(sentence(arg.description), "                ", 88).join("\n                ")}`);
  const methodDoc = (entry, sync) => {
    const lines = [`        """Calls the catalog operation ${JSON.stringify(entry.method)} on the page${sync ? "" : ""}.`, ""];
    const documented = argDocs(entry.args);
    if (documented.length) lines.push("        Args:", ...documented, `            call_timeout: Seconds to wait for the reply (default 120, extended by any wait`, `                the operation requests).`);
    else lines.push("        Args:", `            call_timeout: Seconds to wait for the reply (default 120, extended by any wait`, `                the operation requests).`);
    lines.push(`        """`);
    return lines.join("\n");
  };
  const body = (entry, sync) => {
    const params = entry.args.map(arg => `${JSON.stringify(arg.wire)}: ${arg.python}`).join(", ");
    const call = `self._page.invoke(${JSON.stringify(entry.method)}, _params({${params}}), timeout=call_timeout)`;
    if (entry.output === "None") return `        ${sync ? "" : "await "}${call}`;
    return `        return cast(${JSON.stringify(entry.output)}, ${sync ? "" : "await "}${call})`;
  };
  const classBlock = sync => methods.map(entry => `    ${sync ? "def" : "async def"} ${entry.name}(${signature(entry.args)}) -> ${entry.output}:\n${methodDoc(entry, sync)}\n${body(entry, sync)}`).join("\n\n");

  const typeBlock = order.map(name => types.get(name)).join("\n\n\n");
  const asyncBlock = classBlock(false);
  const syncBlock = classBlock(true);
  const everything = typeBlock + asyncBlock;
  const typeImports = [
    /\bExpectation\b/.test(everything) ? "    from ._expectations import Expectation" : undefined,
    /\bLocator\b/.test(everything) ? "    from ._locators import Locator" : undefined,
  ].filter(Boolean);
  const checking = typeImports.length ? `\nif TYPE_CHECKING:\n${typeImports.join("\n")}\n` : "";
  return `${header}
"""Every eoka catalog operation (the operations of the eoka CLI) as a typed method on one page.

Get one from \`page.ops\`. Inputs are keyword arguments and results are the wire-shaped
\`TypedDict\` types below. Prefer the verified \`Page\` methods where one exists: catalog
actions return their operation record without verifying the outcome.
"""

from __future__ import annotations

from typing import ${typeImports.length ? "TYPE_CHECKING, " : ""}Any, Literal, NotRequired, Protocol, TypedDict, cast
${checking}
__all__ = [
    "METHODS",
    "Operations",
    "SyncOperations",
${order.map(name => `    ${JSON.stringify(name)},`).join("\n")}
]

METHODS: tuple[str, ...] = (
${methods.map(({ method }) => `    ${JSON.stringify(method)},`).join("\n")}
)
"""Every catalog method this module was generated against, for \`Page.invoke\`."""


class _AsyncPage(Protocol):
    async def invoke(self, method: str, params: dict[str, Any] | None = None, *, timeout: float | None = None) -> Any: ...


class _SyncPage(Protocol):
    def invoke(self, method: str, params: dict[str, Any] | None = None, *, timeout: float | None = None) -> Any: ...


def _params(fields: dict[str, Any]) -> dict[str, Any]:
    return {key: value for key, value in fields.items() if value is not None}


${typeBlock}


class Operations:
    """Every catalog operation, bound to one async \`Page\`. Get it from \`page.ops\`."""

    def __init__(self, page: _AsyncPage) -> None:
        """Binds the operations to a page; use \`page.ops\` instead."""
        self._page = page

${asyncBlock}


class SyncOperations:
    """Every catalog operation, bound to one \`eoka.sync.Page\`. Get it from \`page.ops\`."""

    def __init__(self, page: _SyncPage) -> None:
        """Binds the operations to a page; use \`page.ops\` instead."""
        self._page = page

${syncBlock}
`;
}
