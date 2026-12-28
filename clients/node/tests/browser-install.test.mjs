import assert from 'node:assert/strict';
import { fork } from 'node:child_process';
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { chmod, chown, lstat, mkdir, mkdtemp, readFile, readdir, rename, rm, symlink, truncate, utimes, writeFile } from 'node:fs/promises';
import { hostname, tmpdir } from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { setTimeout as delay } from 'node:timers/promises';
import { browserCacheDirectory, createBrowserInstaller } from '../dist/browser-install-engine.js';
import { installBrowser } from '../dist/browser-install.js';
import { downloadArchive } from '../dist/browser-install-download.js';
import { sanitizeInstallationDiagnostic } from '../dist/browser-install-diagnostics.js';
import { chromeArchive } from './fixtures/browser-install-archive.mjs';
import { assertNoOwnedInstallState, localChromeRelease, pinnedBuildId as buildId, readJsonLines } from './fixtures/release-support.mjs';

const supported = process.platform === 'linux' && process.arch === 'x64';

async function fixture(t, { data = chromeArchive(), stall = false } = {}) {
  const cacheDir = await mkdtemp(path.join(tmpdir(), 'eoka install test '));
  const requests = [];
  const server = createServer((request, response) => {
    requests.push(request.url);
    if (server.stall) {
      response.writeHead(200, { 'Content-Length': data.archive.length });
      response.write(data.archive.subarray(0, 10));
    } else {
      response.writeHead(200, { 'Content-Length': data.archive.length });
      response.end(data.archive);
    }
  });
  server.stall = stall;
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  t.after(async () => {
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
    await chmod(cacheDir, 0o700);
    for (const [directory] of await snapshot(cacheDir)) {
      if ((await lstat(directory)).isDirectory()) await chmod(directory, 0o700);
    }
    await rm(cacheDir, { recursive: true, force: true });
  });
  const release = localChromeRelease(`http://127.0.0.1:${server.address().port}/chrome-for-testing-public/${buildId}/linux64/chrome-linux64.zip`, data.sha256);
  const install = createBrowserInstaller(release);
  return { cacheDir, release, install, requests, server };
}

async function processInstall(release, options) {
  const child = fork(new URL('./fixtures/browser-install-process.mjs', import.meta.url), [JSON.stringify({ release, options })], { stdio: ['ignore', 'ignore', 'pipe', 'ipc'], execArgv: [] });
  let message;
  let stderr = '';
  child.on('message', value => { message = value; });
  child.stderr.on('data', chunk => { stderr += chunk; });
  await new Promise((resolve, reject) => { child.once('error', reject); child.once('close', resolve); });
  assert.ok(message, stderr);
  if (message.error) throw Object.assign(new Error(message.error.message), { code: message.error.code });
  return message.result;
}

async function snapshot(root) {
  const output = [];
  for (const name of (await readdir(root)).sort()) {
    const absolute = path.join(root, name);
    const info = await lstat(absolute);
    output.push([absolute, info.mtimeMs, info.mode, info.isFile() ? createHash('sha256').update(await readFile(absolute)).digest('hex') : null]);
    if (info.isDirectory()) output.push(...await snapshot(absolute));
  }
  return output;
}

async function assertUnpublished(cacheDir) {
  assert.deepEqual((await readdir(cacheDir)).filter(name => !name.startsWith('.')), []);
  await assertNoOwnedInstallState(cacheDir);
}

test('cache precedence is explicit, environment, then per-user default', () => {
  assert.equal(browserCacheDirectory({ browserCacheDir: './first', env: { EOKA_BROWSER_CACHE_DIR: './second' } }), path.resolve('./first'));
  assert.equal(browserCacheDirectory({ env: { EOKA_BROWSER_CACHE_DIR: './second' } }), path.resolve('./second'));
  if (process.platform === 'linux') assert.equal(browserCacheDirectory({ env: { XDG_CACHE_HOME: '/custom cache' } }), '/custom cache/eoka');
  assert.throws(() => browserCacheDirectory({ browserCacheDir: '' }), { code: 'InstallationFailed' });
});

test('full pinned archive installs, reports progress, and verified read-only offline cache performs no writes', { skip: !supported }, async t => {
  const f = await fixture(t);
  const progress = [];
  const first = await f.install({ browserCacheDir: f.cacheDir, onProgress: update => progress.push(update) });
  assert.equal(first.source, 'download');
  assert.equal(await readFile(path.join(path.dirname(first.executablePath), 'resources.pak'), 'utf8'), 'full distribution resource');
  assert.ok(progress.some(update => update.downloadedBytes === update.totalBytes && update.totalBytes > 0 && update.buildId === buildId));
  const directories = [];
  for (const [name] of await snapshot(f.cacheDir)) if ((await lstat(name)).isDirectory()) directories.push([name]);
  for (const [directory] of directories.reverse()) await chmod(directory, 0o555);
  await chmod(f.cacheDir, 0o555);
  const before = await snapshot(f.cacheDir);
  const second = await f.install({ browserCacheDir: f.cacheDir, download: 'never' });
  assert.equal(second.source, 'cache');
  assert.equal(second.executablePath, first.executablePath);
  assert.deepEqual(await snapshot(f.cacheDir), before);
  assert.equal(f.requests.length, 1);
});

test('empty runtime extensions directory does not invalidate the pinned cache', { skip: !supported }, async t => {
  const f = await fixture(t);
  const first = await f.install({ browserCacheDir: f.cacheDir });
  const runtime = path.join(path.dirname(first.executablePath), 'extensions');
  await mkdir(runtime);
  const second = await f.install({ browserCacheDir: f.cacheDir, download: 'never' });
  assert.equal(second.source, 'cache');
  assert.equal(second.executablePath, first.executablePath);
  assert.equal(f.requests.length, 1);

  await writeFile(path.join(runtime, 'component.crx'), 'not pinned');
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir, download: 'never' }), { code: 'IntegrityMismatch' });
});

test('empty extensions directory elsewhere in the tree still invalidates the cache', { skip: !supported }, async t => {
  const f = await fixture(t);
  const first = await f.install({ browserCacheDir: f.cacheDir });
  await mkdir(path.join(path.dirname(path.dirname(first.executablePath)), 'extensions'));
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir, download: 'never' }), { code: 'IntegrityMismatch' });
});

test('offline cache miss makes no cache directories and performs no network', { skip: !supported }, async t => {
  const f = await fixture(t);
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir, download: 'never' }), { code: 'BrowserNotInstalled' });
  assert.equal(f.requests.length, 0);
  assert.deepEqual(await readdir(f.cacheDir), []);
});

test('wrong archive hash is rejected without publication', { skip: !supported }, async t => {
  const f = await fixture(t);
  f.release.pin.sha256 = '0'.repeat(64);
  await assert.rejects(createBrowserInstaller(f.release)({ browserCacheDir: f.cacheDir }), { code: 'IntegrityMismatch' });
  await assertUnpublished(f.cacheDir);
});

test('checksum-valid damaged ZIP still cannot publish', { skip: !supported }, async t => {
  const archive = Buffer.from('not a zip archive');
  const f = await fixture(t, { data: { archive, sha256: createHash('sha256').update(archive).digest('hex') } });
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir }), { code: 'InstallationFailed' });
  await assertUnpublished(f.cacheDir);
});

for (const corruption of ['resource', 'extra', 'marker', 'executable', 'link']) {
  test(`cache detects ${corruption} corruption without redownload or deleting user resources`, { skip: !supported }, async t => {
    const f = await fixture(t);
    const installed = await f.install({ browserCacheDir: f.cacheDir });
    const distribution = path.dirname(installed.executablePath);
    const root = path.join(f.cacheDir, (await readdir(f.cacheDir)).find(name => !name.startsWith('.')));
    if (corruption === 'resource') await writeFile(path.join(distribution, 'resources.pak'), 'corrupted resource');
    if (corruption === 'extra') await writeFile(path.join(distribution, 'unexpected.pak'), 'unexpected resource');
    if (corruption === 'marker') await writeFile(path.join(root, '.eoka-installation.json'), '{}');
    if (corruption === 'executable') await chmod(installed.executablePath, 0o644);
    if (corruption === 'link') { await rm(path.join(distribution, 'resources.pak')); await symlink('/etc/passwd', path.join(distribution, 'resources.pak')); }
    const before = await snapshot(f.cacheDir);
    await assert.rejects(f.install({ browserCacheDir: f.cacheDir }), { code: 'IntegrityMismatch' });
    assert.equal(f.requests.length, 1);
    assert.deepEqual(await snapshot(f.cacheDir), before);
  });
}

test('two independent processes converge on one complete distribution', { skip: !supported }, async t => {
  const f = await fixture(t);
  const results = await Promise.all([processInstall(f.release, { browserCacheDir: f.cacheDir }), processInstall(f.release, { browserCacheDir: f.cacheDir })]);
  assert.equal(results[0].executablePath, results[1].executablePath);
  assert.deepEqual(results.map(result => result.source).sort(), ['cache', 'download']);
  assert.equal(f.requests.length, 1);
  assert.equal((await f.install({ browserCacheDir: f.cacheDir, download: 'never' })).source, 'cache');
});

for (const control of ['abort', 'timeout']) {
  test(`${control} terminates stalled download and leaves no complete or owned staging tree`, { skip: !supported }, async t => {
    const f = await fixture(t, { stall: true });
    const controller = new AbortController();
    const pending = f.install({ browserCacheDir: f.cacheDir, signal: controller.signal, timeoutMs: control === 'timeout' ? 1500 : 10_000 });
    if (control === 'abort') {
      while (!f.requests.length) await delay(20);
      controller.abort();
    }
    await assert.rejects(pending, { code: control === 'abort' ? 'InstallationAborted' : 'InstallationTimeout' });
    await assertUnpublished(f.cacheDir);
    await delay(100);
    await assertUnpublished(f.cacheDir);
  });
}

test('pre-aborted signal touches neither cache nor network', { skip: !supported }, async t => {
  const f = await fixture(t);
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir, signal: AbortSignal.abort() }), { code: 'InstallationAborted' });
  assert.equal(f.requests.length, 0);
  assert.deepEqual(await readdir(f.cacheDir), []);
});

test('dead owner lock is recovered while active owner lock remains untouched on timeout', { skip: !supported }, async t => {
  const f = await fixture(t);
  const key = `chrome-${f.release.platform}-${buildId}-${f.release.pin.sha256}`;
  const lock = path.join(f.cacheDir, '.locks', key);
  await mkdir(lock, { recursive: true });
  const owner = { token: 'dead', pid: 2147483647, host: hostname(), processStart: null, workerPid: null, workerStart: null, ticket: 1 };
  await writeFile(path.join(lock, 'dead.json'), JSON.stringify(owner));
  assert.equal((await f.install({ browserCacheDir: f.cacheDir })).source, 'download');
  await rm(path.join(f.cacheDir, key), { recursive: true });
  owner.pid = process.pid;
  owner.token = 'borrowed';
  await writeFile(path.join(lock, 'borrowed.json'), JSON.stringify(owner));
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir, timeoutMs: 500 }), { code: 'InstallationTimeout' });
  assert.equal(JSON.parse(await readFile(path.join(lock, 'borrowed.json'), 'utf8')).token, 'borrowed');
  assert.equal(f.requests.length, 1);
});

test('orphaned ownerless lock directory is immediately reusable', { skip: !supported }, async t => {
  const f = await fixture(t);
  const key = `chrome-${f.release.platform}-${buildId}-${f.release.pin.sha256}`;
  const lock = path.join(f.cacheDir, '.locks', key);
  await mkdir(lock, { recursive: true });
  assert.equal((await f.install({ browserCacheDir: f.cacheDir })).source, 'download');
});

test('a new build removes builds installed over a week ago and stages a killed install left', { skip: !supported }, async t => {
  const f = await fixture(t);
  const key = `chrome-${f.release.platform}-${buildId}-${f.release.pin.sha256}`;
  const old = path.join(f.cacheDir, `chrome-${f.release.platform}-1.0.0.0-old`);
  const recent = path.join(f.cacheDir, `chrome-${f.release.platform}-2.0.0.0-recent`);
  const otherPlatform = path.join(f.cacheDir, 'chrome-mac-1.0.0.0-old');
  const abandoned = path.join(f.cacheDir, '.staging', `${key}-killed`);
  for (const directory of [old, recent, otherPlatform, abandoned]) await mkdir(path.join(directory, 'chrome'), { recursive: true });
  await mkdir(path.join(f.cacheDir, '.locks', path.basename(old)), { recursive: true });
  await mkdir(path.join(f.cacheDir, '.verified'));
  for (const build of [old, recent]) await writeFile(path.join(f.cacheDir, '.verified', path.basename(build)), '0'.repeat(64));
  const weekAgo = new Date(Date.now() - 8 * 24 * 60 * 60 * 1000);
  for (const directory of [old, otherPlatform]) await utimes(directory, weekAgo, weekAgo);
  assert.equal((await f.install({ browserCacheDir: f.cacheDir })).source, 'download');
  const left = (await readdir(f.cacheDir)).filter(name => !name.startsWith('.')).sort();
  assert.deepEqual(left, ['chrome-mac-1.0.0.0-old', path.basename(recent), key].sort());
  assert.deepEqual(await readdir(path.join(f.cacheDir, '.locks')), [key]);
  assert.deepEqual(await readdir(path.join(f.cacheDir, '.verified')), [path.basename(recent)]);
  await assertNoOwnedInstallState(f.cacheDir);
});

test('progress callback failure cancels real writer before cleanup', { skip: !supported }, async t => {
  const f = await fixture(t);
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir, onProgress() { throw new Error('callback failure'); } }), { code: 'InstallationFailed' });
  await assertUnpublished(f.cacheDir);
});

test('insecure TLS environment is rejected before download without mutating parent env', { skip: !supported }, async t => {
  const f = await fixture(t);
  const before = process.env.NODE_TLS_REJECT_UNAUTHORIZED;
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir, env: { ...process.env, NODE_TLS_REJECT_UNAUTHORIZED: '0' } }), /require TLS certificate verification/);
  assert.equal(process.env.NODE_TLS_REJECT_UNAUTHORIZED, before);
  assert.equal(f.requests.length, 0);
  await assertUnpublished(f.cacheDir);
});

test('public managed installer has no arbitrary release overrides', { skip: !supported }, async t => {
  const f = await fixture(t);
  await assert.rejects(installBrowser({ browserCacheDir: f.cacheDir, download: 'never', release: f.release }), { code: 'Configuration', message: /Unknown installBrowser option "release"/ });
  assert.equal(f.requests.length, 0);
});

test('checksum-valid archive with escaping link is rejected before publication', { skip: !supported }, async t => {
  const f = await fixture(t, { data: chromeArchive({ unsafeLink: true }) });
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir }), { code: 'IntegrityMismatch' });
  await assertUnpublished(f.cacheDir);
});

test('proxy is honored in child environment without parent mutation or credential diagnostics', { skip: !supported }, async t => {
  const f = await fixture(t);
  const proxyRequests = [];
  const proxy = createServer((request, response) => {
    proxyRequests.push({ url: request.url, authorization: request.headers['proxy-authorization'] });
    response.writeHead(407);
    response.end('proxy authentication required');
  });
  await new Promise(resolve => proxy.listen(0, '127.0.0.1', resolve));
  t.after(async () => { proxy.closeAllConnections(); await new Promise(resolve => proxy.close(resolve)); });
  const proxyUrl = `http://private-user:private-password@127.0.0.1:${proxy.address().port}`;
  const env = { ...process.env, HTTP_PROXY: proxyUrl, http_proxy: proxyUrl, HTTPS_PROXY: proxyUrl, https_proxy: proxyUrl, ALL_PROXY: proxyUrl, all_proxy: proxyUrl, NO_PROXY: '', no_proxy: '' };
  const previous = process.env.HTTP_PROXY;
  await assert.rejects(f.install({ browserCacheDir: f.cacheDir, env }), error => {
    assert.equal(error.code, 'InstallationFailed');
    assert.doesNotMatch(`${error.message} ${error.stderr}`, /private-user|private-password/);
    return true;
  });
  assert.equal(process.env.HTTP_PROXY, previous);
  assert.equal(proxyRequests.length, 1);
  assert.equal(proxyRequests[0].url, f.release.pin.url);
  assert.equal(f.requests.length, 0);
  await assertUnpublished(f.cacheDir);
});

test('parent process death cancels owned worker and stale recovery never treats interrupted tree as complete', { skip: !supported, timeout: 15_000 }, async t => {
  const f = await fixture(t, { stall: true });
  const child = fork(new URL('./fixtures/browser-install-process.mjs', import.meta.url), [JSON.stringify({ release: f.release, options: { browserCacheDir: f.cacheDir, timeoutMs: 10_000 } })], { stdio: ['ignore', 'ignore', 'ignore', 'ipc'], execArgv: [] });
  t.after(() => { if (child.exitCode === null && child.signalCode === null) child.kill('SIGKILL'); });
  while (!f.requests.length) await delay(20);
  const closed = new Promise(resolve => child.once('close', resolve));
  child.kill('SIGKILL');
  await closed;
  assert.deepEqual((await readdir(f.cacheDir)).filter(name => !name.startsWith('.')), []);
  f.server.stall = false;
  const result = await f.install({ browserCacheDir: f.cacheDir, timeoutMs: 5000 });
  assert.equal(result.source, 'download');
  assert.equal((await f.install({ browserCacheDir: f.cacheDir, download: 'never' })).source, 'cache');
  assert.equal(f.requests.length, 2);
});

test('proxy credentials are removed from structured installer diagnostics', () => {
  const proxy = 'http://private-user:private-password@proxy.invalid:8080';
  const credential = Buffer.from('private-user:private-password').toString('base64');
  const diagnostic = sanitizeInstallationDiagnostic(`Proxy ${proxy} rejected private-user and private-password; Authorization: Basic ${credential}`, { HTTPS_PROXY: proxy });
  assert.doesNotMatch(diagnostic, /private-user|private-password/);
  assert.ok(!diagnostic.includes(credential));
  assert.match(diagnostic, /Proxy/);
  assert.match(diagnostic, /rejected/);
});

async function launchFixture(t) {
  const f = await fixture(t);
  const installed = await f.install({ browserCacheDir: f.cacheDir });
  const distribution = path.dirname(installed.executablePath);
  const stamp = path.join(f.cacheDir, '.verified', `chrome-${f.release.platform}-${buildId}-${f.release.pin.sha256}`);
  const logs = await mkdtemp(path.join(tmpdir(), 'eoka-install-reads-'));
  t.after(() => rm(logs, { recursive: true, force: true }));
  let sequence = 0;
  const observe = async (check, { minutesLater = 2, touchOnRead = '', corruptOnRead = '' } = {}) => {
    const log = path.join(logs, String(sequence++));
    await writeFile(log, '');
    const env = {
      ...process.env,
      NODE_OPTIONS: `--import=${new URL('./fixtures/browser-install-observer.mjs', import.meta.url).href}`,
      EOKA_INSTALL_CLOCK_AHEAD_MS: String(minutesLater * 60_000),
      EOKA_INSTALL_READ_LOG: log,
      EOKA_INSTALL_TOUCH_ON_READ: touchOnRead,
      EOKA_INSTALL_CORRUPT_ON_READ: corruptOnRead,
    };
    let code;
    try {
      assert.equal((await createBrowserInstaller(f.release, check)({ browserCacheDir: f.cacheDir, env })).source, 'cache');
    } catch (error) {
      if (!error.code || error.code === 'ERR_ASSERTION') throw error;
      code = error.code;
    }
    const reads = await readJsonLines(log);
    return { code, files: reads.length, bytes: reads.reduce((total, read) => total + read.bytes, 0) };
  };
  return { ...f, distribution, stamp, launch: options => observe('changes', options), fullCheck: options => observe('full', options) };
}

const unread = { code: undefined, files: 0, bytes: 0 };
const everyFile = { code: undefined, files: 3, bytes: 58 };

test('launches hash the cached browser once and then only when it changed', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  assert.deepEqual(await f.launch(), everyFile);
  assert.deepEqual(await f.launch(), unread);
  assert.deepEqual(await f.launch(), unread);
  assert.deepEqual(await readdir(path.dirname(f.stamp)), [path.basename(f.stamp)]);
  assert.equal((await lstat(f.stamp)).mode & 0o777, 0o600);
  assert.equal(f.requests.length, 1);
});

test('installBrowser hashes every file even when nothing changed', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  assert.deepEqual(await f.fullCheck(), everyFile);
  assert.deepEqual(await f.fullCheck(), everyFile);
  assert.deepEqual(await f.launch(), unread);
});

test('files changed in the last minute are hashed on every launch', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  assert.deepEqual(await f.launch({ minutesLater: 0 }), everyFile);
  assert.deepEqual(await f.launch({ minutesLater: 0 }), everyFile);
  await assert.rejects(lstat(f.stamp), { code: 'ENOENT' });
});

test('a file touched while it is hashed leaves the check unrecorded', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  assert.deepEqual(await f.launch({ touchOnRead: 'resources.pak' }), everyFile);
  await assert.rejects(lstat(f.stamp), { code: 'ENOENT' });
  assert.deepEqual(await f.launch(), everyFile);
  assert.deepEqual(await f.launch(), unread);
});

const harmlessChanges = {
  'new times': ({ resource }) => utimes(resource, 1, 1),
  'an identical replacement': async ({ resource, info }) => {
    await writeFile(`${resource}.new`, await readFile(resource), { mode: info.mode });
    await utimes(`${resource}.new`, info.atime, info.mtime);
    await rename(`${resource}.new`, resource);
  },
};
for (const [name, change] of Object.entries(harmlessChanges)) {
  test(`${name} lead to one full check and the result is remembered`, { skip: !supported }, async t => {
    const f = await launchFixture(t);
    await f.launch();
    const resource = path.join(f.distribution, 'resources.pak');
    await change({ resource, info: await lstat(resource) });
    assert.deepEqual(await f.launch(), everyFile);
    assert.deepEqual(await f.launch(), unread);
  });
}

const tamperings = {
  'same-size content with the old times': async ({ resource, info }) => {
    await writeFile(resource, 'FULL distribution resource');
    await utimes(resource, info.atime, info.mtime);
  },
  'a same-size replacement with the old times': async ({ resource, info }) => {
    await writeFile(`${resource}.new`, 'FULL distribution resource', { mode: info.mode });
    await utimes(`${resource}.new`, info.atime, info.mtime);
    await rename(`${resource}.new`, resource);
  },
  'a truncated file': ({ resource }) => truncate(resource, 3),
  'a missing file': ({ resource }) => rm(resource),
  'an extra file': ({ distribution }) => writeFile(path.join(distribution, 'unexpected.pak'), 'unexpected'),
  'an extra directory': ({ distribution }) => mkdir(path.join(distribution, 'unexpected')),
  'a component in the runtime extensions directory': async ({ distribution }) => {
    await mkdir(path.join(distribution, 'extensions'));
    await writeFile(path.join(distribution, 'extensions', 'component.crx'), 'not pinned');
  },
  'a link to an identical file': async ({ resource, distribution }) => {
    await rename(resource, path.join(distribution, 'locales', 'moved.pak'));
    await symlink('locales/moved.pak', resource);
  },
  'an escaping link': async ({ resource }) => { await rm(resource); await symlink('/etc/passwd', resource); },
  'a non-executable browser': ({ executable }) => chmod(executable, 0o644),
  'a damaged inventory': ({ root }) => writeFile(path.join(root, '.eoka-installation.json'), '{}'),
};
for (const [name, tamper] of Object.entries(tamperings)) {
  test(`a launch after a recorded check still refuses ${name}`, { skip: !supported }, async t => {
    const f = await launchFixture(t);
    await f.launch();
    assert.deepEqual(await f.launch(), unread);
    const resource = path.join(f.distribution, 'resources.pak');
    await tamper({ resource, info: await lstat(resource), distribution: f.distribution, executable: path.join(f.distribution, 'chrome'), root: path.join(f.cacheDir, path.basename(f.stamp)) });
    for (let attempt = 0; attempt < 2; attempt++) {
      assert.equal((await f.launch()).code, 'IntegrityMismatch');
      await assert.rejects(lstat(f.stamp), { code: 'ENOENT' });
    }
    assert.equal(f.requests.length, 1);
  });
}

const dayMs = 24 * 60 * 60 * 1000;
const ageRecord = async (stamp, ageMs) => { const then = new Date(Date.now() - ageMs); await utimes(stamp, then, then); };

test('a day after the last full check one launch hashes every file again', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  await f.launch();
  await ageRecord(f.stamp, dayMs - 10 * 60_000);
  assert.deepEqual(await f.launch(), unread);
  await ageRecord(f.stamp, dayMs);
  assert.deepEqual(await f.launch(), everyFile);
  assert.deepEqual(await f.launch(), unread);
});

test('corruption that leaves size, times and inode alone is refused once the record is a day old', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  await f.launch();
  const corrupted = { corruptOnRead: 'resources.pak' };
  assert.deepEqual(await f.launch(corrupted), unread);
  await ageRecord(f.stamp, dayMs);
  for (let attempt = 0; attempt < 2; attempt++) {
    assert.equal((await f.launch(corrupted)).code, 'IntegrityMismatch');
    await assert.rejects(lstat(f.stamp), { code: 'ENOENT' });
  }
});

const untrustedRecords = {
  'dated in the future': stamp => ageRecord(stamp, -dayMs),
  'writable by others': stamp => chmod(stamp, 0o622),
  'in a directory writable by others': stamp => chmod(path.dirname(stamp), 0o722),
  ...(process.getuid?.() === 0 ? {
    'owned by another user': stamp => chown(stamp, 65534, 65534),
    'in a directory owned by another user': stamp => chown(path.dirname(stamp), 65534, 65534),
  } : {}),
};
for (const [name, change] of Object.entries(untrustedRecords)) {
  test(`a launch does not trust a record ${name}`, { skip: !supported }, async t => {
    const f = await launchFixture(t);
    await f.launch();
    assert.deepEqual(await f.launch(), unread);
    await change(f.stamp);
    assert.deepEqual(await f.launch(), everyFile);
  });
}

const unusableStamps = {
  empty: stamp => writeFile(stamp, ''),
  wrong: stamp => writeFile(stamp, '0'.repeat(64)),
  truncated: stamp => truncate(stamp, 63),
  oversized: async stamp => writeFile(stamp, `${await readFile(stamp, 'utf8')}\n`),
  linked: async stamp => { await rename(stamp, `${stamp}.moved`); await symlink(`${stamp}.moved`, stamp); },
};
for (const [name, damage] of Object.entries(unusableStamps)) {
  test(`a launch ignores a record that is ${name} and replaces it`, { skip: !supported }, async t => {
    const f = await launchFixture(t);
    await f.launch();
    await damage(f.stamp);
    assert.deepEqual(await f.launch(), everyFile);
    assert.deepEqual(await f.launch(), unread);
    assert.ok((await lstat(f.stamp)).isFile());
  });
}

test('a cache that cannot hold the record is hashed on every launch', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  await writeFile(path.dirname(f.stamp), 'not a directory');
  assert.deepEqual(await f.launch(), everyFile);
  assert.deepEqual(await f.launch(), everyFile);
});

test('a record that cannot be replaced is ignored and leaves nothing behind', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  await mkdir(f.stamp, { recursive: true });
  assert.deepEqual(await f.launch(), everyFile);
  assert.deepEqual(await f.launch(), everyFile);
  assert.deepEqual(await readdir(path.dirname(f.stamp)), [path.basename(f.stamp)]);
});

test('concurrent first launches all pass and leave one record', { skip: !supported }, async t => {
  const f = await launchFixture(t);
  for (const result of await Promise.all(Array.from({ length: 6 }, () => f.launch()))) assert.equal(result.code, undefined);
  assert.deepEqual(await readdir(path.dirname(f.stamp)), [path.basename(f.stamp)]);
  assert.deepEqual(await f.launch(), unread);
});

const archive = Buffer.alloc(1024 * 1024, 'chrome archive ');
const archiveSha256 = createHash('sha256').update(archive).digest('hex');
const cut = archive.length / 4;

async function download(t, replies, { partial, idleMs = 30_000, sha256 = archiveSha256 } = {}) {
  const directory = await mkdtemp(path.join(tmpdir(), 'eoka-download-'));
  const offsets = [];
  const server = createServer((request, response) => {
    let offset = Number(/^bytes=(\d+)-$/.exec(request.headers.range ?? '')?.[1] ?? 0);
    offsets.push(offset);
    const reply = { body: archive, ...(replies.length > 1 ? replies.shift() : replies[0]) };
    if (reply.location) return response.writeHead(302, { Location: reply.location }).end();
    if (reply.status) return response.writeHead(reply.status).end();
    if (reply.ignoresRange) offset = 0;
    if (offset >= reply.body.length) return response.writeHead(416).end();
    response.writeHead(offset ? 206 : 200, { 'Content-Length': reply.body.length - offset, ...(offset ? { 'Content-Range': `bytes ${offset}-${reply.body.length - 1}/${reply.body.length}` } : {}) });
    if (reply.cutAfter === undefined) return response.end(reply.body.subarray(offset));
    response.flushHeaders();
    response.write(reply.body.subarray(offset, offset + reply.cutAfter), () => { if (!reply.stall) response.socket.end(); });
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  t.after(async () => {
    server.closeAllConnections();
    await new Promise(resolve => server.close(resolve));
    await rm(directory, { recursive: true, force: true });
  });
  const partialPath = path.join(directory, 'downloads', 'chrome.zip');
  if (partial) {
    await mkdir(path.dirname(partialPath));
    await writeFile(partialPath, partial);
  }
  const progress = [];
  let error;
  try {
    await downloadArchive({ url: new URL(`http://127.0.0.1:${server.address().port}/chrome.zip`), partialPath, sha256, idleMs, firstRetryMs: 1, onProgress: (bytes, total) => progress.push([bytes, total]) });
  } catch (cause) { error = cause; }
  const file = await readFile(partialPath).catch(() => undefined);
  return { offsets, error, progress, complete: file?.equals(archive) ?? false, kept: file?.length ?? 0 };
}

const mayStillBeBuffered = 128 * 1024;

function assertOffsets(actual, expected) {
  const message = `${JSON.stringify(actual)}, expected ${JSON.stringify(expected)}`;
  assert.equal(actual.length, expected.length, message);
  let lost = 0;
  for (const [index, offset] of expected.entries()) {
    if (offset > 0) lost += mayStillBeBuffered;
    assert.ok(offset === 0 ? actual[index] === 0 : actual[index] > Math.max(0, offset - lost) && actual[index] <= offset, message);
  }
}

const recovered = {
  'a cut connection resumes': { replies: [{ cutAfter: cut }, { cutAfter: cut }, {}], offsets: [0, cut, 2 * cut] },
  'a stalled connection is dropped and resumed': { replies: [{ cutAfter: cut, stall: true }, {}], options: { idleMs: 1000 }, offsets: [0, cut] },
  'a server that ignores Range starts over': { replies: [{ cutAfter: cut }, { ignoresRange: true }], offsets: [0, cut] },
  'a file that changed is downloaded whole': { replies: [{ body: Buffer.alloc(archive.length), cutAfter: cut }, {}], offsets: [0, cut, 0] },
  'a busy server is asked again': { replies: [{ status: 503 }, {}], offsets: [0, 0] },
  'a redirect is followed': { replies: [{ location: '/moved.zip' }, {}], offsets: [0, 0] },
  'an earlier install left half the archive': { replies: [{}], options: { partial: archive.subarray(0, cut) }, offsets: [cut] },
  'an earlier install left the whole archive': { replies: [{}], options: { partial: archive }, offsets: [archive.length] },
  'an earlier install left other bytes': { replies: [{}], options: { partial: Buffer.alloc(cut) }, offsets: [cut, 0] },
};
for (const [name, { replies, options, offsets }] of Object.entries(recovered)) {
  test(`archive download: ${name}`, async t => {
    const result = await download(t, replies, options);
    assert.equal(result.error, undefined);
    assert.ok(result.complete);
    assertOffsets(result.offsets, offsets);
    for (const [bytes, total] of result.progress) assert.ok(bytes <= total);
  });
}

test('archive download: progress continues from the bytes already kept', async t => {
  const { progress } = await download(t, [{}], { partial: archive.subarray(0, cut) });
  assert.ok(progress[0][0] > cut);
  assert.deepEqual(progress.at(-1), [archive.length, archive.length]);
});

const refused = {
  'wrong bytes': { replies: [{ body: Buffer.alloc(cut) }], offsets: [0], code: 'IntegrityMismatch', kept: 0 },
  'wrong ranges, then wrong bytes': { replies: [{ cutAfter: cut }, { body: Buffer.alloc(archive.length) }], offsets: [0, cut, 0], code: 'IntegrityMismatch', kept: 0 },
  'a missing archive': { replies: [{ status: 404 }], offsets: [0], code: 'InstallationFailed', kept: 0 },
  'no further progress': { replies: [{ cutAfter: cut }, { cutAfter: 0 }], offsets: [0, cut, cut, cut], code: 'InstallationFailed', kept: cut },
  'a server that never answers': { replies: [{ cutAfter: 0, stall: true }], options: { idleMs: 500 }, offsets: [0], code: 'InstallationFailed', kept: 0 },
};
for (const [name, { replies, options, offsets, code, kept }] of Object.entries(refused)) {
  test(`archive download gives up: ${name}`, async t => {
    const result = await download(t, replies, options);
    assert.equal(result.error?.code, code);
    assertOffsets(result.offsets, offsets);
    assertOffsets([result.kept], [kept]);
  });
}

async function slowFixture(t, { pauseMs }) {
  const f = await fixture(t);
  const { archive: whole } = chromeArchive();
  const step = Math.ceil(whole.length / 10);
  const offsets = [];
  const server = createServer(async (request, response) => {
    const offset = Number(/^bytes=(\d+)-$/.exec(request.headers.range ?? '')?.[1] ?? 0);
    offsets.push(offset);
    response.writeHead(offset ? 206 : 200, { 'Content-Length': whole.length - offset, ...(offset ? { 'Content-Range': `bytes ${offset}-${whole.length - 1}/${whole.length}` } : {}) });
    for (let at = offset; at < whole.length; at += step) {
      response.write(whole.subarray(at, at + step));
      await delay(server.pauseMs, undefined, { ref: false });
    }
    response.end();
  });
  server.pauseMs = pauseMs;
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  t.after(async () => { server.closeAllConnections(); await new Promise(resolve => server.close(resolve)); });
  f.release.pin.url = f.release.pin.url.replace(/:\d+\//, `:${server.address().port}/`);
  return { cacheDir: f.cacheDir, release: f.release, offsets, server };
}

test('an interrupted install is finished by the next one', { skip: !supported }, async t => {
  const f = await slowFixture(t, { pauseMs: 60_000 });
  const install = createBrowserInstaller(f.release);
  const controller = new AbortController();
  await assert.rejects(install({ browserCacheDir: f.cacheDir, signal: controller.signal, onProgress: () => setTimeout(() => controller.abort(), 500) }), { code: 'InstallationAborted' });
  await assertUnpublished(f.cacheDir);
  f.server.pauseMs = 0;
  assert.equal((await install({ browserCacheDir: f.cacheDir })).source, 'download');
  assert.equal(f.offsets.length, 2);
  assert.ok(f.offsets[1] > 0);
  assert.deepEqual(await readdir(path.join(f.cacheDir, '.downloads')), []);
});

test('a slow download may outlast the no-progress limit, for the installer and for those waiting', { skip: !supported }, async t => {
  const f = await slowFixture(t, { pauseMs: 700 });
  const install = createBrowserInstaller(f.release, 'full', 5000);
  const started = performance.now();
  const results = await Promise.all([1, 2].map(() => install({ browserCacheDir: f.cacheDir })));
  assert.ok(performance.now() - started > 5000);
  assert.deepEqual(results.map(result => result.source).sort(), ['cache', 'download']);
  assert.deepEqual(f.offsets, [0]);
});

test('a download without progress ends at the limit and timeoutMs still bounds the whole install', { skip: !supported }, async t => {
  const stalled = await slowFixture(t, { pauseMs: 60_000 });
  await assert.rejects(createBrowserInstaller(stalled.release, 'full', 3000)({ browserCacheDir: stalled.cacheDir }), { code: 'InstallationTimeout', message: /made no progress for 3000ms/ });
  const slow = await slowFixture(t, { pauseMs: 700 });
  await assert.rejects(createBrowserInstaller(slow.release)({ browserCacheDir: slow.cacheDir, timeoutMs: 3000 }), { code: 'InstallationTimeout', message: /exceeded 3000ms/ });
});

test('partial downloads left for a week are removed', { skip: !supported }, async t => {
  const f = await fixture(t);
  const downloads = path.join(f.cacheDir, '.downloads');
  await mkdir(downloads);
  for (const name of ['old.zip', 'recent.zip']) await writeFile(path.join(downloads, name), 'partial');
  const weekAgo = new Date(Date.now() - 8 * 24 * 60 * 60 * 1000);
  await utimes(path.join(downloads, 'old.zip'), weekAgo, weekAgo);
  await f.install({ browserCacheDir: f.cacheDir });
  assert.deepEqual(await readdir(downloads), ['recent.zip']);
});
