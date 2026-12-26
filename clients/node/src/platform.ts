import { spawn } from 'node:child_process';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { InstallationError } from './install-errors.js';

export const platformIds: readonly PlatformId[] = ['linux-x64-gnu', 'linux-arm64-gnu', 'darwin-x64', 'darwin-arm64', 'win32-x64'];
/** A platform the SDK ships Chrome and eoka-server for, such as `linux-x64-gnu`. */
export type PlatformId = 'linux-x64-gnu' | 'linux-arm64-gnu' | 'darwin-x64' | 'darwin-arm64' | 'win32-x64';

/** The platform for an OS, architecture and glibc version. */
export function selectPlatform(os: string, arch: string, glibcRuntimeVersion?: string): PlatformId {
  if (os === 'linux' && (arch === 'x64' || arch === 'arm64')) {
    const version = glibcRuntimeVersion?.match(/^(\d+)\.(\d+)(?:\.\d+)?$/);
    if (!version) {
      throw new InstallationError('UnsupportedPlatform', 'Managed Eoka requires GNU/Linux with glibc >= 2.35; musl/Alpine and unidentified libc are unsupported. Use explicit serverPath and executablePath only as an expert override.');
    }
    const major = Number(version[1]);
    const minor = Number(version[2]);
    if (major < 2 || (major === 2 && minor < 35)) {
      throw new InstallationError('UnsupportedPlatform', `Managed Eoka requires glibc >= 2.35; detected ${glibcRuntimeVersion}. Upgrade the OS or supply both binaries explicitly.`);
    }
    return arch === 'x64' ? 'linux-x64-gnu' : 'linux-arm64-gnu';
  }
  if (os === 'darwin' && arch === 'x64') return 'darwin-x64';
  if (os === 'darwin' && arch === 'arm64') return 'darwin-arm64';
  if (os === 'win32' && arch === 'x64') return 'win32-x64';
  throw new InstallationError('UnsupportedPlatform', `Managed Eoka does not support ${os}/${arch}. Supported platforms: ${platformIds.join(', ')}. Supply both binaries explicitly only as an expert override.`);
}

export function glibcRuntimeVersion(): string | undefined {
  return (process.report.getReport() as { header: { glibcVersionRuntime?: string } }).header.glibcVersionRuntime;
}

/** The platform of the running process. */
export function detectPlatform(): PlatformId {
  return selectPlatform(process.platform, process.arch, process.platform === 'linux' ? glibcRuntimeVersion() : undefined);
}

function missing(cause: unknown): boolean {
  return (cause as NodeJS.ErrnoException | undefined)?.code === 'ESRCH';
}

function taskkill(pid: number): Promise<boolean> {
  const root = process.env.SystemRoot ?? process.env.WINDIR;
  if (!root) return Promise.reject(new Error('Windows SystemRoot is required for owned-process-tree termination'));
  return new Promise<boolean>((resolve, reject) => {
    const killer = spawn(join(root, 'System32', 'taskkill.exe'), ['/PID', String(pid), '/T', '/F'], { shell: false, stdio: 'ignore', windowsHide: true });
    const timer = setTimeout(() => {
      killer.kill('SIGKILL');
      reject(new Error('Owned-process-tree termination command exceeded its deadline'));
    }, 1000);
    killer.once('error', cause => {
      clearTimeout(timer);
      reject(cause);
    });
    killer.once('close', code => {
      clearTimeout(timer);
      if (code === 0) resolve(true);
      else reject(new Error(`Owned-process-tree termination command exited with code ${code}`));
    });
  });
}

export const processTree = {
  exists(pid: number): boolean {
    try {
      process.kill(pid, 0);
      return true;
    } catch (cause) {
      return !missing(cause);
    }
  },
  async signal(pid: number, force: boolean): Promise<boolean> {
    if (process.platform === 'win32') return taskkill(pid);
    try {
      process.kill(-pid, force ? 'SIGKILL' : 'SIGTERM');
      return true;
    } catch (cause) {
      if (missing(cause)) return false;
      throw cause;
    }
  },
};

type GroupMember = 'running' | 'zombie' | undefined;

function groupMember(pid: string, group: number): GroupMember {
  let stat: string;
  try {
    stat = readFileSync(`/proc/${pid}/stat`, 'utf8');
  } catch {
    return undefined;
  }
  const fields = stat.slice(stat.lastIndexOf(')') + 2).split(' ');
  if (Number(fields[2]) !== group) return undefined;
  const threads = Number(fields[17]);
  return (fields[0] === 'Z' || fields[0] === 'X') && threads <= 1 ? 'zombie' : 'running';
}

export class ProcessGroup {
  private lastRunning: string | undefined;

  constructor(private readonly id: number) {}

  isRunning(): boolean {
    if (!processTree.exists(-this.id)) return false;
    return process.platform !== 'linux' || !this.onlyZombiesRemain();
  }

  private onlyZombiesRemain(): boolean {
    if (this.lastRunning !== undefined && groupMember(this.lastRunning, this.id) === 'running') return false;
    let pids: string[];
    try {
      pids = readdirSync('/proc').filter(name => /^\d+$/.test(name));
    } catch {
      return false;
    }
    let zombies = 0;
    for (const pid of pids) {
      const member = groupMember(pid, this.id);
      if (member === 'running') {
        this.lastRunning = pid;
        return false;
      }
      if (member === 'zombie') zombies++;
    }
    return zombies > 0;
  }
}
