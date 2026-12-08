import type { DetailCode, ErrorCode, MethodScriptRunResult, PageBlocker, ServerError } from './generated/protocol.js';
import { detailCodes } from './generated/codes.js';
import { pageBlocker, withNodeNextStep } from './page-blockers.js';
import { toReceipt, type Receipt } from './records.js';

export type RequestState = 'not_sent' | 'may_have_been_sent' | 'acknowledged';

export type ClientErrorCode =
  | 'Aborted' | 'BrowserNotInstalled' | 'CleanupFailed' | 'CleanupUncertain' | 'Closed' | 'Configuration'
  | 'DeadlineExceeded' | 'EOF' | 'FetchBodyUnavailable' | 'ForcedKill' | 'InstallationAborted' | 'InstallationFailed'
  | 'InstallationTimeout' | 'IntegrityMismatch' | 'Operation' | 'OperationRunning' | 'PendingLimit' | 'Process'
  | 'ProcessExit' | 'Protocol' | 'ReleaseNotPrepared' | 'RequestIdExhausted' | 'RuntimeCleanup' | 'RuntimeCleanupUncertain'
  | 'ServerPackageMismatch' | 'ServerPackageMissing' | 'ShutdownTimeout' | 'ShutdownWrite' | 'Spawn' | 'StartupCleanup'
  | 'ScriptStepFailed' | 'Stream' | 'Terminate' | 'UnsupportedCapability' | 'UnsupportedMethod' | 'UnsupportedPlatform' | 'Write';

export type ErrorClass = ErrorCode | ClientErrorCode;

export type EokaErrorCode = ErrorClass | DetailCode;

export interface ErrorDetails {
  requestId?: number | undefined;
  operationId?: string | undefined;
  requestState?: RequestState | undefined;
  receipt?: Receipt | undefined;
  blocker?: PageBlocker | undefined;
  data?: unknown;
  stderr?: string | undefined;
  detailCode?: DetailCode | undefined;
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

export class EokaError extends Error {
  readonly code: EokaErrorCode;
  readonly class: ErrorClass;
  readonly requestId?: number | undefined;
  readonly operationId?: string | undefined;
  readonly requestState?: RequestState | undefined;
  readonly receipt?: Receipt | undefined;
  readonly blocker?: PageBlocker | undefined;
  readonly data?: unknown;
  stderr?: string | undefined;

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

  get hint(): string | undefined {
    return Object.hasOwn(detailCodes, this.code) ? detailCodes[this.code as DetailCode].hint : undefined;
  }
}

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

export class EokaAggregateError extends EokaError {
  readonly errors: unknown[];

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

export class ConfigurationError extends EokaError {
  constructor(message: string, details: ErrorDetails = {}) {
    super('Configuration', message, details);
  }
}

export class TransportError extends EokaError {}

export class ProtocolError extends EokaError {
  constructor(message: string, details: ErrorDetails = {}) {
    super('Protocol', message, details);
  }
}

export class ServerOperationError extends EokaError {
  readonly wireError: ServerError;

  constructor(wireError: ServerError, details: ErrorDetails = {}) {
    super(wireError.code, withNodeNextStep(wireError.message, [wireError.code, wireError.data?.detail?.code], wireError.data), {
      ...details,
      data: wireError.data,
      operationId: wireError.data?.operation_id ?? details.operationId,
      receipt: wireError.data?.receipt != null ? toReceipt(wireError.data.receipt) : details.receipt,
    });
    this.wireError = wireError;
  }
}

export class ScriptRunError extends EokaError {
  readonly result: MethodScriptRunResult;

  constructor(result: MethodScriptRunResult) {
    const failed = result.failed_step;
    const reason = failed?.error?.message ?? `the run ended ${result.status}`;
    const step = failed == null ? '' : ` at step ${failed.index} (${failed.action})`;
    const next = result.next == null ? '' : ` ${result.next}`;
    super('ScriptStepFailed', `Script ${JSON.stringify(result.name)} stopped${step} after ${result.completed} of ${result.total} steps: ${reason}.${next}`, {
      requestState: 'acknowledged',
      operationId: failed?.operation_id ?? undefined,
      detailCode: failed?.error?.code as DetailCode | undefined,
      data: result,
    });
    this.result = result;
  }
}
