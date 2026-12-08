import { callOptionKeys, checkOptionKeys } from './options.js';
import { traceCallSites } from './call-site.js';
import type { CallOptions, InvokeClient } from './client.js';
import { serverWait } from './duration.js';
import { ConfigurationError, EokaError, inheritedDetails, type ErrorDetails } from './errors.js';
import type { MethodParams } from './generated/protocol.js';
import { toOperationRecord, type OperationRecord } from './records.js';

/** Options for `Browser.operations` and `Page.listOperations`. */
export interface OperationListOptions extends CallOptions {
  /** The most records to return. */
  limit?: number;
  /** Only operations started before this time (a `Date` or epoch milliseconds); pass the last record's `startedAtMs` to page back. */
  before?: Date | number;
}

export async function listOperations(client: InvokeClient, options: OperationListOptions): Promise<OperationRecord[]> {
  checkOptionKeys(options, ['limit', 'before', ...callOptionKeys], 'operations');
  const { limit, before, ...call } = options ?? {};
  const params: MethodParams['operations.list'] = {};
  if (limit !== undefined) {
    if (!Number.isInteger(limit) || limit < 1) throw new ConfigurationError('limit must be a positive integer', { requestState: 'not_sent' });
    params.limit = limit;
  }
  if (before !== undefined) {
    const ms = before instanceof Date ? before.getTime() : before;
    if (typeof ms !== 'number' || !Number.isFinite(ms) || ms < 0) throw new ConfigurationError('before must be a Date or epoch milliseconds', { requestState: 'not_sent' });
    params.before_ms = Math.floor(ms);
  }
  return (await client.invoke('operations.list', params, call)).map(toOperationRecord);
}

/** Options for `Operation.wait`. `timeoutMs` is how long the server waits; the SDK waits 10s longer. */
export type WaitOptions = CallOptions;

/** An action that did not verify. `record` is the operation's record when known and `requestState` says whether input may have reached the page. */
export class OperationError extends EokaError {
  /** The operation's record at the time of the failure. */
  readonly record: OperationRecord | undefined;

  /** The SDK raises these; build one only to fake a failure in tests. */
  constructor(code: string, message: string, operationId: string, record?: OperationRecord, details: ErrorDetails = {}) {
    const errorDetails: ErrorDetails = { ...details, operationId };
    if (details.receipt === undefined && record?.receipt != null) errorDetails.receipt = record.receipt;
    super(code, message, errorDetails);
    this.record = record;
  }

  /**
   * True when input may have reached the page and the outcome is unknown:
   * recover with `browser.operation(operationId).wait()` before retrying. It is
   * conservative, so a true value does not mean the action ran.
   */
  get uncertain(): boolean {
    if (this.requestState === 'not_sent') return false;
    const outcome = this.receipt?.outcome ?? this.record?.outcome;
    return outcome !== 'not_dispatched' && outcome !== 'verified_complete';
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

/** A server-side action, addressed by ID, that outlives the call that started it. */
export class Operation {
  /** The operation ID. */
  readonly id: string;
  private readonly client: InvokeClient;
  private latest: OperationRecord | undefined;

  /** Addresses an operation by ID. Applications get one from `page.perform` or `page.operation(id)`. */
  constructor(client: InvokeClient, id: string, record?: OperationRecord) {
    this.client = client;
    this.id = id;
    this.latest = record;
  }

  /** The latest record this handle has seen. */
  get record(): OperationRecord | undefined {
    return this.latest;
  }

  /** Reads the operation's current record. */
  get(options?: CallOptions): Promise<OperationRecord> {
    return this.refresh('operations.get', { id: this.id }, { ...options, operationId: this.id });
  }

  /** Waits for the operation to end (or `timeoutMs` to pass) and returns its record. */
  async wait(options: WaitOptions = {}): Promise<OperationRecord> {
    const { serverMs, call } = serverWait(options, 'waitTimeoutMs');
    checkOptionKeys(options, callOptionKeys, 'operation wait', this.id);
    const params: MethodParams['operations.wait'] = { id: this.id };
    if (serverMs !== undefined) params.timeout_ms = serverMs;
    return this.refresh('operations.wait', params, { ...call, operationId: this.id });
  }

  /** Asks the server to cancel the operation and returns its record, which may still be running. */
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
