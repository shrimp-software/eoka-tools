import type {
  MethodScriptRunResult as WireRunResult,
  MethodScriptShowResult as WireTrace,
  AgentObservation as WireObservation,
  AgentStepResult as WireStepResult,
  ActionOutcome,
  ActionReceipt as WireReceipt,
  DetailCode,
  DispatchState,
  OperationRecord as WireRecord,
  OperationState,
  BrowserState as WireBrowserState,
} from './generated/protocol.js';
import { ConfigurationError } from './errors.js';

/** Where an operation failed: its phase, page and whether the action may have run. */
export interface ErrorContext {
  /** Whether the action may have run. */
  readonly actionStatus?: 'not_attempted' | 'may_have_executed';
  /** The download involved. */
  readonly downloadId?: string;
  /** The operation involved. */
  readonly operationId?: string;
  /** The phase that failed. */
  readonly phase?: string;
  /** The page as it stood. */
  readonly page?: unknown;
}

/** Why an operation failed: the reason code, the server's message and recovery advice. */
export interface ErrorDetail {
  /** The reason code. */
  readonly code: DetailCode;
  /** The server's message. */
  readonly message: string;
  /** Whether the same call may succeed if sent again. */
  readonly retryable?: boolean;
  /** Recovery advice. */
  readonly hint?: string;
  /** Where it failed. */
  readonly context?: ErrorContext;
}

/** Evidence about a verified action. It never holds submitted values or page text. */
export interface Receipt {
  /** The action kind, such as `"click"`. */
  readonly action: string;
  /** Whether completion is proven, uncertain or never dispatched. */
  readonly outcome: ActionOutcome;
  /** Whether the primary input was sent. */
  readonly dispatch: DispatchState;
  /** The check that proved completion, when one did. */
  readonly verification?: string;
  /** What a click without an expectation was seen to do. */
  readonly effect?: string;
  /** The expectation held before any input. */
  readonly alreadySatisfied: boolean;
  /** Scrolling or focusing may have run. */
  readonly preparationMayHaveExecuted: boolean;
  /** Held keys or buttons were still being released when it returned. */
  readonly cleanupPending: boolean;
  /** The tab the action ran in. */
  readonly targetId: string;
  /** The tab that satisfied the expectation, when it was another. */
  readonly destinationTargetId?: string;
  /** The download the action started. */
  readonly downloadGuid?: string;
  /** Unix time the action was admitted, in milliseconds. */
  readonly startedAtMs: number;
  /** Unix time the receipt was made, in milliseconds. */
  readonly finishedAtMs: number;
  /** How long the action took. */
  readonly elapsedMs: number;
}

/** The server's durable record of one action, kept so a caller can recover it by ID. */
export interface OperationRecord {
  /** The operation ID. */
  readonly id: string;
  /** The server runtime that ran it. */
  readonly runtimeId: string;
  /** The tab it ran in. */
  readonly targetId: string;
  /** The action kind. */
  readonly action: string;
  /** `running`, `finished`, `interrupted` or `expired`. */
  readonly state: OperationState;
  /** Whether completion is proven, uncertain or never dispatched. */
  readonly outcome: ActionOutcome;
  /** Input may have been sent. */
  readonly dispatchIntent: boolean;
  /** Preparation such as scrolling may have run. */
  readonly preparationIntent: boolean;
  /** The receipt, once the action ended. */
  readonly receipt?: Receipt;
  /** Why it failed, when it did. */
  readonly error?: ErrorDetail;
  /** The failure's reason code. */
  readonly errorCode?: DetailCode;
  /** Unix time it was admitted, in milliseconds. */
  readonly startedAtMs: number;
  /** Unix time it ended, in milliseconds. */
  readonly finishedAtMs?: number;
}

function set<T extends object, K extends string, V>(target: T, key: K, value: V | null | undefined): void {
  if (value !== null && value !== undefined) (target as Record<string, unknown>)[key] = value;
}

export function toReceipt(wire: WireReceipt): Receipt {
  const receipt = {
    action: wire.action,
    outcome: wire.outcome,
    dispatch: wire.dispatch,
    alreadySatisfied: wire.already_satisfied,
    preparationMayHaveExecuted: wire.preparation_may_have_executed,
    cleanupPending: wire.cleanup_pending,
    targetId: wire.target_id,
    startedAtMs: wire.started_at_ms,
    finishedAtMs: wire.finished_at_ms,
    elapsedMs: wire.elapsed_ms,
  };
  set(receipt, 'verification', wire.verification);
  set(receipt, 'effect', wire.effect);
  set(receipt, 'destinationTargetId', wire.destination_target_id);
  set(receipt, 'downloadGuid', wire.download_guid);
  return receipt;
}

export function toErrorDetail(wire: { code: string; message: string; retryable?: boolean | null; hint?: string | null; context?: { action_status?: 'not_attempted' | 'may_have_executed' | null; download_id?: string | null; operation_id?: string | null; phase?: string | null; page?: unknown } | null }): ErrorDetail {
  const detail = { code: wire.code as DetailCode, message: wire.message };
  set(detail, 'retryable', wire.retryable);
  set(detail, 'hint', wire.hint);
  if (wire.context != null) {
    const context = {};
    set(context, 'actionStatus', wire.context.action_status);
    set(context, 'downloadId', wire.context.download_id);
    set(context, 'operationId', wire.context.operation_id);
    set(context, 'phase', wire.context.phase);
    set(context, 'page', wire.context.page);
    set(detail, 'context', context);
  }
  return detail;
}

export function toOperationRecord(wire: WireRecord): OperationRecord {
  const record = {
    id: wire.id,
    runtimeId: wire.runtime_id,
    targetId: wire.target_id,
    action: wire.action,
    state: wire.state,
    outcome: wire.outcome,
    dispatchIntent: wire.dispatch_intent,
    preparationIntent: wire.preparation_intent,
    startedAtMs: wire.started_at_ms,
  };
  if (wire.receipt != null) set(record, 'receipt', toReceipt(wire.receipt));
  if (wire.error != null) set(record, 'error', toErrorDetail(wire.error));
  set(record, 'errorCode', wire.error_code);
  set(record, 'finishedAtMs', wire.finished_at_ms);
  return record;
}

/** Where an agent step or script run ended. */
export type StepStatus = 'running' | 'verified_complete' | 'not_dispatched' | 'outcome_unknown';

/** One interactive control in an observation. `target` is a one-line locator for `step`. */
export interface AgentControl {
  /** The control's ref (`@eN`): pass it to `step` or as the target of any page action, until the page navigates. */
  readonly target: string;
  /** Its ARIA role. */
  readonly role: string;
  /** Its accessible name. */
  readonly name: string;
  /** Whether it has focus. */
  readonly focused: boolean;
  /** Whether it accepts text. */
  readonly editable: boolean;
  /** Whether it is read-only. */
  readonly readonly: boolean;
  /** Whether it is required. */
  readonly required: boolean;
  /** Whether it fails validation. */
  readonly invalid: boolean;
  /** Whether it is disabled. */
  readonly disabled: boolean;
  /** Its checked state, for checkboxes, radios and switches. */
  readonly checked?: boolean;
  /** Its expanded state, for disclosures and menus. */
  readonly expanded?: boolean;
  /** Its validation message, when invalid. */
  readonly validationMessage?: string;
  /** Its current value, for text fields, selects and sliders that have one. A password shows one bullet per character. */
  readonly value?: string;
  /** The option labels of a native select, in order. */
  readonly options?: readonly string[];
  /** The frame it is in, when not the main frame. */
  readonly frame?: string;
}

/** A frame's text summary inside an observation. */
export interface AgentFrame {
  /** The frame URL. */
  readonly url: string;
  /** The frame title. */
  readonly title: string;
  /** Its headings. */
  readonly headings: readonly string[];
  /** Status and alert messages. */
  readonly messages: readonly string[];
  /** The start of its visible text. */
  readonly textExcerpt: string;
  /** Whether the summary was cut short. */
  readonly truncated: boolean;
}

/** The observed page's summary. */
export interface AgentPage extends AgentFrame {
  /** The tab ID. */
  readonly tabId: string;
  /** `document.readyState`. */
  readonly readyState: string;
  /** Child frame summaries. */
  readonly frames?: readonly AgentFrame[];
}

/** An open tab in an observation. */
export interface AgentTab {
  /** The tab ID. */
  readonly id: string;
  /** Whether it is the observed tab. */
  readonly selected: boolean;
  /** Its title. */
  readonly title: string;
  /** Its URL. */
  readonly url: string;
}

/** A compact, paged snapshot of a page's controls and tabs. */
export interface AgentObservation {
  /** The observation ID. */
  readonly observationId: string;
  /** The observed tab. */
  readonly tabId: string;
  /** The page summary. */
  readonly page?: AgentPage;
  /** The controls on this page of results. */
  readonly controls: readonly AgentControl[];
  /** Every control matching the filters. */
  readonly totalControls: number;
  /** Pass to `observe({ cursor })` for the next page of controls. */
  readonly nextCursor?: string;
  /** Open tabs. */
  readonly tabs: readonly AgentTab[];
  /** Whether anything was cut short. */
  readonly truncated: boolean;
  /** Warnings about the snapshot. */
  readonly warnings: readonly string[];
}

/** The action's record or error and the observation after it. */
export interface AgentStepResult {
  /** The operation ID. */
  readonly operationId: string;
  /** The operation's state. */
  readonly status: StepStatus;
  /** The operation's record. */
  readonly operation?: OperationRecord;
  /** Why the action failed. */
  readonly operationError?: ErrorDetail;
  /** The page after the action. */
  readonly observation?: AgentObservation;
  /** What changed since the previous observation of the same document; absent after a navigation, so read `observation`. */
  readonly changes?: AgentChanges;
  /** Why the observation failed. */
  readonly observationError?: string;
}

/** A step that ran on one of its recorded fallback targets because the page changed. */
export interface ScriptRetarget {
  /** Its step number, counting the starting navigation as 1. */
  readonly step: number;
  /** The recorded target, which matched nothing. */
  readonly recorded: string;
  /** The fallback target it ran on. */
  readonly used: string;
}

/** What a step changed on the same document, compared with the previous observation of its tab. */
export interface AgentChanges {
  /** The new URL, when it changed. */
  readonly url?: string;
  /** The new title, when it changed. */
  readonly title?: string;
  /** Headings that appeared. */
  readonly headings: readonly string[];
  /** Status and alert messages that appeared. */
  readonly messages: readonly string[];
  /** Page text that appeared or changed, without the unchanged text around it. */
  readonly text?: string;
  /** Controls that appeared. */
  readonly added: readonly AgentControl[];
  /** Controls whose state or name changed, as they are now. */
  readonly changed: readonly AgentControl[];
  /** Targets of controls that are gone. */
  readonly removed: readonly string[];
  /** The new control count, when it changed. */
  readonly totalControls?: number;
  /** The open tabs, when they changed. */
  readonly tabs?: readonly AgentTab[];
}

/** A frame of the page. */
export interface FrameInfo {
  /** The frame ID, for locators' `frameId`. */
  readonly id: string;
  /** The frame URL. */
  readonly url: string;
  /** The frame's name attribute. */
  readonly name?: string;
}

/** An open tab. */
export interface TabInfo {
  /** The tab ID. */
  readonly id: string;
  /** Its title. */
  readonly title: string;
  /** Its URL. */
  readonly url: string;
  /** Whether the tab has not answered since this connection found it (a busy script, an open dialog, a crash). Using it waits for it, then fails with `PageUnresponsive`. A tab that freezes later is not marked. */
  readonly unresponsive: boolean;
}

type WireFrame = { url: string; title: string; headings: string[]; messages: string[]; text_excerpt: string; truncated: boolean };

function toFrame(wire: WireFrame): AgentFrame {
  return { url: wire.url, title: wire.title, headings: wire.headings, messages: wire.messages, textExcerpt: wire.text_excerpt, truncated: wire.truncated };
}

type WireControl = WireObservation['controls'][number];
type WireTab = WireObservation['tabs'][number];

function toControl(control: WireControl): AgentControl {
  const result = {
    target: control.target, role: control.role, name: control.name, focused: control.focused ?? false, editable: control.editable ?? false,
    readonly: control.readonly ?? false, required: control.required ?? false, invalid: control.invalid ?? false, disabled: control.disabled ?? false,
  };
  set(result, 'checked', control.checked);
  set(result, 'expanded', control.expanded);
  set(result, 'validationMessage', control.validation_message);
  set(result, 'value', control.value);
  set(result, 'options', control.options);
  set(result, 'frame', control.frame);
  return result;
}

function toTab(tab: WireTab): AgentTab {
  return { id: tab.id, selected: tab.selected, title: tab.title, url: tab.url };
}

function toChanges(wire: NonNullable<WireStepResult['changes']>): AgentChanges {
  const changes = {
    headings: wire.headings ?? [],
    messages: wire.messages ?? [],
    added: (wire.added ?? []).map(toControl),
    changed: (wire.changed ?? []).map(toControl),
    removed: wire.removed ?? [],
  };
  set(changes, 'url', wire.url);
  set(changes, 'title', wire.title);
  set(changes, 'text', wire.text);
  set(changes, 'totalControls', wire.total_controls);
  if (wire.tabs != null) set(changes, 'tabs', wire.tabs.map(toTab));
  return changes;
}

export function toObservation(wire: WireObservation): AgentObservation {
  const observation = {
    observationId: wire.observation_id,
    tabId: wire.tab_id,
    controls: wire.controls.map(toControl),
    totalControls: wire.total_controls,
    tabs: wire.tabs.map(toTab),
    truncated: wire.truncated ?? false,
    warnings: wire.warnings ?? [],
  };
  if (wire.page != null) {
    const page = { ...toFrame(wire.page), tabId: wire.page.tab_id, readyState: wire.page.ready_state };
    if (wire.page.frames !== undefined) set(page, 'frames', wire.page.frames.map(toFrame));
    set(observation, 'page', page);
  }
  set(observation, 'nextCursor', wire.next_cursor);
  return observation;
}

export function toStepResult(wire: WireStepResult): AgentStepResult {
  const result = { operationId: wire.operation_id, status: wire.status };
  if (wire.operation != null) set(result, 'operation', toOperationRecord(wire.operation as WireRecord));
  if (wire.operation_error != null) set(result, 'operationError', toErrorDetail(wire.operation_error));
  if (wire.observation != null) set(result, 'observation', toObservation(wire.observation as WireObservation));
  if (wire.changes != null) set(result, 'changes', toChanges(wire.changes));
  set(result, 'observationError', wire.observation_error);
  return result;
}

/** One step of a saved script, as a run reports it. */
export interface ScriptStepSummary {
  /** Its position, from 0. */
  readonly index: number;
  /** The action kind. */
  readonly action: string;
  /** The one-line locator it targets. */
  readonly locator?: string;
  /** The frame it runs in. */
  readonly frame?: string;
  /** The URL it navigates to. */
  readonly url?: string;
  /** A short description. */
  readonly detail?: string;
}

/** The step a script run stopped at. */
export interface ScriptFailedStep extends ScriptStepSummary {
  /** Its operation's state. */
  readonly status: StepStatus;
  /** Its operation ID. */
  readonly operationId?: string;
  /** Why it failed. */
  readonly error?: ErrorDetail;
  /** What the step returned, when anything. */
  readonly result?: unknown;
}

/** How a script run ended: steps completed, the failed step if any, and the way on. */
export interface ScriptRunResult {
  /** The script name. */
  readonly name: string;
  /** `verified_complete` when every step verified. */
  readonly status: StepStatus;
  /** Steps that verified. */
  readonly completed: number;
  /** Steps in the script. */
  readonly total: number;
  /** Every step. */
  readonly steps: readonly ScriptStepSummary[];
  /** Steps not run. */
  readonly remaining: readonly ScriptStepSummary[];
  /** The step it stopped at. */
  readonly failedStep?: ScriptFailedStep;
  /** Advice on how to continue. */
  readonly next?: string;
  /** The page after the run. */
  readonly observation?: AgentObservation;
  /** Why the observation failed. */
  readonly observationError?: string;
  /** Steps whose recorded target matched nothing and that ran on a fallback target: update the script. */
  readonly retargeted?: readonly ScriptRetarget[];
}

/** One verified step recorded in this browser session. */
export interface ScriptTraceStep {
  /** Its position, from 0. */
  readonly index: number;
  /** `goto` or `perform`. */
  readonly step: 'goto' | 'perform';
  /** The CLI command it came from. */
  readonly command: string;
  /** The URL a `goto` loads. */
  readonly url?: string;
  /** The action a `perform` ran, in wire form. */
  readonly action?: unknown;
  /** Its action options, in wire form. */
  readonly options?: unknown;
  /** The iframe it acted in. */
  readonly frame?: {
    /** The iframe's URL. */
    readonly url?: string;
    /** The iframe's name attribute. */
    readonly name?: string;
    /** The iframe's position among its siblings. */
    readonly index?: number;
  };
  /** The page URL when it ran. */
  readonly pageUrl?: string;
  /** Why replay may not be stable. */
  readonly unstable?: string;
  /** Whether it ran without an expectation. */
  readonly unverified?: boolean;
}

/** The verified steps recorded in this browser session. */
export interface ScriptTrace {
  /** The steps, oldest first. */
  readonly steps: readonly ScriptTraceStep[];
  /** Steps dropped because the trace was full. */
  readonly dropped: number;
}

type WireStep = WireRunResult['steps'][number];

function toStepSummary(wire: WireStep): ScriptStepSummary {
  const step = { index: wire.index, action: wire.action };
  set(step, 'locator', wire.locator);
  set(step, 'frame', wire.frame);
  set(step, 'url', wire.url);
  set(step, 'detail', wire.detail);
  return step;
}

export function toRunResult(wire: WireRunResult): ScriptRunResult {
  const result = {
    name: wire.name, status: wire.status, completed: wire.completed, total: wire.total,
    steps: wire.steps.map(toStepSummary), remaining: wire.remaining.map(toStepSummary),
  };
  if (wire.failed_step != null) {
    const failed = { ...toStepSummary(wire.failed_step), status: wire.failed_step.status };
    set(failed, 'operationId', wire.failed_step.operation_id);
    if (wire.failed_step.error != null) set(failed, 'error', toErrorDetail(wire.failed_step.error));
    set(failed, 'result', wire.failed_step.result);
    set(result, 'failedStep', failed);
  }
  set(result, 'next', wire.next);
  if (wire.observation != null) set(result, 'observation', toObservation(wire.observation as WireObservation));
  set(result, 'observationError', wire.observation_error);
  if (wire.retargeted != null && wire.retargeted.length > 0) set(result, 'retargeted', wire.retargeted);
  return result;
}

export function toTrace(wire: WireTrace): ScriptTrace {
  return {
    dropped: wire.dropped,
    steps: wire.steps.map((raw) => {
      const step = { index: raw.index, step: raw.step, command: raw.command };
      if (raw.step === 'goto') set(step, 'url', raw.url);
      else {
        set(step, 'action', raw.action);
        set(step, 'options', raw.options);
        if (raw.frame != null) {
          const frame = {};
          set(frame, 'url', raw.frame.url);
          set(frame, 'name', raw.frame.name);
          set(frame, 'index', raw.frame.index);
          set(step, 'frame', frame);
        }
      }
      set(step, 'pageUrl', raw.page_url);
      set(step, 'unstable', raw.unstable);
      set(step, 'unverified', raw.unverified);
      return step;
    }),
  };
}

/** A cookie's CHIPS partition. */
export interface CookiePartitionKey {
  /** The top-level site the cookie is partitioned under. */
  readonly topLevelSite: string;
  /** Whether the cookie was set from a cross-site frame. */
  readonly hasCrossSiteAncestor?: boolean;
}

/** A cookie in a captured `BrowserState`. */
export interface SessionCookie {
  /** The cookie name. */
  readonly name: string;
  /** The cookie value. */
  readonly value: string;
  /** Its domain. */
  readonly domain: string;
  /** Its path. */
  readonly path: string;
  /** Expiry in seconds since the epoch; absent for a session cookie. */
  readonly expires?: number;
  /** Whether page scripts cannot read it. */
  readonly httpOnly: boolean;
  /** Whether it is sent only over HTTPS. */
  readonly secure: boolean;
  /** `Strict`, `Lax` or `None`, when set. */
  readonly sameSite?: string;
  /** Its CHIPS partition, for a partitioned cookie. */
  readonly partitionKey?: CookiePartitionKey;
}

/** Cookies and storage from `captureState`, for `restoreState`. Plain JSON, so it can be saved to a file. */
export interface BrowserState {
  /** The page URL when captured. */
  readonly url: string;
  /** The browser's user agent when captured. */
  readonly userAgent: string;
  /** Every cookie of the browser session. */
  readonly cookies: readonly SessionCookie[];
  /** The page origin's localStorage. */
  readonly localStorage?: Readonly<Record<string, string>>;
  /** The page origin's sessionStorage. */
  readonly sessionStorage?: Readonly<Record<string, string>>;
}

export function toBrowserState(wire: WireBrowserState): BrowserState {
  const state: { -readonly [K in keyof BrowserState]: BrowserState[K] } = {
    url: wire.url,
    userAgent: wire.userAgent,
    cookies: wire.cookies.map((cookie) => {
      const converted: { -readonly [K in keyof SessionCookie]: SessionCookie[K] } = {
        name: cookie.name, value: cookie.value, domain: cookie.domain, path: cookie.path, httpOnly: cookie.http_only, secure: cookie.secure,
      };
      if (cookie.expires != null) converted.expires = cookie.expires;
      if (cookie.same_site != null) converted.sameSite = cookie.same_site;
      if (cookie.partition_key != null) {
        converted.partitionKey = cookie.partition_key.has_cross_site_ancestor === undefined
          ? { topLevelSite: cookie.partition_key.top_level_site }
          : { topLevelSite: cookie.partition_key.top_level_site, hasCrossSiteAncestor: cookie.partition_key.has_cross_site_ancestor };
      }
      return converted;
    }),
  };
  if (wire.localStorage !== undefined) state.localStorage = wire.localStorage;
  if (wire.sessionStorage !== undefined) state.sessionStorage = wire.sessionStorage;
  return state;
}

export function toWireBrowserState(state: BrowserState): WireBrowserState {
  const wire: WireBrowserState = {
    url: state.url,
    userAgent: state.userAgent,
    cookies: state.cookies.map((cookie) => {
      if ('http_only' in cookie || 'same_site' in cookie || 'partition_key' in cookie) {
        throw new ConfigurationError('restoreState takes the camelCase state captureState returns (httpOnly, sameSite, partitionKey)', { requestState: 'not_sent' });
      }
      const converted: WireBrowserState['cookies'][number] = {
        name: cookie.name, value: cookie.value, domain: cookie.domain, path: cookie.path, http_only: cookie.httpOnly, secure: cookie.secure,
      };
      if (cookie.expires !== undefined) converted.expires = cookie.expires;
      if (cookie.sameSite !== undefined) converted.same_site = cookie.sameSite;
      if (cookie.partitionKey !== undefined) {
        converted.partition_key = { top_level_site: cookie.partitionKey.topLevelSite };
        if (cookie.partitionKey.hasCrossSiteAncestor !== undefined) converted.partition_key.has_cross_site_ancestor = cookie.partitionKey.hasCrossSiteAncestor;
      }
      return converted;
    }),
  };
  if (state.localStorage !== undefined) wire.localStorage = { ...state.localStorage };
  if (state.sessionStorage !== undefined) wire.sessionStorage = { ...state.sessionStorage };
  return wire;
}
