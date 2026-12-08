import type { Expectation, LocatorQuery, LocatorSpec } from './generated/protocol.js';
import { ConfigurationError } from './errors.js';

/** A locator in its object form: a query plus optional frame and index. */
export type LocatorObject = Exclude<LocatorSpec, string>;
/** A locator: a CSS selector string or a `LocatorObject` from `css`, `text`, `label`, `placeholder` or `role`. */
export type LocatorInput = string | LocatorObject;
/** `exact: true` matches the whole trimmed text instead of a case-insensitive substring. */
export interface ExactOptions { exact?: boolean }
/** The accessible name to match, and whether to match it exactly. */
export interface RoleOptions extends ExactOptions { name?: string }

function query(spec: LocatorQuery): LocatorObject {
  return { query: spec };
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
  return typeof target === 'string' ? css(target) : target;
}

/** The locator narrowed to its match at `index` (0 is the first, in document order). */
export function nth(target: LocatorInput, index: number): LocatorObject {
  if (!Number.isInteger(index) || index < 0) throw new ConfigurationError('nth needs a non-negative integer index', { requestState: 'not_sent' });
  return { ...locator(target), index };
}

/** The locator searched only in the frame with this ID, as `page.frames()` reports it. */
export function inFrame(target: LocatorInput, frameId: string): LocatorObject {
  return { ...locator(target), frame_id: frameId };
}

/** An expectation with every string target turned into a CSS locator. */
export function expectation(condition: Expectation): Expectation {
  if (condition.kind === 'all') return { kind: 'all', conditions: condition.conditions.map(expectation) };
  if ('target' in condition && typeof condition.target === 'string') return { ...condition, target: css(condition.target) };
  return condition;
}
