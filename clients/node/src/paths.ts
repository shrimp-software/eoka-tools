import { constants } from 'node:fs';
import { access, stat } from 'node:fs/promises';
import { resolve } from 'node:path';
import { ConfigurationError } from './errors.js';

export function pathOption(value: string, name: string): string {
  if (typeof value !== 'string' || value.trim() === '' || value.includes('\0')) {
    throw new ConfigurationError(`${name} must be a nonempty filesystem path`);
  }
  return resolve(value);
}

export async function accessibleExecutable(absolute: string, name: string): Promise<string> {
  try {
    if (!(await stat(absolute)).isFile()) throw new Error('not a regular file');
    await access(absolute, process.platform === 'win32' ? constants.F_OK : constants.X_OK);
  } catch (cause) {
    throw new ConfigurationError(`${name} is not an accessible executable: ${absolute}`, { cause });
  }
  return absolute;
}
