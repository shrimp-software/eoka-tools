import { catalogOperations, type CatalogOperations } from './generated/catalog.js';
import bundle from './generated/schema-bundle.json' with { type: 'json' };
import { Buffer } from 'node:buffer';
import { randomUUID } from 'node:crypto';
import { resolve } from 'node:path';
import { actionFailureMessage } from './action-failure.js';
import { traceCallSites } from './call-site.js';
import { callOptions, type CallOptions, type InvokeClient } from './client.js';
import { duration, maximumTimer, serverGraceMs, serverWait } from './duration.js';
import { ConfigurationError, EokaError, ScriptRunError, type ErrorDetails } from './errors.js';
import type {
  Action, ActionOptions as WireActionOptions, AgentAction, AgentMode, AgentObservation,
  AgentStepResult, Artifact, BrowserState, Expectation, LocatorSpec, MethodName,
  MethodParams, MethodResults, InputMode, Destination, ScreenshotClip, ScreenshotFormat,
} from './generated/protocol.js';
import { Operation, OperationError, operationFailure } from './operations.js';
import { expectation, locator, type LocatorInput } from './locators.js';
import { toOperationRecord, type OperationRecord, type Receipt } from './records.js';
import { Recording, RecordingError, recordingFailure, requireCaptureCapability, validateRecordingRecord } from './recording.js';


type Declared<T> = { [K in keyof T as string extends K ? never : number extends K ? never : K]: T[K] };
export type ActionOptions = Declared<WireActionOptions>;
export type PageFunction<R = unknown> = (...args: any[]) => R;
export type JsonValue = null | boolean | number | string | JsonValue[] | { [key: string]: JsonValue };
export type Jsonified<T> =
  T extends JsonValue ? T
    : T extends undefined | symbol | ((...args: never[]) => unknown) ? null
      : T extends { toJSON(): infer R } ? Jsonified<R>
        : T extends readonly (infer U)[] ? Jsonified<U>[]
          : T extends object ? { [K in keyof T as T[K] extends undefined | symbol | ((...args: never[]) => unknown) ? never : K]: Jsonified<T[K]> }
            : JsonValue;

export interface PerformOptions {
  operationId?: string;
  signal?: AbortSignal;
  expect?: Expectation;
  timeoutMs?: number;
  missingTargetMs?: number;
  destination?: Destination;
  waitForTarget?: boolean;
}

export type ExpectingOptions = PerformOptions & { expect: Expectation };
export type InputOptions = PerformOptions & { inputMode?: InputMode };

export type PageWaitOptions = CallOptions;

export interface AgentObserveOptions extends CallOptions {
  cursor?: string;
  role?: string;
  name?: string;
  maxControls?: number;
}

export interface AgentStepOptions extends CallOptions {
  maxControls?: number;
  destination?: Destination;
  expect?: Expectation;
  mode?: AgentMode;
  actionTimeoutMs?: number;
}

export interface ShadowClickResult { frameId: string; selector: string; x: number; y: number }
export interface TurnstileResult { clicks: number; elapsedMs: number }
export type SolveTurnstileOptions = CallOptions;
export type MouseButton = MethodParams['mouse.down']['button'];
export interface MouseButtonOptions extends CallOptions { button?: MouseButton }
export type TextClickOptions = ExpectingOptions & { exact?: boolean };
export interface SolveCaptchaOptions extends CallOptions {
  apiKey: string;
  websiteUrl: string;
  websiteKey: string;
  captchaMode?: 'anti_captcha_proxyless';
  captchaType?: 'recaptcha_v2_enterprise';
  enterprisePayload?: unknown;
  apiDomain?: string;
  callback?: string;
}
export interface CaptchaInjection {
  kind: string; updatedCount: number; created: string[]; callbacks: string[]; errors: string[]; solverUserAgent?: string;
}
export interface FetchOptions { method?: string; headers?: Record<string, string>; body?: string | null; redirect?: string }
export interface BoundedFetchOptions extends FetchOptions { maxBytes?: number }
export interface FetchResult { url: string; status: number; ok: boolean; headers: Record<string, string>; body: string }
export interface BoundedFetchResult {
  url: string; status: number; statusText: string; type: string; redirected: boolean;
  headers: Record<string, string>; body: string; truncated: boolean; bytesRead: number; bodyOmitted?: string | null;
}
export interface ViewportOptions { width: number; height: number; deviceScaleFactor?: number }
export interface ScreenshotOptions { format?: ScreenshotFormat | null; quality?: number | null; clip?: ScreenshotClip | null; fullPage?: boolean | null }
export type ScreenshotFileOptions = ScreenshotOptions & { path: string } & CallOptions;
export type ScreenshotFile = Artifact & { size: number };
export interface ScriptSaveOptions extends CallOptions { name?: string; fromStep?: number; inlineValues?: boolean; allowUnstable?: boolean }
export interface ScriptRunOptions extends CallOptions { params?: Record<string, string> }
export type ScriptSaveResult = MethodResults['script.save'];
export type ScriptRunResult = MethodResults['script.run'];
export type ScriptTrace = MethodResults['script.show'];
export type RecordOptions = Pick<MethodParams['recording.start'], 'path' | 'fps' | 'maxWidth' | 'maxHeight'> & CallOptions & { recordingId?: string };

const recordingIdPattern = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const actionOptionKeys = ['operationId', 'signal', 'expect', 'timeoutMs', 'missingTargetMs', 'destination', 'waitForTarget', 'inputMode', 'exact'];
const defaultActionTimeoutMs = bundle.types.ActionOptions.properties.timeout_ms.default;
const defaultMissingTargetMs = 5_000;
const defaultWaitMs = 30_000;
const maximumWaitMs = bundle.methods['operations.wait'].params.properties.timeout_ms.maximum;
const maximumFetchBytes = bundle.methods.fetch.params.properties.max_body.maximum;
const defaultBoundedFetchBytes = 8192;
const turnstileTimeout = bundle.methods['captcha.turnstile'].params.properties.timeout_ms;

function solveDeadline(value: number, name: string): number {
  if (!Number.isInteger(value) || value < turnstileTimeout.minimum || value > turnstileTimeout.maximum) {
    throw new ConfigurationError(`${name} must be an integer between ${turnstileTimeout.minimum} and ${turnstileTimeout.maximum} milliseconds`, { requestState: 'not_sent' });
  }
  return value;
}

function withFillValue(action: AgentAction): AgentAction {
  const fields = action as unknown as Record<string, unknown>;
  if (fields.kind !== 'fill' || fields.value !== undefined || fields.text === undefined) return action;
  const { text, ...rest } = fields;
  return { ...rest, value: text } as unknown as AgentAction;
}

function textLocator(text: string, exact: boolean | undefined): LocatorSpec {
  return { query: exact === undefined ? { kind: 'text', text } : { kind: 'text', text, exact } };
}

function comparable(name: string): string {
  return name.replace(/[^a-z0-9]/gi, '').toLowerCase();
}

function rejectUnknownActionOptions(options: object, operationId: string): void {
  for (const key of Object.keys(options)) {
    if (actionOptionKeys.includes(key)) continue;
    if (key === 'actionOptions') {
      throw new ConfigurationError('actionOptions was removed in 0.31.0: pass expect, timeoutMs, missingTargetMs, destination and waitForTarget directly in the options.', { operationId, requestState: 'not_sent' });
    }
    const intended = actionOptionKeys.find(name => comparable(name) === comparable(key));
    throw new ConfigurationError(
      `Unknown action option "${key}"${intended === undefined ? '.' : `; did you mean "${intended}"?`} Valid options: ${actionOptionKeys.join(', ')}.`,
      { operationId, requestState: 'not_sent' },
    );
  }
}

function wireOptions(options: PerformOptions, timeoutMs: number | undefined, missingTargetMs: number | undefined): ActionOptions | undefined {
  const wire: ActionOptions = {};
  if (options.expect != null) wire.expect = expectation(options.expect);
  if (timeoutMs !== undefined) wire.timeout_ms = timeoutMs;
  if (missingTargetMs !== undefined) wire.missing_target_ms = missingTargetMs;
  if (options.destination !== undefined) wire.destination = options.destination;
  if (options.waitForTarget !== undefined) wire.wait_for_target = options.waitForTarget;
  return Object.keys(wire).length === 0 ? undefined : wire;
}

function actionBudget(options: PerformOptions): { actionMs: number; localMs: number; settleMs: number } {
  const actionMs = options.timeoutMs === undefined ? defaultActionTimeoutMs : Math.ceil(duration(options.timeoutMs, 0, 'timeoutMs'));
  return { actionMs, localMs: actionMs === 0 ? 0 : Math.min(maximumTimer, actionMs + serverGraceMs), settleMs: serverGraceMs / 2 };
}

function actionDeadlineElapsed(id: string, record: OperationRecord | undefined): OperationError {
  return new OperationError('DeadlineExceeded', 'The local action deadline elapsed; recover the operation by ID to learn its outcome.', id, record, { requestState: 'acknowledged' });
}

function fetchParams(pageId: string, url: string, options: BoundedFetchOptions, maxBody: number): MethodParams['fetch'] {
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

export class Page implements InvokeClient {
  readonly id: string;
  private readonly client: InvokeClient;

  /**
   * Every operation the eoka CLI offers, bound to this page and generated from
   * the operation catalog: `page.ops.console()`, `page.ops.cookies()`,
   * `page.ops.networkRecordStart()`. Inputs and results are typed.
   */
  readonly ops: CatalogOperations;

  constructor(client: InvokeClient, id: string) {
    this.client = client;
    this.id = id;
    this.ops = catalogOperations(this);
  }

  supports(method: string): boolean { return this.client.supports?.(method) === true; }
  hasCapability(name: string): boolean { return this.client.hasCapability?.(name) === true; }

  invoke<M extends MethodName>(method: M, params: MethodParams[M], options?: CallOptions): Promise<MethodResults[M]> {
    return this.client.invoke(method, params, options);
  }

  operation(id: string): Operation {
    return new Operation(this.client, id);
  }

  async listOperations(params: MethodParams['operations.list'] = {}, options?: CallOptions): Promise<OperationRecord[]> {
    return (await this.invoke('operations.list', params, options)).map(toOperationRecord);
  }

  async perform(action: Action, options: PerformOptions = {}): Promise<Operation> {
    const id = options.operationId ?? randomUUID();
    if (options !== null && typeof options === 'object') rejectUnknownActionOptions(options, id);
    return this.start(action, options, id, options.timeoutMs, options.missingTargetMs, undefined);
  }

  private async start(action: Action, options: PerformOptions, id: string, timeoutMs: number | undefined, missingTargetMs: number | undefined, localMs: number | undefined): Promise<Operation> {
    if ((action.kind === 'click' || action.kind === 'type' || action.kind === 'press_key' || action.kind === 'submit' || action.kind === 'drag' || action.kind === 'insert_text') && options.expect == null) {
      throw new OperationError('expectation_required', 'This action requires an expect option before dispatch.', id, undefined, { requestState: 'not_sent' });
    }
    try {
      const params: MethodParams['actions.perform'] = { pageId: this.id, operation_id: id, action };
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

  private async verified(action: Action, options: PerformOptions = {}): Promise<Receipt> {
    const id = options.operationId ?? randomUUID();
    if (options !== null && typeof options === 'object') rejectUnknownActionOptions(options, id);
    const budget = actionBudget(options);
    const deadline = performance.now() + budget.localMs;
    const missingTargetMs = options.missingTargetMs ?? (options.timeoutMs === undefined ? undefined : Math.max(defaultMissingTargetMs, budget.actionMs));
    const operation = await this.cancelOnAbort(id, options.signal, () => this.start(action, options, id, budget.actionMs, missingTargetMs, budget.localMs));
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

  goto(url: string, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'navigate', url }, options);
  }

  fill(target: LocatorInput, value: string, options: InputOptions = {}): Promise<Receipt> {
    return this.verified({ kind: 'fill', target: locator(target), value, input_mode: options.inputMode ?? 'sequential' }, options);
  }

  select(target: LocatorInput, value: string | string[], options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'select', target: locator(target), values: typeof value === 'string' ? [value] : value }, options);
  }

  hover(target: LocatorInput, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'hover', target: locator(target) }, options);
  }

  click(target: LocatorInput, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'click', target: locator(target) }, options);
  }

  clickText(text: string, options: TextClickOptions): Promise<Receipt> {
    const { exact, ...performOptions } = options;
    return this.verified({ kind: 'click', target: textLocator(text, exact) }, performOptions);
  }

  humanClick(target: LocatorInput, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'click', target: locator(target), human: true }, options);
  }

  humanClickText(text: string, options: TextClickOptions): Promise<Receipt> {
    const { exact, ...performOptions } = options;
    return this.verified({ kind: 'click', target: textLocator(text, exact), human: true }, performOptions);
  }

  humanFill(target: LocatorInput, value: string, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'fill', target: locator(target), value, input_mode: 'human' }, options);
  }

  type(target: LocatorInput, text: string, options: ExpectingOptions & { inputMode?: InputMode }): Promise<Receipt> {
    return this.verified({ kind: 'type', target: locator(target), text, input_mode: options.inputMode ?? 'sequential' }, options);
  }

  pressKey(key: string, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'press_key', key }, options);
  }

  submit(target: LocatorInput, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'submit', target: locator(target) }, options);
  }

  drag(target: LocatorInput, dx: number, dy: number, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'drag', target: locator(target), dx, dy }, options);
  }

  doubleClick(target: LocatorInput, options: ExpectingOptions): Promise<Receipt> {
    return this.verified({ kind: 'click', target: locator(target), double: true }, options);
  }

  upload(target: LocatorInput, files: string | string[], options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'upload', target: locator(target), files: (typeof files === 'string' ? [files] : files).map(file => resolve(file)) }, options);
  }

  focus(target: LocatorInput, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'focus', target: locator(target) }, options);
  }

  scrollIntoView(target: LocatorInput, options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'scroll_into_view', target: locator(target) }, options);
  }

  back(options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'back' }, options);
  }

  forward(options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'forward' }, options);
  }

  reload(options?: PerformOptions): Promise<Receipt> {
    return this.verified({ kind: 'reload' }, options);
  }

  async mouseDown(x: number, y: number, options: MouseButtonOptions = {}): Promise<void> {
    const { button = 'left', ...localOptions } = options;
    await this.invoke('mouse.down', { pageId: this.id, x, y, button }, localOptions);
  }

  async mouseMove(x: number, y: number, options?: CallOptions): Promise<void> {
    await this.invoke('mouse.move', { pageId: this.id, x, y }, options);
  }

  async mouseUp(x: number, y: number, options: MouseButtonOptions = {}): Promise<void> {
    const { button = 'left', ...localOptions } = options;
    await this.invoke('mouse.up', { pageId: this.id, x, y, button }, localOptions);
  }

  async keyDown(key: string, options?: CallOptions): Promise<void> {
    await this.invoke('key.down', { pageId: this.id, key }, options);
  }

  async keyUp(key: string, options?: CallOptions): Promise<void> {
    await this.invoke('key.up', { pageId: this.id, key }, options);
  }

  async releaseAllInputs(options?: CallOptions): Promise<void> {
    await this.invoke('release_all_inputs', { pageId: this.id }, options);
  }

  async text(options?: CallOptions): Promise<string> {
    return this.invoke('text', { pageId: this.id }, options);
  }

  async content(options?: CallOptions): Promise<string> {
    return this.invoke('content', { pageId: this.id }, options);
  }

  async title(options?: CallOptions): Promise<string> {
    return (await this.invoke('info', { pageId: this.id }, options)).title;
  }

  async url(options?: CallOptions): Promise<string> {
    return (await this.invoke('info', { pageId: this.id }, options)).url;
  }

  async getText(selector: string, options?: CallOptions): Promise<string> {
    return this.invoke('get_text', { pageId: this.id, selector }, options);
  }

  async getAttribute(selector: string, name: string, options?: CallOptions): Promise<string | null> {
    return (await this.invoke('get_attribute', { pageId: this.id, selector, name }, options)).value ?? null;
  }

  async exists(selector: string, options?: CallOptions): Promise<boolean> {
    return (await this.invoke('exists', { pageId: this.id, selector }, options)).exists;
  }

  waitFor(selector: string, options?: PageWaitOptions): Promise<void> {
    return this.wait({ selector, state: 'attached' }, options);
  }

  waitForVisible(target: LocatorInput, options?: PageWaitOptions): Promise<void> {
    return this.waitUntil({ kind: 'visible', target: locator(target) }, options);
  }

  async waitUntil(expect: Expectation, options?: PageWaitOptions): Promise<void> {
    if (expect == null) throw new ConfigurationError('waitUntil needs an expectation', { requestState: 'not_sent' });
    await this.wait({ expect: expectation(expect) }, options);
  }

  waitForText(text: string, options?: PageWaitOptions): Promise<void> {
    return this.wait({ text }, options);
  }

  private async wait(condition: { selector: string; state: 'attached' } | { text: string } | { expect: Expectation }, options: PageWaitOptions = {}): Promise<void> {
    const { serverMs = defaultWaitMs, call } = serverWait(options, 'waitTimeoutMs');
    if (call.timeoutMs === undefined) call.timeoutMs = serverMs + serverGraceMs;
    await this.invoke('wait', { ...condition, pageId: this.id, timeout: serverMs }, call);
  }

  evaluate<F extends PageFunction>(fn: F, args?: Parameters<F>, options?: CallOptions): Promise<Jsonified<Awaited<ReturnType<F>>>>;
  evaluate(fn: string, args?: unknown[], options?: CallOptions): Promise<JsonValue>;
  async evaluate(fn: string | PageFunction, args: unknown[] = [], options?: CallOptions): Promise<unknown> {
    return this.invoke('eval', { pageId: this.id, code: functionSource(fn, 'page.evaluate'), function: true, arguments: args }, options);
  }

  async evaluateRaw(js: string, options?: CallOptions): Promise<JsonValue> {
    return await this.invoke('eval', { pageId: this.id, code: js, raw: true, json: true }, options) as JsonValue;
  }

  execute<F extends PageFunction>(fn: F, args?: Parameters<F>, options?: CallOptions): Promise<void>;
  execute(fn: string, args?: unknown[], options?: CallOptions): Promise<void>;
  async execute(fn: string | PageFunction, args: unknown[] = [], options?: CallOptions): Promise<void> {
    await this.invoke('exec', { pageId: this.id, code: functionSource(fn, 'page.execute'), function: true, arguments: args }, options);
  }

  async executeRaw(js: string, options?: CallOptions): Promise<void> {
    await this.invoke('exec', { pageId: this.id, code: js, raw: true }, options);
  }

  async frames(options?: CallOptions): Promise<MethodResults['frames']> {
    return this.invoke('frames', { pageId: this.id }, options);
  }

  async clickShadow(
    selector: string,
    options: { frameId?: string } & CallOptions = {},
  ): Promise<ShadowClickResult> {
    const { frameId } = options;
    const { serverMs: resolveTimeoutMs, call: callOptions } = serverWait(options, 'resolveTimeoutMs');
    const click = await this.invoke('click_shadow', {
      pageId: this.id,
      selector,
      ...(frameId === undefined ? {} : { frame_id: frameId }),
      ...(resolveTimeoutMs === undefined ? {} : { timeout_ms: resolveTimeoutMs }),
    }, callOptions);
    return { frameId: click.frame_id, selector: click.selector, x: click.x, y: click.y };
  }

  async solveTurnstile(options: SolveTurnstileOptions = {}): Promise<TurnstileResult> {
    const solveMs = solveDeadline(options.timeoutMs ?? turnstileTimeout.default, 'timeoutMs');
    const { call } = serverWait(options, 'solveTimeoutMs');
    const solved = await this.invoke('captcha.turnstile', { pageId: this.id, timeout_ms: solveMs }, { ...call, timeoutMs: solveMs + serverGraceMs });
    return { clicks: solved.clicks, elapsedMs: solved.elapsed_ms };
  }

  async solveCaptcha(options: SolveCaptchaOptions): Promise<CaptchaInjection> {
    const {
      apiKey, websiteUrl, websiteKey, captchaMode = 'anti_captcha_proxyless', captchaType = 'recaptcha_v2_enterprise',
      enterprisePayload, apiDomain, callback, ...localOptions
    } = options;
    const params: MethodParams['page.solve_captcha'] = { pageId: this.id, apiKey, captchaMode, captchaType, websiteURL: websiteUrl, websiteKey };
    if (enterprisePayload !== undefined) params.enterprisePayload = enterprisePayload;
    if (apiDomain !== undefined) params.apiDomain = apiDomain;
    if (callback !== undefined) params.callback = callback;
    const { injection } = await this.invoke('page.solve_captcha', params, callOptions(localOptions));
    const result: CaptchaInjection = {
      kind: injection.kind, updatedCount: injection.updated_count, created: injection.created, callbacks: injection.callbacks, errors: injection.errors,
    };
    if (injection.solverUserAgent != null) result.solverUserAgent = injection.solverUserAgent;
    return result;
  }

  async captureState(options?: CallOptions): Promise<BrowserState> {
    return (await this.invoke('page.capture_state', { pageId: this.id }, options)).state;
  }

  async restoreState(state: BrowserState, options?: CallOptions): Promise<void> {
    await this.invoke('page.restore_state', { pageId: this.id, state }, options);
  }

  async fetch(url: string, fetchOptions: FetchOptions = {}, options?: CallOptions): Promise<FetchResult> {
    const response = await this.invoke('fetch', fetchParams(this.id, url, fetchOptions, maximumFetchBytes), options) as BoundedFetchResult;
    if (response.truncated || response.bodyOmitted === 'binary') {
      throw new EokaError('FetchBodyUnavailable', `The response body ${response.truncated ? `exceeds ${maximumFetchBytes} bytes` : 'is binary'}; use fetchBounded to inspect it.`, { requestState: 'acknowledged', data: response });
    }
    const { url: finalUrl, status, headers, body } = response;
    return { url: finalUrl, status, ok: status >= 200 && status < 300, headers, body };
  }

  async fetchBounded(url: string, fetchOptions: BoundedFetchOptions = {}, options?: CallOptions): Promise<BoundedFetchResult> {
    return await this.invoke('fetch', fetchParams(this.id, url, fetchOptions, fetchOptions.maxBytes ?? defaultBoundedFetchBytes), options) as BoundedFetchResult;
  }

  async screenshot(options: ScreenshotOptions & CallOptions = {}): Promise<Buffer> {
    requireCaptureCapability(this.client, 'screenshot', 'screenshotOptions');
    const { signal, timeoutMs, operationId, ...capture } = options;
    const shot = await this.invoke('screenshot', { ...captureParams(this.id, capture), inline: true }, callOptions(options)) as { dataBase64: string };
    return Buffer.from(shot.dataBase64, 'base64');
  }

  async screenshotToFile(options: ScreenshotFileOptions): Promise<ScreenshotFile> {
    requireCaptureCapability(this.client, 'screenshot', 'screenshotFile');
    const { signal, timeoutMs, operationId, path, ...capture } = options;
    return await this.invoke('screenshot', { ...captureParams(this.id, capture), output: resolve(path) }, callOptions(options)) as ScreenshotFile;
  }

  async record(options: RecordOptions): Promise<Recording> {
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

  async setViewport(viewport: ViewportOptions, options?: CallOptions): Promise<void> {
    const { width, height, deviceScaleFactor = 1 } = viewport;
    await this.invoke('emulate', { pageId: this.id, width, height, dpr: deviceScaleFactor, desktop: true }, options);
  }

  async resetViewport(options?: CallOptions): Promise<void> {
    await this.invoke('emulate', { pageId: this.id, reset: true }, options);
  }

  observe(options: AgentObserveOptions = {}): Promise<AgentObservation> {
    const { maxControls, cursor, role, name } = options;
    const { serverMs, call: localOptions } = serverWait(options, 'observationTimeoutMs');
    const params: MethodParams['agent.observe'] = { pageId: this.id };
    if (cursor !== undefined) params.cursor = cursor;
    if (role !== undefined) params.role = role;
    if (name !== undefined) params.name = name;
    if (serverMs !== undefined) params.timeout_ms = serverMs;
    if (maxControls !== undefined) params.max_controls = maxControls;
    return this.invoke('agent.observe', params, localOptions);
  }

  async step(action: AgentAction, options: AgentStepOptions = {}): Promise<AgentStepResult> {
    const { operationId = randomUUID(), maxControls, actionTimeoutMs, expect, mode, destination } = options;
    try {
      const { serverMs, call } = serverWait(options, 'observationTimeoutMs');
      const params: MethodParams['agent.step'] = { pageId: this.id, action: withFillValue(action), operation_id: operationId };
      if (expect !== undefined) params.expect = expect;
      if (mode !== undefined) params.mode = mode;
      if (destination !== undefined) params.destination = destination;
      if (actionTimeoutMs !== undefined) params.action_timeout_ms = actionTimeoutMs;
      if (serverMs !== undefined) params.timeout_ms = serverMs;
      if (maxControls !== undefined) params.max_controls = maxControls;
      return await this.invoke('agent.step', params, { ...call, operationId });
    } catch (error) {
      throw operationFailure(error, operationId);
    }
  }

  /**
   * Turn the verified steps recorded in this browser session into eoka-runner
   * YAML. Typed values become `{{params}}` unless `inlineValues` is set.
   */
  saveScript(options: ScriptSaveOptions = {}): Promise<ScriptSaveResult> {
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
    const params: MethodParams['script.run'] = { pageId: this.id, yaml };
    if (values !== undefined) params.params = values;
    if (serverMs !== undefined) params.timeout_ms = serverMs;
    const result = await this.invoke('script.run', params, localOptions);
    if (result.status !== 'verified_complete') throw new ScriptRunError(result);
    return result;
  }

  showScript(options?: CallOptions): Promise<ScriptTrace> {
    return this.invoke('script.show', { pageId: this.id }, options);
  }

  async clearScript(options?: CallOptions): Promise<number> {
    return (await this.invoke('script.clear', { pageId: this.id }, options)).cleared;
  }

  async close(options?: CallOptions): Promise<void> {
    const closed = await this.invoke('browser.close_tab', { pageId: this.id }, options);
    if (closed.cleanupError != null) {
      throw new EokaError('CleanupFailed', `The tab closed but cleanup failed: ${closed.cleanupError}`, { requestState: 'acknowledged', data: closed });
    }
  }

  [Symbol.asyncDispose](): Promise<void> { return this.close(); }
}

traceCallSites(Page.prototype);
