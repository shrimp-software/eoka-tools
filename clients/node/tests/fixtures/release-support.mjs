import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { chmod, mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import { dirname, join } from 'node:path';

export const pinnedBuildId = JSON.parse(readFileSync(new URL('../../release-manifest.json', import.meta.url), 'utf8')).chrome.buildId;

export const sidecarLauncher = `#!${process.execPath}\nimport ${JSON.stringify(new URL('./browser-sidecar.mjs', import.meta.url).href)};\n`;

export function localChromeRelease(url, sha256) {
  return { platform: 'linux-x64-gnu', buildId: pinnedBuildId, pin: { platform: 'linux', url, sha256, executablePath: 'chrome-linux64/chrome' } };
}

export function pinServer(manifest, platform, contents) {
  const pin = manifest.server.platforms[platform];
  pin.sha256 = createHash('sha256').update(contents).digest('hex');
  pin.size = contents.length;
  return pin;
}

export async function writePlatformPackage(packageRoot, manifest, platform, contents) {
  const pin = manifest.server.platforms[platform];
  const [os, arch] = platform.split('-');
  const packageJson = { name: pin.packageName, version: pin.packageVersion, os: [os], cpu: [arch], ...(os === 'linux' ? { libc: ['glibc'] } : {}) };
  const metadata = {
    schemaVersion: 1, sdkVersion: manifest.sdkVersion, packageName: pin.packageName, packageVersion: pin.packageVersion,
    platform, target: pin.target, serverVersion: manifest.server.version, protocolVersion: manifest.server.protocolVersion,
    minimumGlibc: pin.minimumGlibc, development: pin.development, binary: { path: pin.executablePath, sha256: pin.sha256, size: pin.size },
  };
  const binary = join(packageRoot, pin.executablePath);
  await mkdir(dirname(binary), { recursive: true });
  await writeFile(binary, contents);
  await chmod(binary, 0o755);
  await writeFile(join(packageRoot, 'package.json'), JSON.stringify(packageJson));
  await writeFile(join(packageRoot, 'release-metadata.json'), JSON.stringify(metadata));
  return { packageJson, metadata, binary };
}

export async function readJsonLines(path) {
  return (await readFile(path, 'utf8')).trim().split('\n').filter(Boolean).map(line => JSON.parse(line));
}

async function entries(directory) {
  try {
    return await readdir(directory);
  } catch (error) {
    if (error.code === 'ENOENT') return [];
    throw error;
  }
}

export async function assertNoOwnedInstallState(cacheDir) {
  assert.deepEqual(await entries(join(cacheDir, '.staging')), []);
  const locks = join(cacheDir, '.locks');
  for (const lock of await entries(locks)) assert.deepEqual(await readdir(join(locks, lock)), []);
}
