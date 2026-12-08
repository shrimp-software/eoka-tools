import type {
  ActionOutcome,
  ActionReceipt as WireReceipt,
  DetailCode,
  DispatchState,
  OperationRecord as WireRecord,
  OperationState,
} from './generated/protocol.js';

export interface ErrorContext {
  readonly actionStatus?: 'not_attempted' | 'may_have_executed';
  readonly downloadId?: string;
  readonly operationId?: string;
  readonly phase?: string;
  readonly page?: unknown;
}

export interface ErrorDetail {
  readonly code: DetailCode;
  readonly message: string;
  readonly retryable?: boolean;
  readonly hint?: string;
  readonly context?: ErrorContext;
}

export interface Receipt {
  readonly action: string;
  readonly outcome: ActionOutcome;
  readonly dispatch: DispatchState;
  readonly verification?: string;
  readonly effect?: string;
  readonly alreadySatisfied: boolean;
  readonly preparationMayHaveExecuted: boolean;
  readonly cleanupPending: boolean;
  readonly targetId: string;
  readonly destinationTargetId?: string;
  readonly downloadGuid?: string;
  readonly startedAtMs: number;
  readonly finishedAtMs: number;
  readonly elapsedMs: number;
}

export interface OperationRecord {
  readonly id: string;
  readonly runtimeId: string;
  readonly targetId: string;
  readonly action: string;
  readonly state: OperationState;
  readonly outcome: ActionOutcome;
  readonly dispatchIntent: boolean;
  readonly preparationIntent: boolean;
  readonly receipt?: Receipt;
  readonly error?: ErrorDetail;
  readonly errorCode?: DetailCode;
  readonly startedAtMs: number;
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
