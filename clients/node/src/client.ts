import type { MethodName, MethodParams, MethodResults } from './generated/protocol.js';

/** Options every call takes: an abort `signal`, a `timeoutMs` and an `operationId`. */
export interface CallOptions {
  /** Stops waiting when aborted. Aborting a verified action also cancels it on the server. */
  signal?: AbortSignal;
  /** How long the server may take; for a plain request, the deadline for its answer. */
  timeoutMs?: number;
  /** Your own operation ID, so you hold it before anything is sent. */
  operationId?: string;
}

/** Anything that can send protocol requests: a `Browser`, or a test double. */
export interface InvokeClient {
  /** Sends one protocol request and resolves with its result. The snake_case `MethodParams` and `MethodResults` wire types come from `@cbxss/eoka/protocol`. */
  invoke<M extends MethodName>(method: M, params: MethodParams[M], options?: CallOptions): Promise<MethodResults[M]>;
  /** Whether the server offers a protocol method. */
  supports?(method: string): boolean;
  /** Whether the server negotiated a capability, such as `nativeRecording`. */
  hasCapability?(name: string): boolean;
}

export function callOptions(options: CallOptions): CallOptions {
  const picked: CallOptions = {};
  if (options.signal !== undefined) picked.signal = options.signal;
  if (options.timeoutMs !== undefined) picked.timeoutMs = options.timeoutMs;
  if (options.operationId !== undefined) picked.operationId = options.operationId;
  return picked;
}
