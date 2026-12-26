import { randomUUID } from 'node:crypto';
import { lstat, mkdir, readFile, rename, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';

const digestLength = 64;

export const tracksFileChanges = process.platform !== 'win32';

export function verifiedStampPath(cacheDir: string, key: string): string {
  return path.join(cacheDir, '.verified', key);
}

export async function readVerified(stampPath: string): Promise<string | undefined> {
  try {
    const info = await lstat(stampPath);
    return info.isFile() && info.size === digestLength ? await readFile(stampPath, 'utf8') : undefined;
  } catch { return undefined; }
}

export async function recordVerified(stampPath: string, stamp: string): Promise<void> {
  const temporary = `${stampPath}.${randomUUID()}.tmp`;
  try {
    await mkdir(path.dirname(stampPath), { recursive: true, mode: 0o700 });
    await writeFile(temporary, stamp, { flag: 'wx', mode: 0o600 });
    await rename(temporary, stampPath);
  } catch {
    await forgetVerified(temporary);
  }
}

export async function forgetVerified(stampPath: string): Promise<void> {
  await rm(stampPath, { force: true }).catch(() => undefined);
}
