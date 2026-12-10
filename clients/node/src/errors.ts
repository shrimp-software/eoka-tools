import type { DetailCode, ErrorCode, PageBlocker, ServerError } from './generated/protocol.js';
import { detailCodes } from './generated/codes.js';
import { pageBlocker, withNodeNextStep } from './page-blockers.js';
import { toReceipt, type Receipt, type ScriptRunResult } from './records.js';

/** Whether a request may have reached the server: `not_sent`, `may_have_been_sent` or `acknowledged`. */
export type RequestState = 'not_sent' | 'may_have_been_sent' | 'acknowledged';

/** The SDK's own error classes. */
export type ClientErrorCode =
  | 'Aborted' | 'BrowserNotInstalled' | 'CleanupFailed' | 'CleanupUncertain' | 'Closed' | 'Configuration'
  | 'DeadlineExceeded' | 'EOF' | 'ForcedKill' | 'InstallationAborted' | 'InstallationFailed'
  | 'InstallationTimeout' | 'IntegrityMismatch' | 'Operation' | 'OperationRunning' | 'PendingLimit' | 'Process'
  | 'ProcessExit' | 'Protocol' | 'ReleaseNotPrepared' | 'RequestIdExhausted' | 'RuntimeCleanup' | 'RuntimeCleanupUncertain'
  | 'ServerPackageMismatch' | 'ServerPackageMissing' | 'ShutdownTimeout' | 'ShutdownWrite' | 'Spawn' | 'StartupCleanup'
  | 'ScriptStepFailed' | 'Stream' | 'Terminate' | 'UnsupportedCapability' | 'UnsupportedMethod' | 'UnsupportedPlatform' | 'Write';

/** The PascalCase kind of an error: a server error class or one of the SDK's. */
export type ErrorClass = ErrorCode | ClientErrorCode;

/** Anything `EokaError.code` or `class` can hold: an error class or a snake_case reason. */
export type EokaErrorCode = ErrorClass | DetailCode;

/** Evidence carried by an `EokaError`. */
export interface ErrorDetails {
  /** The protocol request ID, when a request was made. */
  requestId?: number | undefined;
  /** The operation ID, for recovery with `page.operation(id)`. */
  operationId?: string | undefined;
  /** Whether the request may have reached the server. */
  requestState?: RequestState | undefined;
  /** The action's receipt, when it got one. */
  receipt?: Receipt | undefined;
  /** The dialog or pending navigation in the way. */
  blocker?: PageBlocker | undefined;
  /** The server's error data, as sent. */
  data?: unknown;
  /** The tail of eoka-server's stderr, for process failures. */
  stderr?: string | undefined;
  /** The precise snake_case reason, when the class alone is too coarse. */
  detailCode?: EokaErrorCode | undefined;
  /** The underlying error. */
  cause?: unknown;
}

const snakeCase = /^[a-z][a-z0-9_]*$/;

function detailCodeOf(data: unknown): DetailCode | undefined {
  if (data === null || typeof data !== 'object') return undefined;
  const detail = (data as { detail?: unknown }).detail;
  if (detail !== null && typeof detail === 'object' && typeof (detail as { code?: unknown }).code === 'string') return (detail as { code: DetailCode }).code;
  const code = (data as { code?: unknown }).code;
  return typeof code === 'string' && snakeCase.test(code) ? code as DetailCode : undefined;
}

function classOf(code: string): ErrorClass {
  return Object.hasOwn(detailCodes, code) ? detailCodes[code as DetailCode].class : 'Operation';
}

/** The base of every SDK error. `class` is the kind of failure, `code` the precise reason, and `requestState` whether the request may have had an effect. */
export class EokaError extends Error {
  /** The precise snake_case reason when known, such as `dialog_open`; otherwise the class. */
  readonly code: EokaErrorCode;
  /** The PascalCase kind of failure, such as `DialogOpen` or `DeadlineExceeded`. */
  readonly class: ErrorClass;
  /** The protocol request ID. */
  readonly requestId?: number | undefined;
  /** The operation ID, for recovery with `page.operation(id)`. */
  readonly operationId?: string | undefined;
  /** Whether the request may have reached the server. */
  readonly requestState?: RequestState | undefined;
  /** The action's receipt, when it got one. */
  readonly receipt?: Receipt | undefined;
  /** The dialog or pending navigation in the way, when that caused the failure. */
  readonly blocker?: PageBlocker | undefined;
  /** The server's error data, as sent. */
  readonly data?: unknown;
  /** The tail of eoka-server's stderr, when the server failed to start or exited. */
  stderr?: string | undefined;

  /** The SDK raises these; build one only to fake a failure in tests. */
  constructor(code: string, message: string, details: ErrorDetails = {}) {
    super(message, { cause: details.cause });
    this.name = new.target.name;
    const snake = snakeCase.test(code);
    const detail = details.detailCode ?? detailCodeOf(details.data) ?? (snake ? code as DetailCode : undefined);
    this.class = snake ? classOf(code) : code as ErrorClass;
    this.code = detail ?? this.class;
    this.requestId = details.requestId;
    this.operationId = details.operationId;
    this.requestState = details.requestState;
    this.receipt = details.receipt;
    this.blocker = details.blocker ?? pageBlocker(details.data);
    this.data = details.data;
    this.stderr = details.stderr;
  }

  /** The protocol's recovery advice for `code`, when it has one. */
  get hint(): string | undefined {
    return Object.hasOwn(detailCodes, this.code) ? detailCodes[this.code as DetailCode].hint : undefined;
  }
}

/** Whether `error` is an `EokaError` and, with `code`, whether it or anything in its `cause` chain or aggregated errors has that code or class. */
export function isEokaError(error: unknown, code?: EokaErrorCode): error is EokaError {
  return error instanceof EokaError && (code === undefined || matchesCode(error, code, new Set()));
}

function matchesCode(error: unknown, code: EokaErrorCode, seen: Set<unknown>): boolean {
  if (error === null || typeof error !== 'object' || seen.has(error)) return false;
  seen.add(error);
  if (error instanceof EokaError && (error.code === code || error.class === code)) return true;
  if (error instanceof AggregateError && error.errors.some(inner => matchesCode(inner, code, seen))) return true;
  return error instanceof Error && matchesCode(error.cause, code, seen);
}

/** A failure whose cleanup also failed. `errors` lists the primary failure first; `cause` is that failure. */
export class EokaAggregateError extends EokaError {
  /** Every failure, primary first. */
  readonly errors: unknown[];

  /** The SDK raises these; build one only to fake a failure in tests. */
  constructor(errors: unknown[], message: string, details: ErrorDetails = {}) {
    super('CleanupFailed', message, { ...inheritedDetails(errors[0]), ...details, cause: errors[0] });
    this.errors = errors;
  }
}

export function inheritedDetails(error: unknown): ErrorDetails {
  const details: ErrorDetails = { cause: error };
  if (error instanceof EokaError) {
    if (error.requestId !== undefined) details.requestId = error.requestId;
    if (error.requestState !== undefined) details.requestState = error.requestState;
    if (error.receipt !== undefined) details.receipt = error.receipt;
    if (error.data !== undefined) details.data = error.data;
    if (error.stderr !== undefined) details.stderr = error.stderr;
    if (error.code !== error.class) details.detailCode = error.code as DetailCode;
  }
  return details;
}

/** Invalid options or arguments, refused before anything was sent. `requestState` is `not_sent` unless the details say otherwise. */
export class ConfigurationError extends EokaError {
  /** The SDK raises these; build one only to fake a failure in tests. */
  constructor(message: string, details: ErrorDetails = {}) {
    super('Configuration', message, { requestState: 'not_sent', ...details });
  }
}

/** The connection to eoka-server failed, timed out or was aborted. */
export class TransportError extends EokaError {}

/** eoka-server sent something that breaks the protocol. */
export class ProtocolError extends EokaError {
  /** The SDK raises these; build one only to fake a failure in tests. */
  constructor(message: string, details: ErrorDetails = {}) {
    super('Protocol', message, details);
  }
}

/** eoka-server refused or failed a request. `data` holds the server's error data as sent. */
export class ServerOperationError extends EokaError {
  /** The server's message, before the SDK added a next step. */
  readonly serverMessage: string;

  /** The SDK raises these from server replies; build one only to fake a server failure in tests. */
  constructor(serverError: { code: string; message: string; data?: unknown }, details: ErrorDetails = {}) {
    const wireError = serverError as ServerError;
    super(wireError.code, withNodeNextStep(wireError.message, [wireError.code, wireError.data?.detail?.code], wireError.data), {
      ...details,
      data: wireError.data,
      operationId: wireError.data?.operation_id ?? details.operationId,
      receipt: wireError.data?.receipt != null ? toReceipt(wireError.data.receipt) : details.receipt,
    });
    this.serverMessage = wireError.message;
  }
}

/** A script run that stopped early. `result` names the failed step, the steps left and a fresh observation. */
export class ScriptRunError extends EokaError {
  /** The run's result. */
  readonly result: ScriptRunResult;

  /** The SDK raises these; build one only to fake a failure in tests. */
  constructor(result: ScriptRunResult) {
    const failed = result.failedStep;
    const reason = failed?.error?.message ?? `the run ended ${result.status}`;
    const step = failed == null ? '' : ` at step ${failed.index} (${failed.action})`;
    const next = result.next == null ? '' : ` ${result.next}`;
    super('ScriptStepFailed', `Script ${JSON.stringify(result.name)} stopped${step} after ${result.completed} of ${result.total} steps: ${reason}.${next}`, {
      requestState: 'acknowledged',
      operationId: failed?.operationId,
      detailCode: failed?.error?.code as DetailCode | undefined,
      data: result,
    });
    this.result = result;
  }
}
