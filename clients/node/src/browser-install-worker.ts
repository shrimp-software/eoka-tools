import { spawn } from 'node:child_process';
import { Browser, install, getDownloadUrl, type BrowserPlatform } from '@puppeteer/browsers';
import { mkdir, rename } from 'node:fs/promises';
import path from 'node:path';
import { downloadArchive } from './browser-install-download.js';
import { createMarker, verifyInstallation, type InstallationTarget } from './browser-install-inventory.js';
import { sanitizeInstallationDiagnostic } from './browser-install-diagnostics.js';

export interface WorkerRequest extends InstallationTarget {
  action: 'verify' | 'install';
  partialPath: string;
}
export type WorkerMessage = { type: 'result'; verified: boolean } | { type: 'progress'; downloadedBytes: number; totalBytes: number } | { type: 'error'; code: string; message: string };

process.once('disconnect', () => {
  if (process.platform === 'win32') {
    spawn('taskkill', ['/PID', String(process.pid), '/T', '/F'], { stdio: 'ignore', windowsHide: true }).once('error', () => process.exit(1));
  } else {
    try { process.kill(-process.pid, 'SIGKILL'); } catch { process.exit(1); }
  }
});

process.once('message', async (request: WorkerRequest) => {
  try {
    if (request.action === 'verify') {
      const verified = await verifyInstallation(request);
      process.send?.({ type: 'result', verified } satisfies WorkerMessage);
    } else {
      if (process.env.NODE_TLS_REJECT_UNAUTHORIZED === '0') throw new Error('Browser downloads require TLS certificate verification; remove NODE_TLS_REJECT_UNAUTHORIZED=0');
      const platform = request.pin.platform as BrowserPlatform;
      const url = new URL(request.pin.url);
      const baseUrl = new URL('../../', url).href.replace(/\/$/, '');
      if (getDownloadUrl(Browser.CHROME, platform, request.buildId, baseUrl).href !== url.href) throw new Error('Pinned URL does not match the Chrome distribution');
      await downloadArchive({
        url,
        partialPath: request.partialPath,
        sha256: request.pin.sha256!,
        onProgress: (downloadedBytes, totalBytes) => {
          process.send?.({ type: 'progress', downloadedBytes, totalBytes } satisfies WorkerMessage);
        },
      });
      const archives = path.join(request.root, Browser.CHROME);
      await mkdir(archives, { recursive: true });
      await rename(request.partialPath, path.join(archives, `${request.buildId}-${path.posix.basename(url.pathname)}`));
      const browser = await install({
        browser: Browser.CHROME,
        buildId: request.buildId,
        platform,
        cacheDir: request.root,
        baseUrl,
        expectedHash: request.pin.sha256!,
        installDeps: false,
      });
      if (path.relative(request.root, browser.executablePath).replaceAll(path.sep, '/') !== request.executablePath) throw new Error('Installer returned an unexpected executable path');
      await createMarker(request.root, request.buildId, request.platform, request.pin, request.executablePath);
      process.send?.({ type: 'result', verified: true } satisfies WorkerMessage);
    }
  } catch (error) {
    const rawMessage = error instanceof Error ? error.message : String(error);
    const message = sanitizeInstallationDiagnostic(rawMessage, process.env);
    const code = error && typeof error === 'object' && 'name' in error && error.name === 'InstallationError' && 'code' in error && typeof error.code === 'string' ? error.code : /integrity check failed/i.test(rawMessage) ? 'IntegrityMismatch' : 'InstallationFailed';
    process.send?.({ type: 'error', code, message } satisfies WorkerMessage);
    process.exitCode = 1;
  } finally {
    process.removeAllListeners('disconnect');
    process.disconnect?.();
  }
});
