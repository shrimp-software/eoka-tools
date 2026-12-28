import { checkOptionKeys } from './options.js';
import { createBrowserInstaller, type InstallationCheck } from './browser-install-engine.js';
import { detectPlatform, type PlatformId } from './platform.js';
import { releaseManifest } from './release.js';

/** Progress of a Chrome download. */
export interface InstallProgress {
  /** Bytes downloaded so far. */
  downloadedBytes: number;
  /** The archive size in bytes. */
  totalBytes: number;
  /** The Chrome build being downloaded. */
  buildId: string;
}

/** Where to install Chrome and how to report progress. */
export interface InstallBrowserOptions {
  /** The cache directory (default `EOKA_BROWSER_CACHE_DIR`, then the user cache directory). */
  browserCacheDir?: string;
  /** `"never"` fails instead of downloading when no verified copy is cached (default `"auto"`). */
  download?: 'auto' | 'never';
  /** Aborts the install. */
  signal?: AbortSignal;
  /** Bounds the whole install in milliseconds. Without it, an install ends only after five minutes without progress. */
  timeoutMs?: number;
  /** Called as the archive downloads. */
  onProgress?: (progress: InstallProgress) => void;
  /** Environment to read cache and download settings from (default `process.env`). */
  env?: NodeJS.ProcessEnv;
}

/** An installed, verified Chrome: its path, version and platform. */
export interface BrowserInstallation {
  /** The Chrome executable to launch. */
  executablePath: string;
  /** The cache directory the build lives in. */
  cacheDir: string;
  /** The Chrome build, such as `156.0.8078.80`. */
  buildId: string;
  /** The platform the build is for. */
  platform: PlatformId;
  /** Whether a verified cached copy was reused or a new copy downloaded. */
  source: 'cache' | 'download';
}

function pinnedInstaller(check: InstallationCheck): (options: InstallBrowserOptions) => Promise<BrowserInstallation> {
  const platform = detectPlatform();
  return createBrowserInstaller({ platform, buildId: releaseManifest.chrome.buildId, pin: releaseManifest.chrome.platforms[platform] }, check);
}

/** Downloads and verifies the Chrome build pinned by this SDK release, or reuses a cached copy after hashing every file in it. */
export async function installBrowser(options: InstallBrowserOptions = {}): Promise<BrowserInstallation> {
  checkOptionKeys(options, ['browserCacheDir', 'download', 'signal', 'timeoutMs', 'onProgress', 'env'], 'installBrowser');
  return await pinnedInstaller('full')(options);
}

export async function installBrowserForLaunch(options: InstallBrowserOptions): Promise<BrowserInstallation> {
  return await pinnedInstaller('changes')(options);
}
