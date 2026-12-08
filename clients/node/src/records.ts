import type {
  ActionOutcome,
  ActionReceipt as WireReceipt,
  DetailCode,
  DispatchState,
  OperationRecord as WireRecord,
  OperationState,
} from './generated/protocol.js';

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
