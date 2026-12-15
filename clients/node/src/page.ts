import { catalogOperations, type CatalogOperations } from './generated/catalog.js';
import bundle from './generated/schema-bundle.json' with { type: 'json' };
import { Buffer } from 'node:buffer';
import { randomUUID } from 'node:crypto';
import { resolve } from 'node:path';
import { actionFailureMessage } from './action-failure.js';
import { traceCallSites } from './call-site.js';
import { callOptions, type CallOptions, type InvokeClient } from './client.js';
import { positiveTimeout, maximumTimer, serverGraceMs, serverWait } from './duration.js';
import { ConfigurationError, EokaError, ProtocolError, ScriptRunError, type ErrorDetails } from './errors.js';
import type {
  ActionOptions as WireActionOptions, AgentMode, Artifact, Expectation as WireExpectation, MethodName,
  MethodParams, MethodResults, InputMode, Destination, ScreenshotClip, ScreenshotFormat,
} from './generated/protocol.js';
import { Operation, OperationError, listOperations, operationFailure, type OperationListOptions } from './operations.js';
import { callOptionKeys, checkCallOptions, checkOptionKeys } from './options.js';
import { locator, wireAction, wireAgentAction, wireExpectation, type Action, type AgentAction, type Expectation, type LocatorInput, type LocatorObject } from './locators.js';
import { toBrowserState, toWireBrowserState, type BrowserState, toObservation, toOperationRecord, toRunResult, toStepResult, toTrace, type AgentObservation, type ScriptRunResult, type ScriptTrace, type AgentStepResult, type FrameInfo, type OperationRecord, type Receipt } from './records.js';
import { Recording, RecordingError, recordingFailure, requireCaptureCapability, validateRecordingRecord } from './recording.js';


type Declared<T> = { [K in keyof T as string extends K ? never : number extends K ? never : K]: T[K] };
export type ActionOptions = Declared<WireActionOptions>;
/** A function that runs in the page. Only its source is sent, so it cannot close over variables; pass them as arguments. */
export type PageFunction<R = unknown> = (...args: any[]) => R;
/** A value that survives JSON encoding: what crosses between Node and the page. */
export type JsonValue = null | boolean | number | string | JsonValue[] | { [key: string]: JsonValue };
/** What JSON makes of `T`: `toJSON` results, functions and `undefined` properties dropped, `Date` as `string`. */
export type Jsonified<T> =
  T extends JsonValue ? T
    : T extends undefined | symbol | ((...args: never[]) => unknown) ? null
      : T extends { toJSON(): infer R } ? Jsonified<R>
        : T extends readonly (infer U)[] ? Jsonified<U>[]
          : T extends object ? { [K in keyof T as T[K] extends undefined | symbol | ((...args: never[]) => unknown) ? never : K]: Jsonified<T[K]> }
            : JsonValue;

/** Options for a verified action. `timeoutMs` is how long the server keeps trying (default 30s). */
export interface PerformOptions {
  /** Your own operation ID, so you hold it before anything is sent. */
  operationId?: string;
  /** Stops waiting when aborted, and cancels the action on the server if it may have been sent. */
  signal?: AbortSignal;
  /** The condition that proves the action worked. */
  expect?: Expectation;
  /** How long the server keeps trying (default 30000); the SDK waits 10s longer for its answer. */
  timeoutMs?: number;
  /** How long a target that matches nothing may stay missing before the action fails (default 5000). */
  missingTargetMs?: number;
  /** Where `expect` may be satisfied: `"current"`, `"new_tab"` or `"current_or_new"`. */
  destination?: Destination;
  /** `false` fails at once, without input, when the target is missing or not actionable. */
  waitForTarget?: boolean;
}

/** Action options with the required `expect`, for actions whose own result proves nothing (click, type, pressKey, submit, drag, doubleClick). */
export type ExpectingOptions = PerformOptions & {
  /** The condition that proves the action worked; required for click, type, press_key, submit, drag and insert_text. */
  expect: Expectation;
};
/** An action that `do` and `perform` send only with an `expect`: click, type, press_key, submit, drag and insert_text. */
export type ExpectingAction = Extract<Action, { kind: 'click' | 'type' | 'press_key' | 'submit' | 'drag' }>;
/** An action that proves itself (fill reads the value back, navigate waits for the document), so `expect` is optional. */
export type SelfVerifyingAction = Exclude<Action, ExpectingAction>;
/** Options for `fill`: action options plus the text input mode. */
export type InputOptions = PerformOptions & {
  /** `"human"` clicks the field and types at a person's pace (the default with stealth), `"sequential"` types character by character at machine speed (the default without), `"bulk"` inserts at once. */
  inputMode?: InputMode;
};

/** Options for a page wait. `timeoutMs` is how long the server waits (default 30s); the SDK waits 10s longer for the answer. */
export type PageWaitOptions = CallOptions;

/** Filters and limits for `observe`. `timeoutMs` bounds the observation on the server. */
export interface AgentObserveOptions extends CallOptions {
  /** Continue from an earlier observation's cursor. */
  cursor?: string;
  /** Only controls with this ARIA role. */
  role?: string;
  /** Only controls whose accessible name contains this. */
  name?: string;
  /** The most controls to return (default 40). */
  maxControls?: number;
}

/** Options for {@link Page.read}. */
export interface ReadOptions extends CallOptions {
  /** Read only the first element matching this CSS selector, searched in the page and its iframes. */
  selector?: string;
  /** Read the whole page, navigation, headers, footers and sidebars included. */
  full?: boolean;
  /** Keep link targets as `[text](url)` (default true). */
  links?: boolean;
  /** Include images as `![alt](src)`. */
  images?: boolean;
  /** The most characters of markdown to return (default 40000). */
  maxChars?: number;
  /** Continue from this character, as `nextOffset` reported. */
  offset?: number;
}

/** The page's main content as markdown, from {@link Page.read}. */
export interface PageRead {
  /** Compact markdown: headings, paragraphs, lists, tables and links. */
  text: string;
  /** The page URL. */
  url: string;
  /** The document title. */
  title: string;
  /** Whether the content was cut, by `maxChars` or the read's time budget. */
  truncated: boolean;
  /** The offset to pass to read the rest, when `maxChars` cut the content. */
  nextOffset?: number;
}

/** Options for {@link Page.extract}. */
export interface ExtractOptions extends CallOptions {
  /** Extract only inside the first element matching this CSS selector, such as a group's `selector`. */
  selector?: string;
  /** A JSON Schema to fill by rules: an array of objects maps columns to properties by name, an object maps labelled fields and JSON-LD. */
  schema?: { [key: string]: JsonValue };
  /** Include lists and tables inside navigation, headers, footers and sidebars. */
  full?: boolean;
  /** Add image URL columns to lists. */
  images?: boolean;
  /** The most tables and lists to return, largest first (default 5). */
  maxGroups?: number;
  /** The most rows per table or list (default 50); `count` gives the full number. */
  maxRows?: number;
}

/** One table or repeated list, from {@link Page.extract}. */
export interface ExtractedGroup {
  /** `table`, `list`, or `state` for records from the page's embedded data (Next.js, Nuxt, Apollo or Redux state). */
  kind: string;
  /** The table caption, label or nearest heading, when there is one. */
  name?: string;
  /** A CSS selector for the group, to narrow the next extract; empty for `state` records that match no list on the page. */
  selector: string;
  /** The iframe URL, when the group is inside an iframe. */
  frame?: string;
  /** How many rows the group has, before `maxRows`. */
  count: number;
  /** Column names; link targets are `<name>_url` (tables: `<header> url`). */
  columns: string[];
  /** Rows of cell text, in column order. */
  rows: string[][];
}

/** Tables, lists, fields and structured data, from {@link Page.extract}. */
export interface PageExtract {
  /** The page URL. */
  url: string;
  /** Tables and repeated lists or cards, in document order. */
  groups: ExtractedGroup[];
  /** Labelled fields from definition lists and two-column key/value tables. */
  fields: Record<string, string>;
  /** The page's JSON-LD entries, navigation types left out, and the main record of its embedded data. */
  structured: JsonValue[];
  /** The filled `schema`, when one was given. */
  data?: JsonValue;
  /** Schema properties that no column or field matched; fill them from `groups` yourself. */
  missing: string[];
  /** Whether groups or rows were cut by `maxGroups`, `maxRows` or the time budget. */
  truncated: boolean;
}

/** Options for an agent `step`. `timeoutMs` is when the server must answer; `actionTimeoutMs` bounds the action itself. */
export interface AgentStepOptions extends CallOptions {
  /** The most controls in the observation after the step. */
  maxControls?: number;
  /** Where `expect` may be satisfied. */
  destination?: Destination;
  /** The condition that proves the step worked; required in verify mode for actions that need one. */
  expect?: Expectation;
  /** `"verify"` (default) requires proof; `"explore"` reports unverified outcomes honestly. */
  mode?: AgentMode;
  /** Deadline for the action itself, 1 to 300000 ms. */
  actionTimeoutMs?: number;
}

/** Where `clickShadow` clicked: the frame, the selector and viewport coordinates. */
export interface ShadowClickResult {
  /** The frame the element was in. */
  frameId: string;
  /** The selector that matched. */
  selector: string;
  /** Viewport x of the click, in CSS pixels. */
  x: number;
  /** Viewport y of the click, in CSS pixels. */
  y: number;
}
/** How a Turnstile challenge was passed: checkbox clicks and elapsed milliseconds. */
export interface TurnstileResult {
  /** Checkbox clicks it took; 0 when the page had no challenge. */
  clicks: number;
  /** How long solving took, in milliseconds. */
  elapsedMs: number;
}
/** Options for `solveTurnstile`. `timeoutMs` is how long the server tries, 1 to 120000 ms (default 30000). */
export type SolveTurnstileOptions = CallOptions;
/** A mouse button for `mouseDown` and `mouseUp`. */
export type MouseButton = MethodParams['mouse.down']['button'];
/** Call options with the mouse button (default left). */
export interface MouseButtonOptions extends CallOptions {
  /** The button (default `"left"`). */
  button?: MouseButton;
}
/** Options for `clickText`: the required `expect` plus `exact` text matching. */
export type TextClickOptions = ExpectingOptions & {
  /** Match the whole text exactly instead of as a substring. */
  exact?: boolean;
};
/** Anti-Captcha credentials and the reCAPTCHA site details for `solveCaptcha`. */
export interface SolveCaptchaOptions extends CallOptions {
  /** The Anti-Captcha API key. */
  apiKey: string;
  /** The page URL the challenge is on. */
  websiteUrl: string;
  /** The reCAPTCHA site key. */
  websiteKey: string;
  /** The solving service mode; the one supported mode is the default. */
  captchaMode?: 'anti_captcha_proxyless';
  /** The challenge type; the one supported type is the default. */
  captchaType?: 'recaptcha_v2_enterprise';
  /** The enterprise payload (`s` and friends) the site passes to reCAPTCHA. */
  enterprisePayload?: unknown;
  /** The reCAPTCHA domain, such as `recaptcha.net`, when not google.com. */
  apiDomain?: string;
  /** The page's callback function name to call with the token. */
  callback?: string;
}
const solveCaptchaKeys = ['apiKey', 'websiteUrl', 'websiteKey', 'captchaMode', 'captchaType', 'enterprisePayload', 'apiDomain', 'callback'] as const;
/** What `solveCaptcha` injected into the page. */
export interface CaptchaInjection {
  /** How the token was delivered. */
  kind: string;
  /** Existing response fields that got the token. */
  updatedCount: number;
  /** Response fields created for the token. */
  created: string[];
  /** Callbacks that were called with the token. */
  callbacks: string[];
  /** Problems met while injecting. */
  errors: string[];
  /** The user agent the solver used, when it reported one; use it for the rest of the session. */
  solverUserAgent?: string;
}
/** Request options for `fetch`, run inside the page with its cookies. */
export interface FetchOptions {
  /** HTTP method (default GET). */
  method?: string;
  /** Request headers. */
  headers?: Record<string, string>;
  /** Request body. */
  body?: string | null;
  /** Redirect handling, as in the Fetch API (default follow). */
  redirect?: 'follow' | 'manual' | 'error';
}
/** Request options for `fetchBounded`, with the most body bytes to keep. */
export interface BoundedFetchOptions extends FetchOptions {
  /** The most body bytes to keep, up to 16 MiB; the rest is dropped and `truncated` is set. 0 reads status and headers only, as Go's `FetchBounded(..., 0)` does. */
  maxBytes: number;
}
/** A whole response read by `fetch`. */
export interface FetchResult {
  /** The final URL, after redirects. */
  url: string;
  /** The HTTP status. */
  status: number;
  /** Whether the status is 200 to 299. */
  ok: boolean;
  /** Response headers, names lowercased. */
  headers: Record<string, string>;
  /** The response body as text. */
  body: string;
}
/** A response read by `fetchBounded`; `truncated` says whether the body was cut. */
export interface BoundedFetchResult {
  /** The final URL, after redirects. */
  url: string;
  /** The HTTP status. */
  status: number;
  /** The HTTP status text. */
  statusText: string;
  /** The Fetch API response type, such as `basic`, `cors` or `opaque`. */
  type: string;
  /** Whether the request was redirected. */
  redirected: boolean;
  /** Response headers, names lowercased. */
  headers: Record<string, string>;
  /** The kept part of the body as text. */
  body: string;
  /** Whether the body was cut at `maxBytes`. */
  truncated: boolean;
  /** How many body bytes were read. */
  bytesRead: number;
  /** Why the body was left out, such as an opaque or binary response. */
  bodyOmitted?: string | null;
}
/** Viewport size and device emulation for `setViewport`. */
export interface ViewportOptions {
  /** Width in CSS pixels. */
  width: number;
  /** Height in CSS pixels. */
  height: number;
  /** Device pixel ratio (default 1). */
  deviceScaleFactor?: number;
}
/** Screenshot format, quality, clip and full-page options. */
export interface ScreenshotOptions {
  /** Image format (default png). */
  format?: ScreenshotFormat | null;
  /** JPEG or WebP quality, 0 to 100. */
  quality?: number | null;
  /** The document region to capture, in CSS pixels; conflicts with `fullPage`. */
  clip?: ScreenshotClip | null;
  /** Capture the whole scrollable page instead of the viewport. */
  fullPage?: boolean | null;
}
/** Screenshot options plus the file path to write. */
export type ScreenshotFileOptions = ScreenshotOptions & {
  /** Where to write the image; the server's file policy decides which paths are allowed. */
  path: string;
} & CallOptions;
/** The file `screenshotToFile` wrote: its path, MIME type and `size` in bytes. */
export type ScreenshotFile = Artifact & {
  /** The written file's size in bytes. */
  size: number;
};
/** Options for `saveScript`: the script name, first step and whether typed values stay inline. */
export interface ScriptSaveOptions extends CallOptions {
  /** The script name (default "Recorded flow"). */
  name?: string;
  /** The first recorded step to save, numbered as `showScript` lists them (default 1). */
  fromStep?: number;
  /** Write filled and typed text literally, passwords included. Off by default: each typed value becomes a required param. */
  inlineValues?: boolean;
  /** Save steps whose target has no replayable locator. Off by default: such steps are refused with the reason. */
  allowUnstable?: boolean;
}
/** Options for `runScript`: values for the script's params. `timeoutMs` bounds the run on the server. */
export interface ScriptRunOptions extends CallOptions {
  /** Values for the script's params, by name. */
  params?: Record<string, string>;
}
/** The saved eoka-runner YAML and the params it needs. */
export type ScriptSaveResult = MethodResults['script.save'];
/** Options for `record`: output path, frame rate, size limits and an optional recording ID. */
export type RecordOptions = Pick<MethodParams['recording.start'], 'path' | 'fps' | 'maxWidth' | 'maxHeight'> & CallOptions & {
  /** Your own recording ID, so you hold it before the recording starts. */
  recordingId?: string;
};

const recordingIdPattern = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const actionOptionKeys = ['operationId', 'signal', 'expect', 'timeoutMs', 'missingTargetMs', 'destination', 'waitForTarget'];
const inputOptionKeys = ['inputMode'];
const defaultActionTimeoutMs = bundle.types.ActionOptions.properties.timeout_ms.default;
const defaultWaitMs = 30_000;
const maximumWaitMs = bundle.methods['operations.wait'].params.properties.timeout_ms.maximum;
const maximumCaptchaSolveMs = 600_000;
const maximumFetchBytes = bundle.methods.fetch.params.properties.max_body.maximum;
const fetchOptionKeys = ['method', 'headers', 'body', 'redirect'];
/** Who has the browser during a handoff: the person, back with the agent, or cancelled because the live view stopped. */
export type HandoffState = 'with_human' | 'returned' | 'cancelled';
/** A request for a person to take over the browser. */
export interface Handoff {
  /** What the person was asked to do. */
  reason: string;
  /** Who has the browser. */
  state: HandoffState;
  /** What the person typed when handing back. Untrusted text. */
  note?: string;
  /** When the handoff started, in Unix milliseconds. */
  requestedAtMs: number;
  /** When the handoff ended, in Unix milliseconds. */
  endedAtMs?: number;
}
/** A local page that streams the browser to a person. */
export interface LiveView {
  /** Opens the live view. It carries a secret token after `#`: share it only with the person who should see and control this browser. */
  url: string;
  /** Whether viewers can use the mouse and keyboard now. */
  control: boolean;
  /** How many live views are open. */
  viewers: number;
  /** The tab being shown. */
  tabId?: string;
  /** The latest handoff, if one was requested. */
  handoff?: Handoff;
}
/** Options for `startLiveView`. */
export interface LiveViewOptions extends CallOptions {
  /** Let viewers use the mouse and keyboard, not only watch (default false). */
  control?: boolean;
}
/** Options for `waitForHandback`. `timeoutMs` is how long the server waits, 1 to 600000 ms (default 30000). */
export type HandbackWaitOptions = CallOptions;

const handoffWait = bundle.methods['live.wait'].params.properties.timeout_ms;

function toHandoff(handoff: MethodResults['live.start']['handoff']): Handoff | undefined {
  if (handoff == null) return undefined;
  return {
    reason: handoff.reason,
    state: handoff.state,
    ...(handoff.note == null ? {} : { note: handoff.note }),
    requestedAtMs: handoff.requested_at_ms,
    ...(handoff.ended_at_ms == null ? {} : { endedAtMs: handoff.ended_at_ms }),
  };
}

function toLiveView(view: MethodResults['live.start']): LiveView {
  const handoff = toHandoff(view.handoff);
  return {
    url: view.url,
    control: view.control,
    viewers: view.viewers,
    ...(view.tab_id == null ? {} : { tabId: view.tab_id }),
    ...(handoff === undefined ? {} : { handoff }),
  };
}

const turnstileTimeout = bundle.methods['captcha.turnstile'].params.properties.timeout_ms;

function solveDeadline(value: number, name: string): number {
  if (!Number.isInteger(value) || value < turnstileTimeout.minimum || value > turnstileTimeout.maximum) {
    throw new ConfigurationError(`${name} must be an integer between ${turnstileTimeout.minimum} and ${turnstileTimeout.maximum} milliseconds`, { requestState: 'not_sent' });
  }
  return value;
}

function withFillValue(action: AgentAction): AgentAction {
  const fields = action as unknown as Record<string, unknown>;
  if (fields == null || fields.kind !== 'fill' || fields.value !== undefined || fields.text === undefined) return action;
  const { text, ...rest } = fields;
  return { ...rest, value: text } as unknown as AgentAction;
}

function textLocator(text: string, exact: boolean | undefined): LocatorObject {
  return { query: exact === undefined ? { kind: 'text', text } : { kind: 'text', text, exact } };
}

function rejectUnknownActionOptions(options: object, operationId: string, extra: readonly string[] = []): void {
  if (options !== null && typeof options === 'object' && Object.hasOwn(options, 'actionOptions')) {
    throw new ConfigurationError('actionOptions was removed in 0.31.0: pass expect, timeoutMs, missingTargetMs, destination and waitForTarget directly in the options.', { operationId, requestState: 'not_sent' });
  }
  checkOptionKeys(options, [...actionOptionKeys, ...extra], 'action', operationId);
}

function namedTimeout(value: unknown, name: string, operationId?: string): number {
  if (typeof value !== 'number' || !Number.isFinite(value) || value < 1 || value > maximumTimer) {
    throw new ConfigurationError(`${name} must be a number of milliseconds from 1 to ${maximumTimer}; leave it out for the default`, { operationId, requestState: 'not_sent' });
  }
  return Math.ceil(value);
}

function wireOptions(options: PerformOptions, timeoutMs: number | undefined, missingTargetMs: number | undefined): ActionOptions | undefined {
  const wire: ActionOptions = {};
  if (options.expect != null) wire.expect = wireExpectation(options.expect);
  if (timeoutMs !== undefined) wire.timeout_ms = namedTimeout(timeoutMs, 'timeoutMs');
  if (missingTargetMs !== undefined) wire.missing_target_ms = namedTimeout(missingTargetMs, 'missingTargetMs');
  if (options.destination !== undefined) wire.destination = options.destination;
  if (options.waitForTarget !== undefined) wire.wait_for_target = options.waitForTarget;
  return Object.keys(wire).length === 0 ? undefined : wire;
}

function actionBudget(options: PerformOptions): { actionMs: number; localMs: number; settleMs: number } {
  const actionMs = options.timeoutMs === undefined ? defaultActionTimeoutMs : positiveTimeout(options.timeoutMs);
  return { actionMs, localMs: Math.min(maximumTimer, actionMs + serverGraceMs), settleMs: serverGraceMs / 2 };
}

function actionDeadlineElapsed(id: string, record: OperationRecord | undefined): OperationError {
  return new OperationError('DeadlineExceeded', 'The local action deadline elapsed; recover the operation by ID to learn its outcome.', id, record, { requestState: 'acknowledged' });
}

function fetchResponse(result: MethodResults['fetch']): BoundedFetchResult {
  if (typeof result === 'string') throw new ProtocolError('fetch returned a bare body instead of a response object');
  return result as BoundedFetchResult;
}

function fetchParams(pageId: string, url: string, options: FetchOptions & { maxBytes?: number }, maxBody: number): MethodParams['fetch'] {
  const { maxBytes: _maxBytes, ...request } = options;
  return { ...request, pageId, url, max_body: maxBody };
}

function captureParams(pageId: string, capture: ScreenshotOptions): MethodParams['screenshot'] {
  const { fullPage, ...rest } = capture;
  return { ...rest, pageId, ...(fullPage == null ? {} : { full_page: fullPage }) };
}

function functionSource(fn: string | PageFunction, method: string): string {
  if (typeof fn !== 'function') return fn;
  const source = fn.toString();
  if (/\{\s*\[native code\]\s*\}$/.test(source)) {
    throw new ConfigurationError(`${method} needs a function with source text; native and bound functions cannot be sent to the page`, { requestState: 'not_sent' });
  }
  return source;
}

/** One browser tab. Actions are verified: each resolves with a `Receipt` only once its result is proven, by the action's own check or by `expect`. Get one from `Browser.newPage`, `Browser.pages` or `Browser.page`. */
export class Page implements InvokeClient {
  /** The tab's target ID. */
  readonly id: string;
  private readonly client: InvokeClient;

  /**
   * Every operation the eoka CLI offers, bound to this page and generated from
   * the operation catalog: `page.ops.console()`, `page.ops.cookies()`,
   * `page.ops.networkRecordStart()`. Inputs and results are typed. Catalog
   * actions return their record without verifying the outcome.
   */
  readonly ops: CatalogOperations;

  /**
   * Wraps an existing tab. Applications get pages from `Browser.newPage`,
   * `Browser.pages` or `Browser.page`; tests can pass a fake `InvokeClient`.
   */
  constructor(client: InvokeClient, id: string) {
    this.client = client;
    this.id = id;
    this.ops = catalogOperations(this);
  }

  /** Whether the connected eoka-server offers this protocol method. */
  supports(method: string): boolean { return this.client.supports?.(method) === true; }
  /** Whether the connected eoka-server negotiated this capability, such as `nativeRecording`. */
  hasCapability(name: string): boolean { return this.client.hasCapability?.(name) === true; }

  /** Sends a raw protocol request scoped to this page, typed by `MethodParams` and `MethodResults` from `@cbxss/eoka/protocol`. Prefer the typed methods. */
  invoke<M extends MethodName>(method: M, params: MethodParams[M], options?: CallOptions): Promise<MethodResults[M]> {
    try {
      checkCallOptions(options, method);
    } catch (error) {
      return Promise.reject(error);
    }
    return this.client.invoke(method, params, options);
  }

  /** A handle on an operation by ID, to read, wait for or cancel it. */
  operation(id: string): Operation {
    return new Operation(this.client, id);
  }

  /** The operations the server remembers, newest first. */
  async listOperations(options: OperationListOptions = {}): Promise<OperationRecord[]> {
    return listOperations(this, options);
  }

  /**
   * Starts an action and resolves once the server admits it, without waiting for verification. Wait on the returned `Operation`.
   * Click, type, press_key, submit, drag and insert_text need `expect`: leaving it out is a compile error.
   */
  async perform(action: ExpectingAction, options: ExpectingOptions): Promise<Operation>;
  /** Starts an action that proves itself, such as fill or navigate; `expect` is optional. */
  async perform(action: SelfVerifyingAction, options?: PerformOptions | null): Promise<Operation>;
  /** Starts any action, with the `expect` that a click, type, key, submit or drag needs. */
  async perform(action: Action, options: ExpectingOptions): Promise<Operation>;
  async perform(action: Action, options: PerformOptions | null = {}): Promise<Operation> {
    options ??= {};
    const id = options.operationId ?? randomUUID();
    rejectUnknownActionOptions(options, id);
    return this.cancelOnAbort(id, options.signal, () => this.start(action, options, id, options.timeoutMs, options.missingTargetMs, undefined));
  }

  private async start(action: Action, options: PerformOptions, id: string, timeoutMs: number | undefined, missingTargetMs: number | undefined, localMs: number | undefined): Promise<Operation> {
    if ((action.kind === 'click' || action.kind === 'type' || action.kind === 'press_key' || action.kind === 'submit' || action.kind === 'drag') && options.expect == null) {
      throw new OperationError('expectation_required', 'This action requires an expect option before dispatch.', id, undefined, { requestState: 'not_sent' });
    }
    try {
      const params: MethodParams['actions.perform'] = { pageId: this.id, operation_id: id, action: wireAction(action) };
      const wire = wireOptions(options, timeoutMs, missingTargetMs);
      if (wire !== undefined) params.options = wire;
      const call: CallOptions = { operationId: id };
      if (options.signal !== undefined) call.signal = options.signal;
      if (localMs !== undefined) call.timeoutMs = localMs;
      const record = await this.invoke('actions.perform', params, call);
      return new Operation(this.client, id, toOperationRecord(record));
    } catch (error) {
      throw operationFailure(error, id);
    }
  }

  /**
   * Runs any action and resolves with its receipt once the outcome is verified,
   * like the shorthand methods; `perform` is the unverified form. Click, type,
   * press_key, submit, drag and insert_text need `expect`: leaving it out is a
   * compile error.
   */
  async do(action: ExpectingAction, options: ExpectingOptions): Promise<Receipt>;
  /** Runs an action that proves itself, such as fill or navigate; `expect` is optional. */
  async do(action: SelfVerifyingAction, options?: PerformOptions | null): Promise<Receipt>;
  /** Runs any action, with the `expect` that a click, type, key, submit or drag needs. */
  async do(action: Action, options: ExpectingOptions): Promise<Receipt>;
  async do(action: Action, options: PerformOptions | null = {}): Promise<Receipt> {
    return this.verified(action, options ?? {});
  }

  private async verified(action: Action, options: PerformOptions = {}, extra: readonly string[] = []): Promise<Receipt> {
    options ??= {};
    const id = options.operationId ?? randomUUID();
    if (options !== null && typeof options === 'object') rejectUnknownActionOptions(options, id, extra);
    const budget = actionBudget(options);
    const deadline = performance.now() + budget.localMs;
    const operation = await this.cancelOnAbort(id, options.signal, () => this.start(action, options, id, budget.actionMs, options.missingTargetMs, budget.localMs));
    let record = operation.record;
    const remaining = deadline - performance.now();
    if (remaining <= 0) throw actionDeadlineElapsed(operation.id, record);
    if (record?.state === 'running' || record === undefined) {
      const call: CallOptions = { timeoutMs: remaining, operationId: id };
      if (options.signal !== undefined) call.signal = options.signal;
      const serverMs = Math.min(maximumWaitMs, Math.floor(Math.max(0, remaining - budget.settleMs)));
      record = await this.cancelOnAbort(id, options.signal, async () => {
        try {
          return toOperationRecord(await this.invoke('operations.wait', { id, timeout_ms: serverMs }, call));
        } catch (error) {
          throw operationFailure(error, id, operation.record);
        }
      });
    }
    if (performance.now() >= deadline) throw actionDeadlineElapsed(operation.id, record);
    if (record.state !== 'finished' || record.outcome !== 'verified_complete' || record.receipt?.outcome !== 'verified_complete' || record.errorCode !== undefined) {
      const details: ErrorDetails = { requestState: 'acknowledged' };
      if (record.error != null) details.cause = new EokaError(record.error.code, record.error.message, { operationId: operation.id, data: record.error });
      const code = record.errorCode ?? (record.state === 'running' ? 'OperationRunning' : record.outcome === 'verified_complete' ? 'Operation' : record.outcome);
      throw new OperationError(code, actionFailureMessage(action, options.expect, budget.actionMs, record), operation.id, record, details);
    }
    return record.receipt;
  }

  private async cancelOnAbort<T>(id: string, signal: AbortSignal | undefined, run: () => Promise<T>): Promise<T> {
    try {
      return await run();
    } catch (error) {
      if (signal?.aborted === true && !(error instanceof EokaError && error.requestState === 'not_sent')) {
        await this.invoke('operations.cancel', { id }, { operationId: id }).catch(() => undefined);
      }
      throw error;
    }
  }

  /** Navigates to `url` and resolves once the new document loads. */
  async goto(url: string, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'navigate', url }, options);
  }

  /** Replaces the value of an input, textarea or editable element and checks the value took. */
  async fill(target: LocatorInput, value: string, options: InputOptions = {}): Promise<Receipt> {
    return this.verified({ kind: 'fill', target: locator(target), value, ...(options.inputMode ? { inputMode: options.inputMode } : {}) }, options, inputOptionKeys);
  }

  /** Selects options by their `value` attribute (several for a multiple select), or one option by its visible text when no option has that value, and checks the selection. */
  async select(target: LocatorInput, value: string | string[], options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'select', target: locator(target), values: typeof value === 'string' ? [value] : value }, options);
  }

  /** Moves the pointer over the target and checks it is hovered. */
  async hover(target: LocatorInput, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'hover', target: locator(target) }, options);
  }

  /** Clicks the target. `expect` is required: the condition that proves the click worked. */
  async click(target: LocatorInput, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'click', target: locator(target) }, options);
  }

  /** Clicks the element whose text matches, preferring buttons and links. */
  async clickText(text: string, options: TextClickOptions): Promise<Receipt> {
    const { exact, ...performOptions } = options;
    return this.verified({ kind: 'click', target: textLocator(text, exact) }, performOptions);
  }

  /** Clicks along a human pointer path with human timing, as a stealth session's `click` already does. */
  async humanClick(target: LocatorInput, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'click', target: locator(target), pace: 'human' }, options);
  }

  /** Clicks the element whose text matches, along a human pointer path. */
  async humanClickText(text: string, options: TextClickOptions): Promise<Receipt> {
    const { exact, ...performOptions } = options;
    return this.verified({ kind: 'click', target: textLocator(text, exact), pace: 'human' }, performOptions);
  }

  /** Fills with human key rhythm (`inputMode: "human"`), as a stealth session's `fill` already does. About 240 ms a character. */
  async humanFill(target: LocatorInput, value: string, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'fill', target: locator(target), value, inputMode: 'human' }, options);
  }

  /** Types text into the target without clearing it first. `expect` is required. */
  async type(target: LocatorInput, text: string, options: ExpectingOptions & { inputMode?: InputMode }): Promise<Receipt> {
    return this.verified({ kind: 'type', target: locator(target), text, ...(options.inputMode ? { inputMode: options.inputMode } : {}) }, options, inputOptionKeys);
  }

  /** Presses one key, such as `"Enter"` or `"Control+A"`, on the focused element. `expect` is required. */
  async pressKey(key: string, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'press_key', key }, options);
  }

  /** Submits the form the target belongs to. `expect` is required. */
  async submit(target: LocatorInput, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'submit', target: locator(target) }, options);
  }

  /** Drags the target by `dx`, `dy` pixels. `expect` is required. */
  async drag(target: LocatorInput, dx: number, dy: number, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'drag', target: locator(target), dx, dy }, options);
  }

  /** Double-clicks the target. `expect` is required. */
  async doubleClick(target: LocatorInput, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'click', target: locator(target), count: 'double' }, options);
  }

  /** Sets the files of a file input and checks them. */
  async upload(target: LocatorInput, files: string | string[], options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'upload', target: locator(target), files: (typeof files === 'string' ? [files] : files).map(file => resolve(file)) }, options);
  }

  /** Focuses the target and checks it has focus. */
  async focus(target: LocatorInput, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'focus', target: locator(target) }, options);
  }

  /** Scrolls the target into view and checks it is in the viewport. */
  async scrollIntoView(target: LocatorInput, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'scroll_into_view', target: locator(target) }, options);
  }

  /** Goes back one history entry and waits for the document. */
  async back(options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'history', delta: -1 }, options);
  }

  /** Goes forward one history entry and waits for the document. */
  async forward(options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'history', delta: 1 }, options);
  }

  /** Reloads the page and waits for the new document. */
  async reload(options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'history', delta: 0 }, options);
  }

  /** Presses a mouse button at viewport coordinates. Low-level and unverified; pair with `mouseUp`. */
  async mouseDown(x: number, y: number, options: MouseButtonOptions = {}): Promise<void> {
    checkOptionKeys(options, ['button', ...callOptionKeys], 'mouseDown');
    const { button = 'left', ...localOptions } = options;
    await this.invoke('mouse.down', { pageId: this.id, x, y, button }, localOptions);
  }

  /** Moves the pointer to viewport coordinates. Low-level and unverified. */
  async mouseMove(x: number, y: number, options?: CallOptions): Promise<void> {
    await this.invoke('mouse.move', { pageId: this.id, x, y }, options);
  }

  /** Releases a mouse button at viewport coordinates. Low-level and unverified. */
  async mouseUp(x: number, y: number, options: MouseButtonOptions = {}): Promise<void> {
    checkOptionKeys(options, ['button', ...callOptionKeys], 'mouseUp');
    const { button = 'left', ...localOptions } = options;
    await this.invoke('mouse.up', { pageId: this.id, x, y, button }, localOptions);
  }

  /** Holds a key down. Low-level and unverified; pair with `keyUp`. */
  async keyDown(key: string, options?: CallOptions): Promise<void> {
    await this.invoke('key.down', { pageId: this.id, key }, options);
  }

  /** Releases a held key. Low-level and unverified. */
  async keyUp(key: string, options?: CallOptions): Promise<void> {
    await this.invoke('key.up', { pageId: this.id, key }, options);
  }

  /** Releases every key and button still held on this page. */
  async releaseAllInputs(options?: CallOptions): Promise<void> {
    await this.invoke('release_all_inputs', { pageId: this.id }, options);
  }

  /** The page's main content as compact markdown, iframes and shadow DOM included; the cheapest way to read an article, docs or results page. */
  async read(options: ReadOptions = {}): Promise<PageRead> {
    checkOptionKeys(options, ['selector', 'full', 'links', 'images', 'maxChars', 'offset', ...callOptionKeys], 'read');
    const { selector, full, links, images, maxChars, offset } = options;
    const params: MethodParams['read'] = { pageId: this.id };
    if (selector !== undefined) params.selector = selector;
    if (full !== undefined) params.full = full;
    if (links === false) params.no_links = true;
    if (images !== undefined) params.images = images;
    if (maxChars !== undefined) params.max_chars = maxChars;
    if (offset !== undefined) params.offset = offset;
    const read = await this.invoke('read', params, callOptions(options));
    const result: PageRead = { text: read.text, url: read.url, title: read.title, truncated: read.truncated };
    if (read.next_offset != null) result.nextOffset = read.next_offset;
    return result;
  }

  /** The page's tables, repeated lists and cards as rows, with labelled fields and JSON-LD, without a model; `schema` fills a JSON Schema from them by rules. */
  async extract(options: ExtractOptions = {}): Promise<PageExtract> {
    checkOptionKeys(options, ['selector', 'schema', 'full', 'images', 'maxGroups', 'maxRows', ...callOptionKeys], 'extract');
    const { selector, schema, full, images, maxGroups, maxRows } = options;
    const params: MethodParams['extract'] = { pageId: this.id };
    if (selector !== undefined) params.selector = selector;
    if (schema !== undefined) params.schema = schema;
    if (full !== undefined) params.full = full;
    if (images !== undefined) params.images = images;
    if (maxGroups !== undefined) params.max_groups = maxGroups;
    if (maxRows !== undefined) params.max_rows = maxRows;
    const extracted = await this.invoke('extract', params, callOptions(options));
    const groups = (extracted.groups ?? []).map((group) => {
      const result: ExtractedGroup = { kind: group.kind, selector: group.selector, count: group.count, columns: group.columns, rows: group.rows };
      if (group.name) result.name = group.name;
      if (group.frame != null) result.frame = group.frame;
      return result;
    });
    const result: PageExtract = {
      url: extracted.url,
      groups,
      fields: extracted.fields ?? {},
      structured: (extracted.structured ?? []) as JsonValue[],
      missing: extracted.missing ?? [],
      truncated: extracted.truncated,
    };
    if (extracted.data !== undefined && extracted.data !== null) result.data = extracted.data as JsonValue;
    return result;
  }

  /** The visible text of the page. */
  async text(options?: CallOptions): Promise<string> {
    return this.invoke('text', { pageId: this.id }, options);
  }

  /** The page's serialized HTML. */
  async content(options?: CallOptions): Promise<string> {
    return this.invoke('content', { pageId: this.id }, options);
  }

  /** The document title. */
  async title(options?: CallOptions): Promise<string> {
    return (await this.invoke('info', { pageId: this.id }, options)).title;
  }

  /** The current URL. */
  async url(options?: CallOptions): Promise<string> {
    return (await this.invoke('info', { pageId: this.id }, options)).url;
  }

  /** The text of the first element matching a CSS selector. */
  async getText(selector: string, options?: CallOptions): Promise<string> {
    return this.invoke('get_text', { pageId: this.id, selector }, options);
  }

  /** An attribute of the first element matching a CSS selector, or `null` when absent. */
  async getAttribute(selector: string, name: string, options?: CallOptions): Promise<string | null> {
    return (await this.invoke('get_attribute', { pageId: this.id, selector, name }, options)).value ?? null;
  }

  /** Whether a CSS selector matches any element. */
  async exists(selector: string, options?: CallOptions): Promise<boolean> {
    return (await this.invoke('exists', { pageId: this.id, selector }, options)).exists;
  }

  /** Waits until a CSS selector matches an element. */
  waitFor(selector: string, options?: PageWaitOptions): Promise<void> {
    return this.wait({ selector, state: 'attached' }, options);
  }

  /** Waits until the target matches a visible element. */
  async waitForVisible(target: LocatorInput, options?: PageWaitOptions): Promise<void> {
    return this.waitUntil({ kind: 'visible', target: locator(target) }, options);
  }

  /** Waits until an expectation holds, such as `expectText(text("Total"), "42")`. */
  async waitUntil(expect: Expectation, options?: PageWaitOptions): Promise<void> {
    if (expect == null) throw new ConfigurationError('waitUntil needs an expectation', { requestState: 'not_sent' });
    await this.wait({ expect: wireExpectation(expect) }, options);
  }

  /** Waits until the page shows `text`. */
  waitForText(text: string, options?: PageWaitOptions): Promise<void> {
    return this.wait({ text }, options);
  }

  private async wait(condition: { selector: string; state: 'attached' } | { text: string } | { expect: WireExpectation }, options: PageWaitOptions = {}): Promise<void> {
    const { serverMs = defaultWaitMs, call } = serverWait(options, 'waitTimeoutMs');
    checkOptionKeys(options, callOptionKeys, 'wait');
    if (call.timeoutMs === undefined) call.timeoutMs = serverMs + serverGraceMs;
    await this.invoke('wait', { ...condition, pageId: this.id, timeout: serverMs }, call);
  }

  /** Calls a function in the page with JSON arguments and resolves with its JSON result. Arguments and result are at most 1 MiB. */
  evaluate<F extends PageFunction>(fn: F, args?: Parameters<F>, options?: CallOptions): Promise<Jsonified<Awaited<ReturnType<F>>>>;
  /** Calls a function given as source text, such as `"(a, b) => a + b"`, and resolves with its JSON result. */
  evaluate(fn: string, args?: unknown[], options?: CallOptions): Promise<JsonValue>;
  async evaluate(fn: string | PageFunction, args: unknown[] = [], options?: CallOptions): Promise<unknown> {
    return this.invoke('eval', { pageId: this.id, code: functionSource(fn, 'page.evaluate'), function: true, arguments: args }, options);
  }

  /** Evaluates a script (not a function) in the page and resolves with its JSON result. */
  async evaluateRaw(js: string, options?: CallOptions): Promise<JsonValue> {
    return await this.invoke('eval', { pageId: this.id, code: js, raw: true, json: true }, options) as JsonValue;
  }

  /** Calls a function in the page for its side effects and discards the result. */
  execute<F extends PageFunction>(fn: F, args?: Parameters<F>, options?: CallOptions): Promise<void>;
  /** Calls a function given as source text, such as `"(n) => { window.count = n; }"`, and discards the result. */
  execute(fn: string, args?: unknown[], options?: CallOptions): Promise<void>;
  /** Calls a function in the page for its side effects and discards the result. */
  async execute(fn: string | PageFunction, args: unknown[] = [], options?: CallOptions): Promise<void> {
    await this.invoke('exec', { pageId: this.id, code: functionSource(fn, 'page.execute'), function: true, arguments: args }, options);
  }

  /** Evaluates a script in the page for its side effects. */
  async executeRaw(js: string, options?: CallOptions): Promise<void> {
    await this.invoke('exec', { pageId: this.id, code: js, raw: true }, options);
  }

  /** Every frame of the page, cross-origin iframes included. */
  async frames(options?: CallOptions): Promise<FrameInfo[]> {
    return (await this.invoke('frames', { pageId: this.id }, options)).map((frame) => {
      const info = { id: frame.id, url: frame.url };
      return frame.name == null ? info : { ...info, name: frame.name };
    });
  }

  /** Clicks the first match of a selector searched through every shadow root, closed ones included, with human movement. */
  async clickShadow(
    selector: string,
    options: { frameId?: string } & CallOptions = {},
  ): Promise<ShadowClickResult> {
    const { serverMs: resolveTimeoutMs, call: callOptions } = serverWait(options, 'resolveTimeoutMs');
    checkOptionKeys(options, ['frameId', ...callOptionKeys], 'clickShadow');
    const { frameId } = options;
    const click = await this.invoke('click_shadow', {
      pageId: this.id,
      selector,
      ...(frameId === undefined ? {} : { frame_id: frameId }),
      ...(resolveTimeoutMs === undefined ? {} : { timeout_ms: resolveTimeoutMs }),
    }, callOptions);
    return { frameId: click.frame_id, selector: click.selector, x: click.x, y: click.y };
  }

  /** Passes a Cloudflare Turnstile challenge on this page, if there is one. Best effort; not a general CAPTCHA solver. */
  async solveTurnstile(options: SolveTurnstileOptions = {}): Promise<TurnstileResult> {
    if (Object.hasOwn(options, 'solveTimeoutMs')) serverWait(options, 'solveTimeoutMs');
    checkOptionKeys(options, callOptionKeys, 'solveTurnstile');
    const solveMs = solveDeadline(options.timeoutMs ?? turnstileTimeout.default, 'timeoutMs');
    const { call } = serverWait(options, 'solveTimeoutMs');
    const solved = await this.invoke('captcha.turnstile', { pageId: this.id, timeout_ms: solveMs }, { ...call, timeoutMs: solveMs + serverGraceMs });
    return { clicks: solved.clicks, elapsedMs: solved.elapsed_ms };
  }

  /** Solves a reCAPTCHA v2 Enterprise challenge through Anti-Captcha and injects the token. Needs a server built with `anti-captcha`. */
  async solveCaptcha(options: SolveCaptchaOptions): Promise<CaptchaInjection> {
    checkOptionKeys(options, [...solveCaptchaKeys, ...callOptionKeys], 'solveCaptcha');
    const {
      apiKey, websiteUrl, websiteKey, captchaMode = 'anti_captcha_proxyless', captchaType = 'recaptcha_v2_enterprise',
      enterprisePayload, apiDomain, callback, ...localOptions
    } = options;
    const params: MethodParams['page.solve_captcha'] = { pageId: this.id, apiKey, captchaMode, captchaType, websiteURL: websiteUrl, websiteKey };
    if (enterprisePayload !== undefined) params.enterprisePayload = enterprisePayload;
    if (apiDomain !== undefined) params.apiDomain = apiDomain;
    if (callback !== undefined) params.callback = callback;
    const { serverMs, call } = serverWait(localOptions, 'solveTimeoutMs');
    if (serverMs !== undefined) {
      if (serverMs > maximumCaptchaSolveMs) throw new ConfigurationError(`timeoutMs must be at most ${maximumCaptchaSolveMs}`, { requestState: 'not_sent' });
      params.timeoutMs = serverMs;
    }
    const { injection } = await this.invoke('page.solve_captcha', params, call);
    const result: CaptchaInjection = {
      kind: injection.kind, updatedCount: injection.updated_count, created: injection.created, callbacks: injection.callbacks, errors: injection.errors,
    };
    if (injection.solverUserAgent != null) result.solverUserAgent = injection.solverUserAgent;
    return result;
  }

  /** Captures cookies and storage of this browser session so `restoreState` can bring them back. */
  async captureState(options?: CallOptions): Promise<BrowserState> {
    return toBrowserState((await this.invoke('page.capture_state', { pageId: this.id }, options)).state);
  }

  /** Restores cookies and storage captured by `captureState`. */
  async restoreState(state: BrowserState, options?: CallOptions): Promise<void> {
    await this.invoke('page.restore_state', { pageId: this.id, state: toWireBrowserState(state) }, options);
  }

  /** Runs `fetch` in the page, with its cookies and origin, and returns the whole response. Fails when the body cannot be returned whole. */
  async fetch(url: string, fetchOptions: FetchOptions = {}, options?: CallOptions): Promise<FetchResult> {
    checkOptionKeys(fetchOptions, fetchOptionKeys, 'fetch request');
    const response = fetchResponse(await this.invoke('fetch', fetchParams(this.id, url, fetchOptions, maximumFetchBytes), options));
    if (response.truncated || response.bodyOmitted === 'binary') {
      throw new EokaError(response.truncated ? 'fetch_body_truncated' : 'fetch_binary_body', `The response body ${response.truncated ? `exceeds ${maximumFetchBytes} bytes` : 'is binary'}; use fetchBounded to inspect it.`, { requestState: 'acknowledged', data: response });
    }
    const { url: finalUrl, status, headers, body } = response;
    return { url: finalUrl, status, ok: status >= 200 && status < 300, headers, body };
  }

  /** Runs `fetch` in the page and returns at most `maxBytes` of the body, saying whether it was cut. */
  async fetchBounded(url: string, fetchOptions: BoundedFetchOptions, options?: CallOptions): Promise<BoundedFetchResult> {
    checkOptionKeys(fetchOptions, [...fetchOptionKeys, 'maxBytes'], 'fetchBounded request');
    const maxBytes = fetchOptions?.maxBytes;
    if (!Number.isInteger(maxBytes) || maxBytes < 0 || maxBytes > maximumFetchBytes) {
      throw new ConfigurationError(`fetchBounded needs maxBytes, an integer from 0 to ${maximumFetchBytes}`, { requestState: 'not_sent' });
    }
    return fetchResponse(await this.invoke('fetch', fetchParams(this.id, url, fetchOptions, maxBytes), options));
  }

  /** A screenshot of the page as image bytes (PNG by default). */
  async screenshot(options: ScreenshotOptions & CallOptions = {}): Promise<Buffer> {
    checkOptionKeys(options, ['format', 'quality', 'clip', 'fullPage', ...callOptionKeys], 'screenshot');
    requireCaptureCapability(this.client, 'screenshot', 'screenshotOptions');
    const { signal, timeoutMs, operationId, ...capture } = options;
    const shot = await this.invoke('screenshot', { ...captureParams(this.id, capture), inline: true }, callOptions(options)) as { dataBase64: string };
    return Buffer.from(shot.dataBase64, 'base64');
  }

  /** Writes a screenshot to `path` and returns the file. */
  async screenshotToFile(options: ScreenshotFileOptions): Promise<ScreenshotFile> {
    checkOptionKeys(options, ['path', 'format', 'quality', 'clip', 'fullPage', ...callOptionKeys], 'screenshotToFile');
    requireCaptureCapability(this.client, 'screenshot', 'screenshotFile');
    const { signal, timeoutMs, operationId, path, ...capture } = options;
    return await this.invoke('screenshot', { ...captureParams(this.id, capture), output: resolve(path) }, callOptions(options)) as ScreenshotFile;
  }

  /** Starts a native video recording of this page. Stop it with `Recording.stop`. */
  async record(options: RecordOptions): Promise<Recording> {
    checkOptionKeys(options, ['path', 'fps', 'maxWidth', 'maxHeight', 'recordingId', ...callOptionKeys], 'record', options?.recordingId);
    const id = options.recordingId ?? randomUUID();
    let path: string | undefined;
    try {
      path = resolve(options.path);
      requireCaptureCapability(this.client, 'recording.start', 'nativeRecording');
      if (!recordingIdPattern.test(id)) {
        throw new RecordingError('Configuration', 'recordingId must be a UUID.', id, undefined, { requestState: 'not_sent' }, path);
      }
      const { signal, timeoutMs, operationId, recordingId, path: outputPath, ...nativeOptions } = options;
      const record = await this.invoke('recording.start', { ...nativeOptions, pageId: this.id, recordingId: id, path }, callOptions(options));
      validateRecordingRecord(record, id, this.id, path);
      if (record.state === 'failed' || record.state === 'cancelled') {
        throw new RecordingError(record.failure?.code ?? 'RecordingInvalidState', record.failure?.message ?? `Recording ${id} is ${record.state}.`, id, record, { requestState: 'acknowledged' });
      }
      return new Recording(this.client, id, record);
    } catch (error) {
      throw recordingFailure(error, id, undefined, path, this.id);
    }
  }

  /** Sets the viewport size and device emulation. */
  async setViewport(viewport: ViewportOptions, options?: CallOptions): Promise<void> {
    checkOptionKeys(viewport, ['width', 'height', 'deviceScaleFactor'], 'setViewport');
    const { width, height, deviceScaleFactor = 1 } = viewport;
    await this.invoke('emulate', { pageId: this.id, width, height, dpr: deviceScaleFactor, desktop: true }, options);
  }

  /** Removes viewport emulation. */
  async resetViewport(options?: CallOptions): Promise<void> {
    await this.invoke('emulate', { pageId: this.id, reset: true }, options);
  }

  /** An agent view of the page: its controls with stable refs, for `step`. */
  async observe(options: AgentObserveOptions = {}): Promise<AgentObservation> {
    const { maxControls, cursor, role, name } = options;
    const { serverMs, call: localOptions } = serverWait(options, 'observationTimeoutMs');
    checkOptionKeys(options, ['cursor', 'role', 'name', 'maxControls', ...callOptionKeys], 'observe');
    const params: MethodParams['agent.observe'] = { pageId: this.id };
    if (cursor !== undefined) params.cursor = cursor;
    if (role !== undefined) params.role = role;
    if (name !== undefined) params.name = name;
    if (serverMs !== undefined) params.timeout_ms = serverMs;
    if (maxControls !== undefined) params.max_controls = maxControls;
    return toObservation(await this.invoke('agent.observe', params, localOptions));
  }

  /** Runs one agent action and returns its result with a fresh observation. */
  async step(action: AgentAction, options: AgentStepOptions = {}): Promise<AgentStepResult> {
    const { operationId = randomUUID(), maxControls, actionTimeoutMs, expect, mode, destination } = options;
    try {
      const { serverMs, call } = serverWait(options, 'observationTimeoutMs');
      checkOptionKeys(options, ['maxControls', 'actionTimeoutMs', 'expect', 'mode', 'destination', ...callOptionKeys], 'step', operationId);
      const params: MethodParams['agent.step'] = { pageId: this.id, action: wireAgentAction(withFillValue(action)), operation_id: operationId };
      if (expect !== undefined) params.expect = wireExpectation(expect);
      if (mode !== undefined) params.mode = mode;
      if (destination !== undefined) params.destination = destination;
      if (actionTimeoutMs !== undefined) params.action_timeout_ms = namedTimeout(actionTimeoutMs, 'actionTimeoutMs', operationId);
      if (serverMs !== undefined) params.timeout_ms = serverMs;
      if (maxControls !== undefined) params.max_controls = maxControls;
      return toStepResult(await this.cancelOnAbort(operationId, options.signal, () => this.invoke('agent.step', params, { ...call, operationId })));
    } catch (error) {
      throw operationFailure(error, operationId);
    }
  }

  /**
   * Turn the verified steps recorded in this browser session into eoka-runner
   * YAML. Typed values become `{{params}}` unless `inlineValues` is set.
   */
  async saveScript(options: ScriptSaveOptions = {}): Promise<ScriptSaveResult> {
    checkOptionKeys(options, ['name', 'fromStep', 'inlineValues', 'allowUnstable', ...callOptionKeys], 'saveScript');
    const { name, fromStep, inlineValues, allowUnstable, ...localOptions } = options;
    const params: MethodParams['script.save'] = { pageId: this.id };
    if (name !== undefined) params.name = name;
    if (fromStep !== undefined) params.from_step = fromStep;
    if (inlineValues !== undefined) params.inline_values = inlineValues;
    if (allowUnstable !== undefined) params.allow_unstable = allowUnstable;
    return this.invoke('script.save', params, localOptions);
  }

  /**
   * Replay saved script YAML in this browser session. Resolves when every step
   * verified; otherwise throws `ScriptRunError`, whose `result` names the
   * failed step, the steps left and the page as it stands.
   */
  async runScript(yaml: string, options: ScriptRunOptions = {}): Promise<ScriptRunResult> {
    const { params: values } = options;
    const { serverMs, call: localOptions } = serverWait(options, 'runTimeoutMs');
    checkOptionKeys(options, ['params', ...callOptionKeys], 'runScript');
    const params: MethodParams['script.run'] = { pageId: this.id, yaml };
    if (values !== undefined) params.params = values;
    if (serverMs !== undefined) params.timeout_ms = serverMs;
    const result = toRunResult(await this.invoke('script.run', params, localOptions));
    if (result.status !== 'verified_complete') throw new ScriptRunError(result);
    return result;
  }

  /** The verified steps recorded so far. */
  async showScript(options?: CallOptions): Promise<ScriptTrace> {
    return toTrace(await this.invoke('script.show', { pageId: this.id }, options));
  }

  /** Forgets the recorded steps and returns how many there were. */
  async clearScript(options?: CallOptions): Promise<number> {
    return (await this.invoke('script.clear', { pageId: this.id }, options)).cleared;
  }

  /**
   * Starts a live view of this page on 127.0.0.1 and returns its URL. Calling
   * it again returns the running view with `control` applied. Input from the
   * view reaches the page as trusted native events.
   */
  async startLiveView(options: LiveViewOptions = {}): Promise<LiveView> {
    checkOptionKeys(options, ['control', ...callOptionKeys], 'startLiveView');
    const { control = false, ...call } = options;
    return toLiveView(await this.invoke('live.start', { pageId: this.id, control }, call));
  }

  /**
   * Asks a person to take over this page, for an MFA code, a login or a
   * captcha. Resolves with the live view whose URL to give them; they get
   * control until they press Hand back. Wait with `waitForHandback` before
   * acting on the page again.
   */
  async handoff(reason: string, options?: CallOptions): Promise<LiveView> {
    return toLiveView(await this.invoke('live.handoff', { pageId: this.id, reason }, options));
  }

  /**
   * Waits for the person to hand back. Running out of time is not an error:
   * `handoff.state` is still `with_human`, so wait again.
   */
  async waitForHandback(options: HandbackWaitOptions = {}): Promise<LiveView> {
    checkOptionKeys(options, callOptionKeys, 'waitForHandback');
    const waitMs = options.timeoutMs ?? handoffWait.default;
    if (!Number.isInteger(waitMs) || waitMs < handoffWait.minimum || waitMs > handoffWait.maximum) {
      throw new ConfigurationError(`timeoutMs must be an integer between ${handoffWait.minimum} and ${handoffWait.maximum} milliseconds`, { requestState: 'not_sent' });
    }
    const view = await this.invoke('live.wait', { pageId: this.id, timeout_ms: waitMs }, { ...options, timeoutMs: waitMs + serverGraceMs });
    return toLiveView(view);
  }

  /** Stops the live view, disconnects its viewers and cancels an open handoff. Resolves with the handoff as it ended, if there was one. */
  async stopLiveView(options?: CallOptions): Promise<Handoff | undefined> {
    return toHandoff((await this.invoke('live.stop', { pageId: this.id }, options)).handoff);
  }

  /** Closes this tab. */
  async close(options?: CallOptions): Promise<void> {
    const closed = await this.invoke('browser.close_tab', { pageId: this.id }, options);
    if (closed.cleanupError != null) {
      throw new EokaError('CleanupFailed', `The tab closed but cleanup failed: ${closed.cleanupError}`, { requestState: 'acknowledged', data: closed });
    }
  }

  /** Closes this tab, for `await using`. */
  [Symbol.asyncDispose](): Promise<void> { return this.close(); }
}

traceCallSites(Page.prototype);
