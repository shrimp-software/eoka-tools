export function nullable(schema) {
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

export function declareType(types, name, fallbackPrefix, render) {
  const body = render(name);
  const existing = types.get(name);
  if (existing === undefined) {
    types.set(name, body);
    return name;
  }
  if (existing === body) return name;
  const alternative = `${fallbackPrefix}${name}`;
  if (!types.has(alternative)) types.set(alternative, render(alternative));
  return alternative;
}
