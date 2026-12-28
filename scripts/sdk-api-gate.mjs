#!/usr/bin/env node
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { releaseVersion } from '../clients/node/scripts/release-versions.mjs';

const snapshots = ['clients/go/api.txt', 'clients/node/api.api.md', 'clients/python/api.txt'];
const repoRoot = resolve(import.meta.dirname, '..');
const git = (...args) => execFileSync('git', args, { cwd: repoRoot, encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] });
const withoutPosition = line => line.replace(/^(\/\/ dist\/generated\/[\w.-]+):\d+:\d+ - /, '$1 - ');
const minorOf = version => version.split('.').slice(0, 2).join('.');

function latestReleaseTag() {
  const tags = git('ls-remote', '--tags', '--refs', 'origin', 'v*')
    .split('\n')
    .map(line => line.split('refs/tags/')[1])
    .filter(tag => /^v\d+\.\d+\.\d+$/.test(tag ?? ''));
  const parts = tag => tag.slice(1).split('.').map(Number);
  tags.sort((a, b) => {
    const [x, y] = [parts(a), parts(b)];
    return x[0] - y[0] || x[1] - y[1] || x[2] - y[2];
  });
  return tags.at(-1);
}

function released(tag, path) {
  try {
    return git('show', `${tag}:${path}`);
  } catch {
    git('fetch', '--quiet', '--depth=1', 'origin', `refs/tags/${tag}:refs/tags/${tag}`);
    try {
      return git('show', `${tag}:${path}`);
    } catch {
      return undefined;
    }
  }
}

function removedLines(before, after) {
  const normalize = text => text.split('\n').map(line => withoutPosition(line.trim())).filter(Boolean);
  const remaining = new Map();
  for (const line of normalize(after)) remaining.set(line, (remaining.get(line) ?? 0) + 1);
  const removed = [];
  for (const line of normalize(before)) {
    const count = remaining.get(line) ?? 0;
    if (count === 0) removed.push(line);
    else remaining.set(line, count - 1);
  }
  return removed;
}

export function sdkBreaks(tag) {
  const breaks = [];
  for (const path of snapshots) {
    const before = released(tag, path);
    if (before === undefined) continue;
    const removed = removedLines(before, readFileSync(join(repoRoot, path), 'utf8'));
    if (removed.length) breaks.push({ path, removed });
  }
  return breaks;
}

export function checkSdkVersion(version, tag = latestReleaseTag()) {
  if (tag === undefined || minorOf(version) !== minorOf(tag.slice(1))) return [];
  return sdkBreaks(tag).map(({ path, removed }) =>
    `${path} removes or changes ${removed.length} line(s) of public SDK API since ${tag} (first: ${removed[0]}); release it as a new minor, not ${version}.`);
}

if (import.meta.url === `file://${process.argv[1]}`) {
  const version = process.argv[2] ?? await releaseVersion();
  const problems = checkSdkVersion(version);
  for (const line of problems) console.error(`::error::${line}`);
  if (problems.length) process.exit(1);
  console.log(`SDK API is compatible with release ${version}.`);
}
