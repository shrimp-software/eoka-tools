import type { Expectation } from './generated/protocol.js';
import { locator, type LocatorInput } from './locators.js';

export function expectText(target: LocatorInput, value: string): Expectation {
  return { kind: 'text', target: locator(target), value };
}

export function expectTextContains(target: LocatorInput, value: string): Expectation {
  return { kind: 'text', target: locator(target), value, contains: true };
}

export function expectURL(value: string): Expectation {
  return { kind: 'url', value };
}

export function expectURLContains(value: string): Expectation {
  return { kind: 'url', value, contains: true };
}

export function expectValue(target: LocatorInput, value: string): Expectation {
  return { kind: 'value', target: locator(target), value };
}

export function expectVisible(target: LocatorInput): Expectation {
  return { kind: 'visible', target: locator(target) };
}

export function expectHidden(target: LocatorInput): Expectation {
  return { kind: 'hidden', target: locator(target) };
}

export function expectFocused(target: LocatorInput): Expectation {
  return { kind: 'focused', target: locator(target) };
}

export function expectEnabled(target: LocatorInput, enabled = true): Expectation {
  return { kind: 'enabled', target: locator(target), enabled };
}

export function expectChecked(target: LocatorInput, checked = true): Expectation {
  return { kind: 'checked', target: locator(target), checked };
}

export function expectSelected(target: LocatorInput, ...values: string[]): Expectation {
  return { kind: 'selected', target: locator(target), values };
}

export function expectDocumentReady(): Expectation {
  return { kind: 'document_ready' };
}

export function expectDownloadStarted(): Expectation {
  return { kind: 'download_started' };
}

export function expectAll(...conditions: Expectation[]): Expectation {
  return { kind: 'all', conditions };
}
