import { createHash } from 'node:crypto';
import { createReadStream, constants } from 'node:fs';
import { access, lstat, readFile, readdir, readlink, realpath, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { InstallationError } from './install-errors.js';
import { forgetVerified, readVerified, recordVerified, tracksFileChanges } from './browser-install-stamp.js';
import type { ChromePlatformRelease } from './release.js';

export const markerName = '.eoka-installation.json';
const settledMs = 60_000;
export interface InventoryEntry {
  path: string;
  type: 'file' | 'directory' | 'link';
  mode: number;
  size?: number;
  sha256?: string;
  target?: string;
}
interface TreeScan {
  entries: InventoryEntry[];
  files: { entry: InventoryEntry; absolute: string }[];
  state: string;
  newestChangeMs: number;
}
export interface InstallationTarget {
  root: string;
  buildId: string;
  platform: string;
  pin: ChromePlatformRelease;
  executablePath: string;
  stampPath: string;
}
export interface InstallationMarker {
  schema: 1;
  buildId: string;
  platform: string;
  archiveSha256: string;
  archiveUrl: string;
  executablePath: string;
  inventorySha256: string;
  inventory: InventoryEntry[];
}

export function fingerprint(entries: InventoryEntry[]): string {
  return createHash('sha256').update(JSON.stringify(entries)).digest('hex');
}

function inside(root: string, target: string): boolean {
  const relative = path.relative(root, target);
  return relative === '' || (!relative.startsWith(`..${path.sep}`) && relative !== '..' && !path.isAbsolute(relative));
}

async function scanTree(root: string, ignoreEmptyDirectory?: string): Promise<TreeScan> {
  const rootInfo = await lstat(root);
  if (!rootInfo.isDirectory()) throw new InstallationError('IntegrityMismatch', 'Browser installation root is not a regular directory');
  const resolvedRoot = await realpath(root);
  const entries: InventoryEntry[] = [];
  const files: TreeScan['files'] = [];
  const identities: string[][] = [];
  let newestChangeMs = 0;
  async function visit(directory: string, prefix: string): Promise<void> {
    const names = (await readdir(directory)).sort();
    for (const name of names) {
      if (!prefix && name === markerName) continue;
      const relative = prefix ? `${prefix}/${name}` : name;
      const absolute = path.join(directory, name);
      const info = await lstat(absolute, { bigint: true });
      const mode = Number(info.mode) & 0o555;
      if (relative === ignoreEmptyDirectory && info.isDirectory() && (await readdir(absolute)).length === 0) continue;
      if (info.isSymbolicLink()) {
        const target = await readlink(absolute);
        try {
          if (path.isAbsolute(target) || !inside(resolvedRoot, await realpath(absolute))) throw new Error('Link escapes browser distribution');
        } catch (cause) {
          throw new InstallationError('IntegrityMismatch', `Unsafe or broken browser link: ${relative}`, { cause });
        }
        entries.push({ path: relative, type: 'link', mode, target });
      } else if (info.isDirectory()) {
        entries.push({ path: relative, type: 'directory', mode });
        await visit(absolute, relative);
      } else if (info.isFile()) {
        const entry: InventoryEntry = { path: relative, type: 'file', mode, size: Number(info.size) };
        entries.push(entry);
        files.push({ entry, absolute });
        identities.push([info.ino, info.mode, info.mtimeNs, info.ctimeNs].map(String));
        newestChangeMs = Math.max(newestChangeMs, Number(info.ctimeMs));
      } else {
        throw new InstallationError('IntegrityMismatch', `Unsupported browser resource: ${relative}`);
      }
    }
  }
  await visit(root, '');
  return { entries, files, state: JSON.stringify([entries, identities]), newestChangeMs };
}

async function hashScannedFiles(scan: TreeScan): Promise<InventoryEntry[]> {
  for (const { entry, absolute } of scan.files) {
    const hash = createHash('sha256');
    for await (const chunk of createReadStream(absolute)) hash.update(chunk);
    entry.sha256 = hash.digest('hex');
  }
  return scan.entries;
}

export async function validateExecutable(root: string, relative: string): Promise<void> {
  const absolute = path.resolve(root, relative);
  if (!inside(root, absolute)) throw new InstallationError('IntegrityMismatch', 'Browser executable escapes the installation');
  const info = await lstat(absolute);
  if (!info.isFile() || info.size === 0) throw new InstallationError('IntegrityMismatch', 'Browser executable is missing or unsafe');
  await access(absolute, process.platform === 'win32' ? constants.R_OK : constants.R_OK | constants.X_OK);
}

export async function createMarker(root: string, buildId: string, platform: string, pin: ChromePlatformRelease, executablePath: string): Promise<void> {
  await validateExecutable(root, executablePath);
  const inventory = await hashScannedFiles(await scanTree(root));
  const marker: InstallationMarker = { schema: 1, buildId, platform, archiveSha256: pin.sha256!, archiveUrl: pin.url, executablePath, inventorySha256: fingerprint(inventory), inventory };
  await writeFile(path.join(root, markerName), JSON.stringify(marker), { flag: 'wx', mode: 0o600 });
}

async function inspectInstallation({ root, buildId, platform, pin, executablePath }: InstallationTarget): Promise<{ inventorySha256: string; scan: TreeScan; stamp: string }> {
  const markerPath = path.join(root, markerName);
  const markerInfo = await lstat(markerPath);
  if (!markerInfo.isFile() || markerInfo.size > 64 * 1024 * 1024) throw new Error('Invalid installation inventory');
  const marker = JSON.parse(await readFile(markerPath, 'utf8')) as InstallationMarker;
  if (marker.schema !== 1 || marker.buildId !== buildId || marker.platform !== platform || marker.archiveSha256 !== pin.sha256 || marker.archiveUrl !== pin.url || marker.executablePath !== executablePath || !Array.isArray(marker.inventory) || marker.inventorySha256 !== fingerprint(marker.inventory)) throw new Error('Installation inventory does not match the pinned release');
  await validateExecutable(root, executablePath);
  const runtimeExtensions = path.posix.join(path.posix.dirname(executablePath), 'extensions');
  const scan = await scanTree(root, runtimeExtensions);
  const { inventorySha256 } = marker;
  const stamp = createHash('sha256').update(JSON.stringify([buildId, platform, pin.sha256, pin.url, executablePath, inventorySha256, scan.state])).digest('hex');
  return { inventorySha256, scan, stamp };
}

export async function unchangedSinceVerified(target: InstallationTarget): Promise<boolean> {
  if (!tracksFileChanges) return false;
  try {
    const recorded = await readVerified(target.stampPath);
    return recorded !== undefined && recorded === (await inspectInstallation(target)).stamp;
  } catch { return false; }
}

export async function verifyInstallation(target: InstallationTarget): Promise<boolean> {
  const { root, stampPath } = target;
  try {
    await lstat(root);
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return false;
    throw error;
  }
  try {
    const { inventorySha256, scan, stamp } = await inspectInstallation(target);
    const settled = Date.now() - scan.newestChangeMs >= settledMs;
    if (fingerprint(await hashScannedFiles(scan)) !== inventorySha256) throw new Error('Browser distribution resources have changed');
    if (tracksFileChanges && settled) {
      const afterHashing = await inspectInstallation(target).catch(() => undefined);
      if (afterHashing?.stamp === stamp) await recordVerified(stampPath, stamp);
    }
    return true;
  } catch (cause) {
    await forgetVerified(stampPath);
    if (cause instanceof InstallationError) throw cause;
    throw new InstallationError('IntegrityMismatch', `Browser cache failed integrity verification: ${root}`, { cause });
  }
}
