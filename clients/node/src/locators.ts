import type { Expectation, LocatorQuery, LocatorSpec } from './generated/protocol.js';

export type LocatorObject = Exclude<LocatorSpec, string>;
export type LocatorInput = string | LocatorObject;
export interface ExactOptions { exact?: boolean }
export interface RoleOptions extends ExactOptions { name?: string }

function query(spec: LocatorQuery): LocatorObject {
  return { query: spec };
}

export function css(selector: string): LocatorObject {
  return query({ kind: 'css', selector });
}

export function text(value: string, options: ExactOptions = {}): LocatorObject {
  return query(options.exact === undefined ? { kind: 'text', text: value } : { kind: 'text', text: value, exact: options.exact });
}

export function label(value: string, options: ExactOptions = {}): LocatorObject {
  return query(options.exact === undefined ? { kind: 'label', text: value } : { kind: 'label', text: value, exact: options.exact });
}

export function placeholder(value: string): LocatorObject {
  return query({ kind: 'placeholder', text: value });
}

export function role(name: string, options: RoleOptions = {}): LocatorObject {
  const spec: LocatorQuery = { kind: 'role', role: name };
  if (options.name !== undefined) spec.name = options.name;
  if (options.exact !== undefined) spec.exact = options.exact;
  return query(spec);
}

export function locator(target: LocatorInput): LocatorObject {
  return typeof target === 'string' ? css(target) : target;
}

export function expectation(condition: Expectation): Expectation {
  if (condition.kind === 'all') return { kind: 'all', conditions: condition.conditions.map(expectation) };
  if ('target' in condition && typeof condition.target === 'string') return { ...condition, target: css(condition.target) };
  return condition;
}
