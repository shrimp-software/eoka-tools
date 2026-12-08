import type { ActionReceipt, DetailCode, ErrorCode, MethodScriptRunResult, PageBlocker, ServerError } from './generated/protocol.js';
import { pageBlocker, withNodeNextStep } from './page-blockers.js';

export type RequestState = 'not_sent' | 'may_have_been_sent' | 'acknowledged';

export type ClientErrorCode =
  | 'Aborted' | 'BrowserNotInstalled' | 'CleanupFailed' | 'CleanupUncertain' | 'Closed' | 'Configuration'
  | 'DeadlineExceeded' | 'EOF' | 'FetchBodyUnavailable' | 'ForcedKill' | 'InstallationAborted' | 'InstallationFailed'
  | 'InstallationTimeout' | 'IntegrityMismatch' | 'Operation' | 'OperationRunning' | 'PendingLimit' | 'Process'
  | 'ProcessExit' | 'Protocol' | 'ReleaseNotPrepared' | 'RequestIdExhausted' | 'RuntimeCleanup' | 'RuntimeCleanupUncertain'
  | 'ServerPackageMismatch' | 'ServerPackageMissing' | 'ShutdownTimeout' | 'ShutdownWrite' | 'Spawn' | 'StartupCleanup'
  | 'Stream' | 'Terminate' | 'UnsupportedCapability' | 'UnsupportedMethod' | 'UnsupportedPlatform' | 'Write'
  | 'script_step_failed' | 'verified_complete';

export type EokaErrorCode = ErrorCode | DetailCode | ClientErrorCode;

export interface ErrorDetails {
  requestId?: number | undefined;
  operationId?: string | undefined;
  requestState?: RequestState | undefined;
  receipt?: ActionReceipt | undefined;
  blocker?: PageBlocker | undefined;
  data?: unknown;
  stderr?: string | undefined;
  cause?: unknown;
}

function detailCodeOf(data: unknown): DetailCode | undefined {
  if (data === null || typeof data !== 'object') return undefined;
  const detail = (data as { detail?: unknown }).detail;
  if (detail !== null && typeof detail === 'object' && typeof (detail as { code?: unknown }).code === 'string') return (detail as { code: DetailCode }).code;
  const code = (data as { code?: unknown }).code;
  return typeof code === 'string' && /^[a-z][a-z0-9_]*$/.test(code) ? code as DetailCode : undefined;
}

export class EokaError extends Error {
  readonly code: EokaErrorCode;
  readonly detailCode: DetailCode | undefined;
  requestId?: number | undefined;
  operationId?: string | undefined;
  requestState?: RequestState | undefined;
  receipt?: ActionReceipt | undefined;
  blocker?: PageBlocker | undefined;
  data?: unknown;
  stderr?: string | undefined;

  constructor(code: string, message: string, details: ErrorDetails = {}) {
    super(message, { cause: details.cause });
    this.name = new.target.name;
    this.code = code as EokaErrorCode;
    this.detailCode = detailCodeOf(details.data) ?? (/^[a-z][a-z0-9_]*$/.test(code) ? code as DetailCode : undefined);
    this.requestId = details.requestId;
    this.operationId = details.operationId;
    this.requestState = details.requestState;
    this.receipt = details.receipt;
    this.blocker = details.blocker ?? pageBlocker(details.data);
    this.data = details.data;
    this.stderr = details.stderr;
  }
}

export function isEokaError(error: unknown, code?: EokaErrorCode): error is EokaError {
  return error instanceof EokaError && (code === undefined || error.code === code || error.detailCode === code || hasCauseCode(error.cause, code));
}

function hasCauseCode(cause: unknown, code: EokaErrorCode): boolean {
  return cause instanceof EokaError && (cause.code === code || cause.detailCode === code);
}

export function inheritedDetails(error: unknown): ErrorDetails {
  const details: ErrorDetails = { cause: error };
  if (error instanceof EokaError) {
    if (error.requestId !== undefined) details.requestId = error.requestId;
    if (error.requestState !== undefined) details.requestState = error.requestState;
    if (error.receipt !== undefined) details.receipt = error.receipt;
    if (error.data !== undefined) details.data = error.data;
    if (error.stderr !== undefined) details.stderr = error.stderr;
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
      receipt: wireError.data?.receipt ?? details.receipt,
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
    super(failed?.error?.code ?? 'script_step_failed', `Script ${JSON.stringify(result.name)} stopped${step} after ${result.completed} of ${result.total} steps: ${reason}.${next}`, {
      requestState: 'acknowledged',
      operationId: failed?.operation_id ?? undefined,
      data: result,
    });
    this.result = result;
  }
}
