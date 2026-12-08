import type { Expectation } from './generated/protocol.js';
import { locator, type LocatorInput } from './locators.js';

/** Expects the target's text to equal `value`. */
export function expectText(target: LocatorInput, value: string): Expectation {
  return { kind: 'text', target: locator(target), value };
}

/** Expects the target's text to contain `value`. */
export function expectTextContains(target: LocatorInput, value: string): Expectation {
  return { kind: 'text', target: locator(target), value, contains: true };
}

/** Expects the URL to equal `value`. */
export function expectURL(value: string): Expectation {
  return { kind: 'url', value };
}

/** Expects the URL to contain `value`. */
export function expectURLContains(value: string): Expectation {
  return { kind: 'url', value, contains: true };
}

/** Expects the target's value to equal `value`. The value is never logged. */
export function expectValue(target: LocatorInput, value: string): Expectation {
  return { kind: 'value', target: locator(target), value };
}

/** Expects the target to be visible. */
export function expectVisible(target: LocatorInput): Expectation {
  return { kind: 'visible', target: locator(target) };
}

/** Expects the target to be hidden or gone. */
export function expectHidden(target: LocatorInput): Expectation {
  return { kind: 'hidden', target: locator(target) };
}

/** Expects the target to have focus. */
export function expectFocused(target: LocatorInput): Expectation {
  return { kind: 'focused', target: locator(target) };
}

/** Expects the target to be enabled (or disabled with `false`). */
export function expectEnabled(target: LocatorInput, enabled = true): Expectation {
  return { kind: 'enabled', target: locator(target), enabled };
}

/** Expects the target to be checked (or unchecked with `false`). */
export function expectChecked(target: LocatorInput, checked = true): Expectation {
  return { kind: 'checked', target: locator(target), checked };
}

/** Expects a select to have exactly these values selected. */
export function expectSelected(target: LocatorInput, ...values: string[]): Expectation {
  return { kind: 'selected', target: locator(target), values };
}

/** Expects the document to finish loading. */
export function expectDocumentReady(): Expectation {
  return { kind: 'document_ready' };
}

/** Expects a download to start. */
export function expectDownloadStarted(): Expectation {
  return { kind: 'download_started' };
}

/** Expects every condition to hold at once. */
export function expectAll(...conditions: Expectation[]): Expectation {
  return { kind: 'all', conditions };
}
