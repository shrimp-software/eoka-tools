import { traceCallSites } from './call-site.js';
import type { CallOptions, InvokeClient } from './client.js';
import { serverWait } from './duration.js';
import { EokaError, inheritedDetails, type ErrorDetails } from './errors.js';
import type { MethodParams } from './generated/protocol.js';
import { toOperationRecord, type OperationRecord } from './records.js';

export type WaitOptions = CallOptions;

export class OperationError extends EokaError {
  readonly record: OperationRecord | undefined;

  constructor(code: string, message: string, operationId: string, record?: OperationRecord, details: ErrorDetails = {}) {
    const errorDetails: ErrorDetails = { ...details, operationId };
    if (details.receipt === undefined && record?.receipt != null) errorDetails.receipt = record.receipt;
    super(code, message, errorDetails);
    this.record = record;
  }
}

export function operationFailure(error: unknown, id: string, record?: OperationRecord): OperationError {
  if (error instanceof OperationError && error.operationId === id) return error;
  return new OperationError(
    error instanceof EokaError ? error.class : 'Operation',
    error instanceof Error ? error.message : String(error),
    id,
    record,
    inheritedDetails(error),
  );
}

export class Operation {
  readonly id: string;
  private readonly client: InvokeClient;
  private latest: OperationRecord | undefined;

  constructor(client: InvokeClient, id: string, record?: OperationRecord) {
    this.client = client;
    this.id = id;
    this.latest = record;
  }

  get record(): OperationRecord | undefined {
    return this.latest;
  }

  get(options?: CallOptions): Promise<OperationRecord> {
    return this.refresh('operations.get', { id: this.id }, { ...options, operationId: this.id });
  }

  async wait(options: WaitOptions = {}): Promise<OperationRecord> {
    const { serverMs, call } = serverWait(options, 'waitTimeoutMs');
    const params: MethodParams['operations.wait'] = { id: this.id };
    if (serverMs !== undefined) params.timeout_ms = serverMs;
    return this.refresh('operations.wait', params, { ...call, operationId: this.id });
  }

  cancel(options?: CallOptions): Promise<OperationRecord> {
    return this.refresh('operations.cancel', { id: this.id }, { ...options, operationId: this.id });
  }

  private async refresh<M extends 'operations.get' | 'operations.wait' | 'operations.cancel'>(method: M, params: MethodParams[M], options: CallOptions): Promise<OperationRecord> {
    try {
      const record = toOperationRecord(await this.client.invoke(method, params, options));
      this.latest = record;
      return record;
    } catch (error) {
      throw operationFailure(error, this.id, this.latest);
    }
  }
}

traceCallSites(Operation.prototype);
