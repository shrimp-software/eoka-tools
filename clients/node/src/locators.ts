import type { Action as WireAction, AgentAction as WireAgentAction, Expectation as WireExpectation, LocatorQuery, LocatorSpec, MethodParams } from './generated/protocol.js';
import { ConfigurationError } from './errors.js';

/** A locator in its object form: a query plus an optional match index and frame. */
export interface LocatorObject {
  /** What to match. */
  readonly query: LocatorQuery;
  /** The match to use when several match, 0 first in document order. Set with `nth`. */
  readonly index?: number;
  /** The frame to search, as `page.frames()` reports it. Set with `inFrame`. */
  readonly frameId?: string;
}
/** A locator: a CSS selector string or a `LocatorObject` from `css`, `text`, `label`, `placeholder` or `role`. */
export type LocatorInput = string | LocatorObject;
/** `exact: true` matches the whole trimmed text instead of a case-insensitive substring. */
export interface ExactOptions {
  /** Match the whole trimmed text instead of a case-insensitive substring. */
  exact?: boolean;
}
/** The accessible name to match, and whether to match it exactly. */
export interface RoleOptions extends ExactOptions {
  /** The accessible name to match. */
  name?: string;
}

function query(spec: LocatorQuery): LocatorObject {
  return { query: spec };
}

function camelOnly(value: object, renamed: Record<string, string>, what: string): void {
  for (const key of Object.keys(value)) {
    const camel = renamed[key];
    if (camel !== undefined) throw new ConfigurationError(`${what} takes ${camel}, not ${key}`, { requestState: 'not_sent' });
  }
}

/** A locator for a CSS selector. */
export function css(selector: string): LocatorObject {
  return query({ kind: 'css', selector });
}

/** A locator for an element by its text, preferring buttons and links. */
export function text(value: string, options: ExactOptions = {}): LocatorObject {
  return query(options.exact === undefined ? { kind: 'text', text: value } : { kind: 'text', text: value, exact: options.exact });
}

/** A locator for a form control by its label text. */
export function label(value: string, options: ExactOptions = {}): LocatorObject {
  return query(options.exact === undefined ? { kind: 'label', text: value } : { kind: 'label', text: value, exact: options.exact });
}

/** A locator for an input by its placeholder. */
export function placeholder(value: string): LocatorObject {
  return query({ kind: 'placeholder', text: value });
}

/** A locator for an element by ARIA role and, optionally, accessible name. */
export function role(role: string, options: RoleOptions = {}): LocatorObject {
  const spec: LocatorQuery = { kind: 'role', role };
  if (options.name !== undefined) spec.name = options.name;
  if (options.exact !== undefined) spec.exact = options.exact;
  return query(spec);
}

/** The object form of a locator; a string becomes `css(string)`. */
export function locator(target: LocatorInput): LocatorObject {
  if (typeof target === 'string') return css(target);
  if (target === null || typeof target !== 'object' || target.query === null || typeof target.query !== 'object') {
    throw new ConfigurationError('A locator is a CSS selector string or an object from css, text, label, placeholder or role', { requestState: 'not_sent' });
  }
  camelOnly(target, { frame_id: 'frameId' }, 'A locator');
  return target;
}

export function wireLocator(target: LocatorInput): Exclude<LocatorSpec, string> {
  const object = locator(target);
  const wire: Exclude<LocatorSpec, string> = { query: object.query };
  if (object.index !== undefined) wire.index = object.index;
  if (object.frameId !== undefined) wire.frame_id = object.frameId;
  return wire;
}

/**
 * Reads the one-line locator form the CLI and Go SDK use: `css:#save`,
 * `text:Sign in`, `label:Email`, `placeholder:Search`, `role:button` or
 * `role:button:Save`, with `=` in place of the first `:` for an exact match
 * (`text=Sign in`). `id:name` becomes the CSS locator `[id="name"]`. A line
 * without a known prefix fails with a ConfigurationError. `formatLocator`
 * writes the form back.
 */
export function parseLocator(line: string): LocatorObject {
  if (typeof line !== 'string') throw new ConfigurationError('parseLocator needs a string', { requestState: 'not_sent' });
  for (const kind of ['text', 'label', 'role'] as const) {
    if (line.startsWith(`${kind}=`)) {
      const parsed = parseLocator(`${kind}:${line.slice(kind.length + 1)}`);
      return { ...parsed, query: { ...parsed.query, exact: true } as LocatorQuery };
    }
  }
  const colon = line.indexOf(':');
  const kind = colon < 0 ? '' : line.slice(0, colon);
  const value = line.slice(colon + 1);
  switch (kind) {
    case 'css': return css(value);
    case 'text': return text(value);
    case 'label': return label(value);
    case 'placeholder': return placeholder(value);
    case 'id': return css(`[id="${value.replace(/["\\]/g, '\\$&')}"]`);
    case 'role': {
      const separator = value.indexOf(':');
      return separator < 0 ? role(value) : role(value.slice(0, separator), { name: value.slice(separator + 1) });
    }
  }
  if (line.startsWith('@')) throw new ConfigurationError(`"${line}" is a control target from observe(); pass it to step(), or write a locator such as role:button:Save here`, { requestState: 'not_sent' });
  throw new ConfigurationError(`Locator "${line}" has no known prefix; write css:, text:, role:, label:, placeholder: or id: before the value`, { requestState: 'not_sent' });
}

/**
 * The one-line form of a locator, such as `css:#save`, `text=Sign in` or
 * `role:button:Save`, which `parseLocator` reads back. The line has no place
 * for `nth` or `inFrame`, so a locator with an index or frame fails with a
 * ConfigurationError rather than losing them.
 */
export function formatLocator(target: LocatorInput): string {
  const object = locator(target);
  if (object.index !== undefined || object.frameId !== undefined) {
    throw new ConfigurationError('The one-line locator form has no place for nth or inFrame', { requestState: 'not_sent' });
  }
  const query = object.query;
  let line: string;
  switch (query.kind) {
    case 'css': {
      const id = /^\[id="((?:[^"\\]|\\.)*)"\]$/.exec(query.selector)?.[1];
      line = id === undefined ? `css:${query.selector}` : `id:${id.replace(/\\(.)/g, '$1')}`;
      break;
    }
    case 'text':
    case 'label':
    case 'placeholder': line = `${query.kind}:${query.text}`; break;
    case 'role': line = query.name == null ? `role:${query.role}` : `role:${query.role}:${query.name}`; break;
    default: throw new ConfigurationError(`A ${query.kind} locator has no one-line form`, { requestState: 'not_sent' });
  }
  return 'exact' in query && query.exact === true ? line.replace(':', '=') : line;
}

/** The locator narrowed to its match at `index` (0 is the first, in document order). */
export function nth(target: LocatorInput, index: number): LocatorObject {
  if (!Number.isInteger(index) || index < 0) throw new ConfigurationError('nth needs a non-negative integer index', { requestState: 'not_sent' });
  return { ...locator(target), index };
}

/** The locator searched only in the frame with this ID, as `page.frames()` reports it. */
export function inFrame(target: LocatorInput, frameId: string): LocatorObject {
  return { ...locator(target), frameId };
}

/** A condition that proves an action worked. Build one with `expectText`, `expectURL` and the other `expect*` helpers. */
export type Expectation = NonNullable<NonNullable<MethodParams['actions.perform']['options']>['expect']> extends infer E ? E extends { kind: 'all' } ? { kind: 'all'; conditions: Expectation[] } : E extends { target: unknown } ? { [K in keyof E]: K extends 'target' ? LocatorInput : E[K] } : E : never;

/** An action for `page.do` and `page.perform`, such as `{ kind: "fill", target: label("Email"), value }`. */
export type Action = MethodParams['actions.perform']['action'] extends infer A ? A extends unknown ? { [K in keyof A as K extends 'input_mode' ? 'inputMode' : K]: K extends 'target' ? LocatorInput : A[K] } : never : never;

/** An action for `page.step`, with the target an ID from `page.observe()`. */
export type AgentAction = MethodParams['agent.step']['action'] extends infer A ? A extends unknown ? { [K in keyof A as K extends 'input_mode' ? 'inputMode' : K]: A[K] } : never : never;

/** An expectation with every string target turned into a CSS locator. */
export function expectation(condition: Expectation): Expectation {
  if (condition == null || typeof condition !== 'object') throw new ConfigurationError('An expectation is an object from expectText, expectURL or another expect* helper', { requestState: 'not_sent' });
  if (condition.kind === 'all') return { kind: 'all', conditions: condition.conditions.map(expectation) };
  if ('target' in condition) return { ...condition, target: locator(condition.target) } as Expectation;
  return condition;
}

export function wireExpectation(condition: Expectation): WireExpectation {
  const normal = expectation(condition);
  if (normal.kind === 'all') return { kind: 'all', conditions: normal.conditions.map(wireExpectation) };
  if ('target' in normal) return { ...normal, target: wireLocator(normal.target) } as WireExpectation;
  return normal as WireExpectation;
}

function renameInputMode(action: object, what: string): Record<string, unknown> {
  camelOnly(action, { input_mode: 'inputMode' }, what);
  const { inputMode, ...rest } = action as Record<string, unknown>;
  return inputMode === undefined ? rest : { ...rest, input_mode: inputMode };
}

export function wireAction(action: Action): WireAction {
  if (action == null || typeof action !== 'object') throw new ConfigurationError('An action is an object with a kind, such as { kind: "fill", target, value }', { requestState: 'not_sent' });
  const wire = renameInputMode(action, 'An action');
  if (wire.target !== undefined) wire.target = wireLocator(wire.target as LocatorInput);
  return wire as WireAction;
}

export function wireAgentAction(action: AgentAction): WireAgentAction {
  if (action == null || typeof action !== 'object') throw new ConfigurationError('An agent action is an object with a kind, such as { kind: "click", target }', { requestState: 'not_sent' });
  return renameInputMode(action, 'An agent action') as WireAgentAction;
}
