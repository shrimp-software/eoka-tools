import { createBrowserInstaller } from './browser-install-engine.js';
import { detectPlatform, type PlatformId } from './platform.js';
import { releaseManifest } from './release.js';

/** Progress of a Chrome download. */
export interface InstallProgress {
  downloadedBytes: number;
  totalBytes: number;
  buildId: string;
}

/** Where to install Chrome and how to report progress. */
export interface InstallBrowserOptions {
  browserCacheDir?: string;
  download?: 'auto' | 'never';
  signal?: AbortSignal;
  timeoutMs?: number;
  onProgress?: (progress: InstallProgress) => void;
  env?: NodeJS.ProcessEnv;
}

/** An installed, verified Chrome: its path, version and platform. */
export interface BrowserInstallation {
  executablePath: string;
  cacheDir: string;
  buildId: string;
  platform: PlatformId;
  source: 'cache' | 'download';
}

/** Downloads and verifies the Chrome build pinned by this SDK release, or reuses a verified cached copy. */
export async function installBrowser(options: InstallBrowserOptions = {}): Promise<BrowserInstallation> {
  const platform = detectPlatform();
  return await createBrowserInstaller({ platform, buildId: releaseManifest.chrome.buildId, pin: releaseManifest.chrome.platforms[platform] })(options);
}
