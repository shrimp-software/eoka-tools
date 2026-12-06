export type Fields = Record<string, unknown>;

export function object(value: unknown): value is Fields {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

export function fields(value: unknown): Fields | undefined {
  return object(value) ? value : undefined;
}
