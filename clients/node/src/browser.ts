import { checkCallOptions, checkOptionKeys } from './options.js';
import { chmod, mkdir, mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { traceCallSites, withCallSite } from './call-site.js';
import { callOptions, type CallOptions, type InvokeClient } from './client.js';
import { maximumTimer } from './duration.js';
import { type OperationRecord, type TabInfo } from './records.js';
import { ConfigurationError, EokaAggregateError, EokaError, ProtocolError, TransportError } from './errors.js';
import type { MethodName, MethodParams, MethodResults } from './generated/protocol.js';
import { Operation, listOperations, type OperationListOptions } from './operations.js';
import { Page, type PerformOptions } from './page.js';
import { Recording } from './recording.js';
import { SidecarTransport, defaultCallTimeoutMs } from './transport.js';
import { installBrowser, type InstallProgress } from './browser-install.js';
import { resolveCloudflareOptions, type CloudflareOptions } from './cloudflare.js';
import { accessibleExecutable, pathOption } from './paths.js';
import { resolveServerBinary } from './server-binary.js';

/** Options shared by `Browser.launch` and `Browser.connect`. */
export interface BrowserOptions {
  /** Path to an eoka-server binary instead of the packaged one. */
  serverPath?: string;
  /** Environment for the eoka-server process. */
  serverEnv?: NodeJS.ProcessEnv;
  /** Aborts startup. */
  signal?: AbortSignal;
  /** Deadline for the whole startup, Chrome installation included. */
  timeoutMs?: number;
  /** How long `close` waits for a clean shutdown before stopping the process. Defaults to 45000. */
  shutdownTimeoutMs?: number;
  /** Local deadline for each later call that passes no `timeoutMs`; `null` disables it. Defaults to 120000. */
  defaultTimeoutMs?: number | null;
  /** Have the server watch every tab and solve full-page Cloudflare challenges. */
  autoSolveCloudflare?: boolean | CloudflareOptions;
}

/** Options for `Browser.launch`: how to start eoka-server and Chrome. */
export interface LaunchOptions extends BrowserOptions {
  /** Chrome to run instead of the pinned build. */
  executablePath?: string;
  /** Run without a window (default true). */
  headless?: boolean;
  /** Keep Chrome's sandbox on (default true). */
  sandbox?: boolean;
  /** Initial viewport size and scale. */
  viewport?: {
    /** Width in CSS pixels. */
    width: number;
    /** Height in CSS pixels. */
    height: number;
    /** Device pixel ratio (default 1). */
    deviceScaleFactor?: number;
  };
  /** Directory for this session's runtime files. */
  runtimeDir?: string;
  /** A durable Chrome profile to use and keep. */
  userDataDir?: string;
  /** Where the pinned Chrome is installed and cached. */
  browserCacheDir?: string;
  /** `"never"` refuses to download Chrome and needs a cached or explicit one. */
  download?: 'auto' | 'never';
  /** Called as the Chrome download progresses. */
  onProgress?: (progress: InstallProgress) => void;
  /** User agent to present instead of Chrome's own. */
  userAgent?: string;
  /** IANA time zone to emulate, such as `Europe/Berlin`. */
  timezone?: string;
  /** Proxy server, with optional credentials. */
  proxy?: NonNullable<MethodParams['browser.launch']['proxy']>;
}

/** Options for `Browser.connect`: the running Chrome to attach to. */
export interface ConnectOptions extends BrowserOptions {
  /** The running Chrome's DevTools WebSocket URL. */
  browserWSEndpoint: string;
}

const lifecycleAborted = 'Browser lifecycle operation was aborted; cleanup is not canceled';
const lifecycleDeadline = 'Browser lifecycle operation exceeded its local deadline';

function validateTimeout(value: number | undefined, name: string): void {
  if (value !== undefined && (!Number.isFinite(value) || value <= 0 || value > maximumTimer)) {
    throw new ConfigurationError(`${name} must be finite, positive and at most ${maximumTimer} milliseconds`);
  }
}

function checkAbort(signal: AbortSignal | undefined, requestState: 'not_sent' | 'acknowledged' = 'not_sent'): void {
  if (signal?.aborted) {
    const reason = signal.reason;
    throw new TransportError(reason instanceof TransportError ? reason.code : 'Aborted', reason instanceof TransportError ? reason.message : lifecycleAborted, { cause: reason, requestState });
  }
}

function remainingTimeout(deadline: number | undefined): number | undefined {
  if (deadline === undefined) return undefined;
  const remaining = deadline - performance.now();
  if (remaining <= 0) throw new TransportError('DeadlineExceeded', lifecycleDeadline, { requestState: 'not_sent' });
  return remaining;
}

function localOptions(options: CallOptions, deadline: number | undefined): CallOptions {
  const { timeoutMs: _timeoutMs, ...rest } = options;
  const local = callOptions(rest);
  const timeoutMs = remainingTimeout(deadline);
  if (timeoutMs !== undefined) local.timeoutMs = timeoutMs;
  return local;
}

function lifecycleScope(options: BrowserOptions): { options: BrowserOptions; deadline: number | undefined; dispose: () => void } {
  validateTimeout(options.timeoutMs, 'timeoutMs');
  validateTimeout(options.shutdownTimeoutMs, 'shutdownTimeoutMs');
  validateTimeout(options.defaultTimeoutMs ?? undefined, 'defaultTimeoutMs');
  checkAbort(options.signal);
  const deadline = options.timeoutMs === undefined ? undefined : performance.now() + options.timeoutMs;
  const controller = new AbortController();
  const abort = () => controller.abort(new TransportError('Aborted', lifecycleAborted, { cause: options.signal?.reason, requestState: 'not_sent' }));
  options.signal?.addEventListener('abort', abort, { once: true });
  const timer = options.timeoutMs === undefined ? undefined : setTimeout(() => {
    controller.abort(new TransportError('DeadlineExceeded', lifecycleDeadline, { requestState: 'not_sent' }));
  }, options.timeoutMs);
  return {
    options: { ...options, signal: controller.signal },
    deadline,
    dispose: () => {
      clearTimeout(timer);
      options.signal?.removeEventListener('abort', abort);
    },
  };
}

function lifecycleFailure(primary: unknown, signal: AbortSignal | undefined, deadline: number | undefined): unknown {
  if (signal?.aborted && signal.reason instanceof TransportError && primary instanceof EokaError && ['Aborted', 'InstallationAborted', 'InstallationTimeout'].includes(primary.code)) {
    return new TransportError(signal.reason.code, signal.reason.message, { cause: primary, requestState: primary.requestState ?? 'not_sent', requestId: primary.requestId, stderr: primary.stderr });
  }
  if (deadline !== undefined && primary instanceof EokaError && primary.code === 'InstallationTimeout') {
    return new TransportError('DeadlineExceeded', lifecycleDeadline, { cause: primary, requestState: 'not_sent' });
  }
  return primary;
}

async function runtimeDirectory(root: string): Promise<string> {
  try {
    await mkdir(root, { recursive: true, mode: 0o700 });
    const directory = await mkdtemp(join(root, 'e-'));
    try {
      if (process.platform !== 'win32') await chmod(directory, 0o700);
      return directory;
    } catch (primary) {
      await removeRuntime(directory, primary);
      throw primary;
    }
  } catch (cause) {
    throw new ConfigurationError(`Could not create private browser runtime under ${root}`, { cause });
  }
}

async function removeRuntime(directory: string, primary?: unknown): Promise<void> {
  try {
    await rm(directory, { recursive: true, force: true });
  } catch (cause) {
    const cleanup = new TransportError('CleanupFailed', `Could not remove owned browser runtime ${directory}`, { detailCode: 'RuntimeCleanup', cause });
    if (primary !== undefined) throw new EokaAggregateError([primary, cleanup], 'Browser lifecycle failed and owned runtime cleanup failed');
    throw cleanup;
  }
}

async function removeClosedRuntime(directory: string, transport?: SidecarTransport, primary?: unknown): Promise<void> {
  if (transport !== undefined && !transport.ownedProcessesTerminated) {
    const cleanup = new TransportError('CleanupUncertain', `Owned browser runtime retained at ${directory}: sidecar process-tree termination could not be confirmed`, { detailCode: 'RuntimeCleanupUncertain', data: { runtimeDir: directory } });
    if (primary !== undefined) throw new EokaAggregateError([primary, cleanup], 'Browser lifecycle failed and owned runtime was retained because process cleanup is uncertain');
    throw cleanup;
  }
  await removeRuntime(directory, primary);
}

function validateEndpoint(value: string): void {
  let endpoint: URL;
  try {
    endpoint = new URL(value);
  } catch {
    throw new ConfigurationError('browserWSEndpoint must be a ws:// browser DevTools endpoint');
  }
  if (typeof value !== 'string' || endpoint.protocol !== 'ws:' || !endpoint.hostname || endpoint.username || endpoint.password || value.includes('?') || value.includes('#') || !/^\/devtools\/browser\/[^/]+$/.test(endpoint.pathname)) {
    throw new ConfigurationError('browserWSEndpoint must be a ws:// browser DevTools endpoint without credentials, query or fragment; wss:// is unsupported');
  }
}

function launchParams(options: LaunchOptions): MethodParams['browser.launch'] {
  const params: MethodParams['browser.launch'] = { headless: options.headless ?? true, sandbox: options.sandbox ?? true, deviceScaleFactor: null };
  for (const name of ['headless', 'sandbox'] as const) {
    if (options[name] !== undefined && typeof options[name] !== 'boolean') throw new ConfigurationError(`${name} must be a boolean`);
  }
  for (const name of ['userAgent', 'timezone'] as const) {
    if (options[name] !== undefined) {
      if (typeof options[name] !== 'string') throw new ConfigurationError(`${name} must be a string`);
      params[name] = options[name];
    }
  }
  for (const name of ['runtimeDir', 'userDataDir'] as const) {
    if (options[name] !== undefined) params[name] = pathOption(options[name], name);
  }
  if (options.viewport !== undefined) {
    const viewport = options.viewport;
    checkOptionKeys(viewport, ['width', 'height', 'deviceScaleFactor'], 'viewport');
    if (!viewport || !Number.isInteger(viewport.width) || !Number.isInteger(viewport.height) || viewport.width < 1 || viewport.height < 1 || viewport.width > 2_147_483_647 || viewport.height > 2_147_483_647) {
      throw new ConfigurationError('viewport width and height must be positive integers at most 2147483647');
    }
    if (viewport.deviceScaleFactor !== undefined && (!Number.isFinite(viewport.deviceScaleFactor) || viewport.deviceScaleFactor <= 0)) {
      throw new ConfigurationError('viewport deviceScaleFactor must be finite and positive');
    }
    params.viewportWidth = viewport.width;
    params.viewportHeight = viewport.height;
    params.deviceScaleFactor = viewport.deviceScaleFactor ?? null;
  }
  if (options.proxy !== undefined) {
    const proxy = options.proxy;
    checkOptionKeys(proxy, ['server', 'username', 'password'], 'proxy');
    let endpoint: URL;
    try {
      endpoint = new URL(proxy.server);
    } catch {
      throw new ConfigurationError('proxy.server must be an http:// or socks5:// URL with host and port');
    }
    if (!['http:', 'socks5:'].includes(endpoint.protocol) || !endpoint.hostname || !endpoint.port || endpoint.username || endpoint.password || !['', '/'].includes(endpoint.pathname) || proxy.server.includes('?') || proxy.server.includes('#')) {
      throw new ConfigurationError('proxy.server must include host and port without credentials, path, query or fragment');
    }
    const username = proxy.username ?? null;
    const password = proxy.password ?? null;
    if ((username === null) !== (password === null) || (username !== null && typeof username !== 'string') || (password !== null && typeof password !== 'string')) {
      throw new ConfigurationError('proxy credentials require both username and password strings');
    }
    params.proxy = { server: proxy.server, username, password };
  }
  return params;
}

const browserOptionKeys = ['serverPath', 'serverEnv', 'signal', 'timeoutMs', 'shutdownTimeoutMs', 'defaultTimeoutMs', 'autoSolveCloudflare'] as const;
const launchOptionKeys = [
  ...browserOptionKeys, 'executablePath', 'headless', 'sandbox', 'viewport', 'runtimeDir', 'userDataDir', 'browserCacheDir', 'download', 'onProgress', 'userAgent', 'timezone', 'proxy',
] as const;

type SessionMethod = 'browser.launch' | 'browser.connect';

interface SessionStart<M extends SessionMethod> {
  options: BrowserOptions;
  deadline: number | undefined;
  serverPath: string;
  env: NodeJS.ProcessEnv;
  method: M;
  params: MethodParams[M];
  redactionValues: readonly string[];
  runtimeDir?: string | undefined;
  expectedServerVersion?: string | undefined;
  expectedBrowserVersion?: string | undefined;
  runtimeOwner?: { transport?: SidecarTransport };
}

/** A Chrome driven through eoka-server. Start one with `Browser.launch` or attach with `Browser.connect`, and close it with `close` or `await using`. */
export class Browser implements InvokeClient {
  readonly #transport: SidecarTransport;
  readonly #sessionInfo: MethodResults['browser.launch'];
  readonly #capabilities: ReadonlySet<string>;
  readonly #shutdownTimeoutMs: number;
  #closePromise: Promise<void> | undefined;
  readonly #pageOwners = new Set<Promise<void>>();
  readonly #creationCleanupFailures: unknown[] = [];
  readonly #runtimeCleanup: Promise<void>;

  private constructor(transport: SidecarTransport, sessionInfo: MethodResults['browser.launch'], shutdownTimeoutMs: number, runtimeDir?: string) {
    this.#transport = transport;
    this.#sessionInfo = Object.freeze(sessionInfo);
    this.#capabilities = new Set(transport.hello.capabilities);
    this.#shutdownTimeoutMs = shutdownTimeoutMs;
    this.#runtimeCleanup = runtimeDir === undefined
      ? Promise.resolve()
      : transport.whenClosed().then(() => removeClosedRuntime(runtimeDir, transport), () => removeClosedRuntime(runtimeDir, transport));
    void this.#runtimeCleanup.catch(() => {});
  }

  /** Starts eoka-server and a Chrome it owns, installing the pinned Chrome when needed. */
  static async launch(options: LaunchOptions = {}): Promise<Browser> {
    checkOptionKeys(options, launchOptionKeys, 'launch');
    resolveCloudflareOptions(options.autoSolveCloudflare);
    const params = launchParams(options);
    if (options.download !== undefined && !['auto', 'never'].includes(options.download)) throw new ConfigurationError("download must be 'auto' or 'never'");
    if (options.onProgress !== undefined && typeof options.onProgress !== 'function') throw new ConfigurationError('onProgress must be a function');
    const browserCacheDir = options.browserCacheDir === undefined ? undefined : pathOption(options.browserCacheDir, 'browserCacheDir');
    const env = { ...process.env, ...options.serverEnv };
    const root = pathOption(options.runtimeDir ?? env.EOKA_RUNTIME_DIR ?? tmpdir(), 'runtimeDir');
    const scope = lifecycleScope(options);
    let runtimeDir: string | undefined;
    const runtimeOwner: { transport?: SidecarTransport } = {};
    try {
      const server = await resolveServerBinary({ serverPath: options.serverPath, env, signal: scope.options.signal });
      checkAbort(scope.options.signal);
      remainingTimeout(scope.deadline);
      const chromePath = options.executablePath ?? env.EOKA_CHROME_PATH;
      let expectedBrowserVersion: string | undefined;
      if (chromePath !== undefined) {
        params.executablePath = await accessibleExecutable(pathOption(chromePath, 'executablePath'), 'executablePath');
      } else {
        const installation = await installBrowser({
          ...(browserCacheDir === undefined ? {} : { browserCacheDir }),
          ...(options.download === undefined ? {} : { download: options.download }),
          ...(options.onProgress === undefined ? {} : { onProgress: options.onProgress }),
          ...localOptions(scope.options, scope.deadline),
          env,
        });
        params.executablePath = installation.executablePath;
        expectedBrowserVersion = installation.buildId;
      }
      checkAbort(scope.options.signal);
      remainingTimeout(scope.deadline);
      runtimeDir = await runtimeDirectory(root);
      params.runtimeDir = runtimeDir;
      const childEnv = { ...env, TMPDIR: runtimeDir, TMP: runtimeDir, TEMP: runtimeDir };
      const redactionValues = [params.proxy?.username, params.proxy?.password].filter((value): value is string => typeof value === 'string' && value.length > 0);
      return await Browser.start({
        options: scope.options, deadline: scope.deadline, serverPath: server.executablePath, env: childEnv, method: 'browser.launch', params, redactionValues,
        runtimeDir, expectedServerVersion: server.expectedServerVersion, expectedBrowserVersion, runtimeOwner,
      });
    } catch (primary) {
      const failure = lifecycleFailure(primary, scope.options.signal, scope.deadline);
      if (runtimeDir !== undefined) await removeClosedRuntime(runtimeDir, runtimeOwner.transport, failure);
      throw failure;
    } finally {
      scope.dispose();
    }
  }

  /** Starts eoka-server attached to a Chrome that is already running. Closing leaves that Chrome running. */
  static async connect(options: ConnectOptions): Promise<Browser> {
    checkOptionKeys(options, [...launchOptionKeys, 'browserWSEndpoint'], 'connect');
    validateEndpoint(options.browserWSEndpoint);
    resolveCloudflareOptions(options.autoSolveCloudflare);
    for (const name of ['executablePath', 'headless', 'sandbox', 'viewport', 'runtimeDir', 'browserCacheDir', 'download', 'onProgress', 'userDataDir', 'userAgent', 'timezone', 'proxy']) {
      if (Object.hasOwn(options, name)) throw new ConfigurationError(`connect does not accept the launch option ${name}`);
    }
    const scope = lifecycleScope(options);
    try {
      const env = { ...process.env, ...options.serverEnv };
      const server = await resolveServerBinary({ serverPath: options.serverPath, env, signal: scope.options.signal });
      return await Browser.start({
        options: scope.options, deadline: scope.deadline, serverPath: server.executablePath, env, method: 'browser.connect',
        params: { wsEndpoint: options.browserWSEndpoint }, redactionValues: [options.browserWSEndpoint], expectedServerVersion: server.expectedServerVersion,
      });
    } catch (primary) {
      throw lifecycleFailure(primary, scope.options.signal, scope.deadline);
    } finally {
      scope.dispose();
    }
  }

  private static async start<M extends SessionMethod>(request: SessionStart<M>): Promise<Browser> {
    const { options, deadline, serverPath, env, method, redactionValues, runtimeDir, expectedServerVersion, expectedBrowserVersion, runtimeOwner } = request;
    let { params } = request;
    const cloudflare = resolveCloudflareOptions(options.autoSolveCloudflare);
    checkAbort(options.signal);
    const transport = await SidecarTransport.start({
      serverPath,
      env,
      redactionValues,
      ...localOptions(options, deadline),
      ...(options.shutdownTimeoutMs === undefined ? {} : { shutdownTimeoutMs: options.shutdownTimeoutMs }),
      ...(options.defaultTimeoutMs === undefined ? {} : { defaultTimeoutMs: options.defaultTimeoutMs }),
      ...(runtimeOwner === undefined ? {} : { onTransport: (transport: SidecarTransport) => { runtimeOwner.transport = transport; } }),
    });
    try {
      if (expectedServerVersion !== undefined && transport.hello.serverVersion !== expectedServerVersion) {
        throw new ProtocolError(`Packaged server version mismatch: expected ${expectedServerVersion}, received ${transport.hello.serverVersion}`, { requestState: 'acknowledged' });
      }
      if (cloudflare !== undefined) {
        if (!transport.hasCapability('cloudflareAutoSolve')) throw new ConfigurationError('autoSolveCloudflare requires a server with the cloudflareAutoSolve capability');
        params = { ...params, autoSolveCloudflare: cloudflare };
      }
      const sessionOptions = localOptions(options, deadline);
      if (sessionOptions.timeoutMs === undefined && options.defaultTimeoutMs != null) sessionOptions.timeoutMs = Math.max(options.defaultTimeoutMs, defaultCallTimeoutMs);
      const session = await transport.invoke(method, params, sessionOptions);
      if (!session || !['owned', 'borrowed'].includes(session.ownership) || typeof session.browserVersion !== 'string' || !session.browserVersion.trim() || (method === 'browser.connect' && session.ownership !== 'borrowed')) {
        throw new ProtocolError('Invalid browser session ownership or browserVersion', { requestState: 'acknowledged' });
      }
      if (expectedBrowserVersion !== undefined && session.browserVersion !== expectedBrowserVersion && session.browserVersion !== `Chrome/${expectedBrowserVersion}` && session.browserVersion !== `HeadlessChrome/${expectedBrowserVersion}`) {
        throw new ProtocolError(`Managed browser version mismatch: expected ${expectedBrowserVersion}, received ${session.browserVersion}`, { requestState: 'acknowledged' });
      }
      checkAbort(options.signal, 'acknowledged');
      return new Browser(transport, session, options.shutdownTimeoutMs ?? 45_000, runtimeDir);
    } catch (primary) {
      try {
        await transport.close();
      } catch (cleanup) {
        throw new EokaAggregateError([primary, cleanup], 'Browser lifecycle failed and sidecar cleanup failed; browser cleanup may be uncertain');
      }
      throw primary;
    }
  }

  /** The server's handshake: protocol version, methods, capabilities and limits. */
  get hello(): MethodResults['server.hello'] { return this.#transport.hello; }
  /** What the server reported when the browser session started. */
  get sessionInfo(): MethodResults['browser.launch'] { return this.#sessionInfo; }
  /** `"owned"` when eoka started Chrome (closing stops it), `"borrowed"` when it attached. */
  get ownership(): MethodResults['browser.launch']['ownership'] { return this.#sessionInfo.ownership; }
  /** Chrome's version string. */
  get browserVersion(): string { return this.#sessionInfo.browserVersion; }

  /** Whether the server offers a protocol method. */
  supports(method: string): boolean { return this.#transport.supports(method); }
  /** Whether the server advertises a capability, such as `nativeRecording`. */
  hasCapability(name: string): boolean { return this.#capabilities.has(name); }

  /** Sends a raw protocol request. Prefer the typed methods. */
  invoke<M extends MethodName>(method: M, params: MethodParams[M], options?: CallOptions): Promise<MethodResults[M]> {
    try {
      checkCallOptions(options, method);
    } catch (error) {
      return Promise.reject(error);
    }
    return this.#transport.invoke(method, params, options);
  }

  /** A `Page` for an existing tab ID. `await using` on it closes that tab. */
  page(id: string): Page { return new Page(this, id); }
  /** A handle on an operation by ID. */
  operation(id: string): Operation { return new Operation(this, id); }
  /** A handle on a recording by ID. */
  recording(id: string): Recording { return new Recording(this, id); }

  /** Every open tab with its URL and title. */
  async tabs(options?: CallOptions): Promise<TabInfo[]> {
    return (await this.invoke('browser.tabs', {}, options)).tabs.map(tab => ({ id: tab.id, title: tab.title, url: tab.url }));
  }

  /** A `Page` for every open tab. */
  async pages(options?: CallOptions): Promise<Page[]> {
    return (await this.tabs(options)).map(tab => this.page(tab.id));
  }

  /** The operations the server remembers, newest first. */
  async operations(options: OperationListOptions = {}): Promise<OperationRecord[]> {
    return listOperations(this, options);
  }

  /** Opens a new tab, at `url` when given, and resolves once it loads. */
  newPage(url?: string, options: PerformOptions = {}): Promise<Page> {
    const result = this.createPage(url, options);
    const owner = result.then(
      () => { this.#pageOwners.delete(owner); },
      () => { this.#pageOwners.delete(owner); },
    );
    this.#pageOwners.add(owner);
    return result;
  }

  private async createPage(url: string | undefined, options: PerformOptions): Promise<Page> {
    checkOptionKeys(options, ['operationId', 'signal', 'expect', 'timeoutMs', 'missingTargetMs', 'destination', 'waitForTarget'], 'newPage', options?.operationId);
    if (url !== undefined && (typeof url !== 'string' || !url.trim())) throw new ConfigurationError('newPage URL must be a nonempty string');
    validateTimeout(options.timeoutMs, 'timeoutMs');
    const deadline = options.timeoutMs === undefined ? undefined : performance.now() + options.timeoutMs;
    const tracked = this.#transport.invokeTracked('browser.new_page', {}, localOptions(options, deadline));
    let result: MethodResults['browser.new_page'];
    try {
      result = await tracked.result;
    } catch (primary) {
      if (primary instanceof Error && 'requestState' in primary && primary.requestState === 'not_sent') throw primary;
      const cleanup = this.cleanupAbandonedCreation(tracked.completion);
      try {
        await cleanup;
      } catch (failure) {
        this.#creationCleanupFailures.push(failure);
        throw new EokaAggregateError([primary, failure], 'New page creation failed and late-created-tab cleanup failed');
      }
      throw primary;
    }
    const page = this.page(result.pageId);
    try {
      if (url !== undefined) await page.goto(url, { ...options, ...localOptions(options, deadline) });
      checkAbort(options.signal, 'acknowledged');
      return page;
    } catch (primary) {
      try {
        const cleanup = await this.#transport.invokeCleanup('browser.close_tab', { pageId: page.id }, { timeoutMs: this.#shutdownTimeoutMs });
        if (cleanup.cleanupError) throw new TransportError('CleanupFailed', 'Created tab was closed but input cleanup failed', { data: cleanup });
      } catch (cleanup) {
        throw new EokaAggregateError([primary, cleanup], 'New page failed and created-tab cleanup failed');
      }
      throw primary;
    }
  }

  private async cleanupAbandonedCreation(completion: Promise<MethodResults['browser.new_page']>): Promise<void> {
    const deadline = performance.now() + this.#shutdownTimeoutMs;
    let timer: NodeJS.Timeout | undefined;
    let timedOut = false;
    try {
      const result = await Promise.race([
        completion,
        new Promise<never>((_, reject) => {
          timer = setTimeout(() => {
            timedOut = true;
            reject(new TransportError('CleanupUncertain', 'Abandoned page creation did not return its page ID within the cleanup deadline; a borrowed browser may retain the unknown tab'));
          }, this.#shutdownTimeoutMs);
        }),
      ]);
      const cleanup = await this.#transport.invokeCleanup('browser.close_tab', { pageId: result.pageId }, { timeoutMs: remainingTimeout(deadline) ?? this.#shutdownTimeoutMs });
      if (cleanup.cleanupError) throw new TransportError('CleanupFailed', 'Late-created tab was closed but input cleanup failed', { data: cleanup });
    } catch (cause) {
      const uncertainty = new TransportError('CleanupUncertain', 'Could not establish cleanup of an abandoned page creation', { cause });
      if (timedOut) {
        try {
          await this.#transport.close();
        } catch (cleanup) {
          throw new EokaAggregateError([uncertainty, cleanup], 'Abandoned page creation and sidecar cleanup remain uncertain');
        }
      }
      throw uncertainty;
    } finally {
      clearTimeout(timer);
    }
  }

  /**
   * Closes the browser session and eoka-server; stops Chrome when eoka started
   * it. A clean shutdown gets `shutdownTimeoutMs` (default 45000) before the
   * process is stopped. Calling it again returns the first call's promise, so
   * every caller sees the same result.
   */
  close(): Promise<void> {
    this.#closePromise ??= withCallSite(this.close, async () => {
      this.#transport.quiesce();
      await Promise.all(this.#pageOwners);
      let transportFailure: unknown;
      try {
        await this.#transport.close();
      } catch (failure) {
        transportFailure = failure;
      }
      let runtimeFailure: unknown;
      try {
        await this.#runtimeCleanup;
      } catch (failure) {
        runtimeFailure = failure;
      }
      const failures = [...this.#creationCleanupFailures];
      if (transportFailure !== undefined) failures.unshift(transportFailure);
      if (runtimeFailure !== undefined) failures.push(runtimeFailure);
      if (failures.length === 1 && this.#creationCleanupFailures.length === 0 && runtimeFailure === undefined) throw transportFailure;
      if (failures.length) throw new EokaAggregateError(failures, 'Browser disposal includes resource cleanup failures');
    });
    return this.#closePromise;
  }

  /** Closes the browser, for `await using`. */
  [Symbol.asyncDispose](): Promise<void> { return this.close(); }
}

traceCallSites(Browser);
traceCallSites(Browser.prototype, ['close']);
