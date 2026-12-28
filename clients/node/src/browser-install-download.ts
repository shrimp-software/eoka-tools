import { createHash } from 'node:crypto';
import { createReadStream, createWriteStream } from 'node:fs';
import { mkdir, rm } from 'node:fs/promises';
import http, { type Agent, type IncomingMessage } from 'node:http';
import https from 'node:https';
import path from 'node:path';
import { pipeline } from 'node:stream/promises';
import { setTimeout as delay } from 'node:timers/promises';
import { partialSize } from './browser-install-partial.js';
import { InstallationError } from './install-errors.js';

export interface ArchiveDownload {
  url: URL;
  partialPath: string;
  sha256: string;
  onProgress: (downloadedBytes: number, totalBytes: number) => void;
  idleMs?: number;
  firstRetryMs?: number;
}

interface Received {
  resumed: boolean;
  interruption?: Error;
}

const attemptsWithoutProgress = 4;
const maximumRedirects = 20;
const retryableStatuses = new Set([408, 429]);

async function open(url: URL, headers: Record<string, string>, agent: Agent, idleMs: number): Promise<IncomingMessage> {
  for (let redirects = 0; redirects <= maximumRedirects; redirects++) {
    const response = await new Promise<IncomingMessage>((resolve, reject) => {
      const request = (url.protocol === 'https:' ? https : http).get(url, { agent, headers }, resolve);
      request.setTimeout(idleMs, () => request.destroy(new Error(`no data arrived for ${idleMs}ms`)));
      request.on('error', reject);
    });
    if (!response.headers.location || !response.statusCode || response.statusCode < 300 || response.statusCode >= 400) return response;
    response.resume();
    url = new URL(response.headers.location, url);
  }
  throw new Error('too many redirects');
}

async function receive({ url, partialPath, onProgress, idleMs = 60_000 }: ArchiveDownload, agent: Agent): Promise<Received> {
  const offset = await partialSize(partialPath);
  const headers: Record<string, string> = offset > 0 ? { Range: `bytes=${offset}-` } : {};
  let response: IncomingMessage;
  try { response = await open(url, headers, agent, idleMs); } catch (error) { return { resumed: offset > 0, interruption: error as Error }; }
  const status = response.statusCode ?? 0;
  const resumed = status === 206 && !!response.headers['content-range']?.startsWith(`bytes ${offset}-`);
  if (!resumed && status !== 200) {
    response.destroy();
    if (status === 416 && offset > 0) return { resumed: true };
    const failure = new InstallationError('InstallationFailed', `Download failed: server returned code ${status}. URL: ${url}`);
    if (status < 500 && !retryableStatuses.has(status)) throw failure;
    return { resumed: offset > 0, interruption: failure };
  }
  let downloaded = resumed ? offset : 0;
  const total = downloaded + (Number.parseInt(response.headers['content-length'] ?? '', 10) || 0);
  let interruption: Error | undefined;
  await pipeline(async function* () {
    try {
      for await (const chunk of response as AsyncIterable<Buffer>) {
        downloaded += chunk.length;
        onProgress(downloaded, total);
        yield chunk;
      }
    } catch (error) { interruption = error as Error; }
  }, createWriteStream(partialPath, { flags: resumed ? 'a' : 'w', mode: 0o600 }));
  return interruption ? { resumed, interruption } : { resumed };
}

async function sha256Of(file: string): Promise<string> {
  const hash = createHash('sha256');
  await pipeline(createReadStream(file, { highWaterMark: 1024 * 1024 }), hash);
  return hash.digest('hex');
}

export async function downloadArchive(download: ArchiveDownload): Promise<void> {
  const { url, partialPath, sha256, idleMs = 60_000, firstRetryMs = 500 } = download;
  await mkdir(path.dirname(partialPath), { recursive: true, mode: 0o700 });
  const { ProxyAgent } = await import('proxy-agent');
  const agent = new ProxyAgent();
  try {
    let resume = true;
    let furthest = await partialSize(partialPath);
    let stuck = 0;
    while (true) {
      if (!resume) await rm(partialPath, { force: true });
      const started = performance.now();
      const { resumed, interruption } = await receive(download, agent);
      if (interruption) {
        const size = await partialSize(partialPath);
        if (size > furthest) {
          furthest = size;
          stuck = 0;
        } else if (performance.now() - started >= idleMs) stuck = attemptsWithoutProgress;
        if (++stuck >= attemptsWithoutProgress) throw new InstallationError('InstallationFailed', `Download failed: ${interruption.message}. URL: ${url}`, { cause: interruption });
        await delay(firstRetryMs * 2 ** (stuck - 1));
        continue;
      }
      const actual = await sha256Of(partialPath);
      if (actual === sha256) return;
      await rm(partialPath, { force: true });
      if (!resumed) throw new InstallationError('IntegrityMismatch', `Integrity check failed for downloaded browser archive. URL: ${url}. Expected: ${sha256}. Actual: ${actual}`);
      resume = false;
      furthest = 0;
      stuck = 0;
    }
  } finally {
    agent.destroy();
  }
}
