import { ConfigurationError } from './errors.js';

export const maximumTimer = 2_147_483_647;
export const serverGraceMs = 10_000;

export function duration(value: number | undefined, fallback: number, name: string): number {
  const result = value ?? fallback;
  if (!Number.isFinite(result) || result < 0 || result > maximumTimer) {
    throw new ConfigurationError(`${name} must be finite and between 0 and ${maximumTimer}`, { requestState: 'not_sent' });
  }
  return result;
}

export function positiveTimeout(value: number): number {
  if (typeof value !== 'number' || !Number.isFinite(value) || value <= 0 || value > maximumTimer) {
    throw new ConfigurationError(`timeoutMs must be a number of milliseconds from 1 to ${maximumTimer}; leave it out for the default`, { requestState: 'not_sent' });
  }
  return Math.ceil(value);
}

export interface ServerWait {
  serverMs: number | undefined;
  call: { signal?: AbortSignal; operationId?: string; timeoutMs?: number };
}

export function serverWait(options: { signal?: AbortSignal | undefined; operationId?: string | undefined; timeoutMs?: number | undefined }, removed: string): ServerWait {
  if (Object.hasOwn(options, removed)) {
    throw new ConfigurationError(`${removed} was removed in 0.31.0: timeoutMs now sets how long the server waits, and the SDK waits ${serverGraceMs} ms longer for its answer.`, { requestState: 'not_sent' });
  }
  const call: ServerWait['call'] = {};
  if (options.signal !== undefined) call.signal = options.signal;
  if (options.operationId !== undefined) call.operationId = options.operationId;
  if (options.timeoutMs === undefined) return { serverMs: undefined, call };
  const serverMs = positiveTimeout(options.timeoutMs);
  call.timeoutMs = Math.min(maximumTimer, serverMs + serverGraceMs);
  return { serverMs, call };
}
