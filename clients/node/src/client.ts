import type { MethodName, MethodParams, MethodResults } from './generated/protocol.js';

export interface CallOptions {
  signal?: AbortSignal;
  timeoutMs?: number;
  operationId?: string;
}

export interface InvokeClient {
  invoke<M extends MethodName>(method: M, params: MethodParams[M], options?: CallOptions): Promise<MethodResults[M]>;
  supports?(method: string): boolean;
  hasCapability?(name: string): boolean;
}

export function callOptions(options: CallOptions): CallOptions {
  const picked: CallOptions = {};
  if (options.signal !== undefined) picked.signal = options.signal;
  if (options.timeoutMs !== undefined) picked.timeoutMs = options.timeoutMs;
  if (options.operationId !== undefined) picked.operationId = options.operationId;
  return picked;
}
