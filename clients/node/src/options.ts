import { ConfigurationError } from './errors.js';

export const callOptionKeys = ['signal', 'timeoutMs', 'operationId'] as const;

function comparable(name: string): string {
  return name.replace(/[^a-z0-9]/gi, '').toLowerCase();
}

export function checkOptionKeys(options: unknown, valid: readonly string[], what: string, operationId?: string): void {
  if (options === undefined || options === null) return;
  if (typeof options !== 'object' || Array.isArray(options)) {
    throw new ConfigurationError(`${what} options must be an object`, { operationId, requestState: 'not_sent' });
  }
  for (const key of Object.keys(options)) {
    if (valid.includes(key)) continue;
    const intended = valid.find(name => comparable(name) === comparable(key));
    throw new ConfigurationError(
      `Unknown ${what} option "${key}"${intended === undefined ? '.' : `; did you mean "${intended}"?`} Valid options: ${valid.join(', ')}.`,
      { operationId, requestState: 'not_sent' },
    );
  }
}
