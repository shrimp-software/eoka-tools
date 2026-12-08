import {
  Browser,
  ConfigurationError,
  EokaError,
  InstallationError,
  Operation,
  OperationError,
  Page,
  Recording,
  RecordingError,
  methodNames,
  protocolVersion,
  installBrowser,
  css,
  label,
  placeholder,
  role,
  text,
  expectAll,
  expectText,
  expectURLContains,
  expectVisible,
} from "@cbxss/eoka";
import { SidecarTransport, releaseManifest, selectPlatform, type ReleaseManifest } from "@cbxss/eoka/internal";
import type {
  Action,
  Receipt,
  CallOptions,
  ConnectOptions,
  ErrorDetails,
  Expectation,
  InvokeClient,
  BrowserInstallation,
  InstallBrowserOptions,
  InstallProgress,
  PlatformId,
  JsonValue,
  LaunchOptions,
  LocatorObject,
  MethodResults,
  OperationRecord,
  PageBlocker,
  PerformOptions,
  WaitOptions,
  Artifact,
  ScreenshotOptions,
  ScreenshotFileOptions,
  RecordOptions,
  RecordingRecord,
  RecordingFailure,
  RecordingState,
  CaptchaInjection,
  MouseButton,
  MouseButtonOptions,
  SolveCaptchaOptions,
  SolveTurnstileOptions,
  TextClickOptions,
  TurnstileResult,
} from "@cbxss/eoka";
import type { ActionOptions as WireActionOptions, MethodName, MethodParams, ProtocolResponse, ServerError } from "@cbxss/eoka/protocol";
import { protocolVersion as wireVersion } from "@cbxss/eoka/protocol";

export const launchOptions: LaunchOptions = {
  serverPath: "/opt/eoka/eoka-server",
  executablePath: "/opt/chrome/chrome",
  sandbox: true,
  viewport: { width: 1024, height: 768, deviceScaleFactor: 1 },
  defaultTimeoutMs: 60000,
};
export const managedLaunchOptions: LaunchOptions = {
  browserCacheDir: "/opt/eoka/cache",
  download: "never",
  runtimeDir: "/tmp/eoka",
  sandbox: true,
  onProgress: (progress: InstallProgress) => { void progress.downloadedBytes; },
};
export const installOptions: InstallBrowserOptions = {
  browserCacheDir: "/opt/eoka/cache",
  download: "never",
  timeoutMs: 300000,
  signal: new AbortController().signal,
};
export async function prepareBrowser(): Promise<BrowserInstallation> {
  return installBrowser(installOptions);
}
export const manifest: ReleaseManifest = releaseManifest;
export const platform: PlatformId = selectPlatform("linux", "x64", "2.35");
export const connectOptions: ConnectOptions = {
  serverPath: "/opt/eoka/eoka-server",
  browserWSEndpoint: "ws://127.0.0.1:9222/devtools/browser/example",
  defaultTimeoutMs: null,
};
export const locator: LocatorObject = { query: { kind: "css", selector: "#name" } };
export const expectation: Expectation = { kind: "value", target: locator, value: "Ada" };
export const action: Action = { kind: "fill", target: locator, value: "Ada" };
export const actionOptions: PerformOptions = { expect: expectation, timeoutMs: 5000, destination: "current", waitForTarget: true };
export const wireActionOptions: WireActionOptions = { expect: { kind: "value", target: { query: { kind: "css", selector: "#name" }, frame_id: "F1" }, value: "Ada" } };
export const performOptions: PerformOptions = {
  operationId: "7f2e1450-f1bd-4a5e-b111-215a5d873e26",
  expect: expectVisible(label("Name")),
  timeoutMs: 6000,
  missingTargetMs: 2000,
  destination: "current",
  waitForTarget: true,
};
export const reusedOptions: PerformOptions[] = [{ expect: expectAll(expectURLContains("/done"), expectText("#status", "Saved")) }, { expect: expectation }];
export const waitOptions: WaitOptions = { timeoutMs: 2000 };
export const callOptions: CallOptions = { signal: new AbortController().signal, timeoutMs: 2000 };
export const details: ErrorDetails = { operationId: performOptions.operationId! };
export const wireError: ServerError = { code: "InvalidParams", message: "Invalid request" };
export const response: ProtocolResponse<"eval"> = { id: 1, result: { answer: 42 } };

export function describeBlocker(error: EokaError): string | undefined {
  const blocker: PageBlocker | undefined = error.blocker;
  if (blocker?.kind === "dialog") {
    const dialogType: string = blocker.dialogType;
    const text: string = blocker.message;
    return `${dialogType} "${text}" on ${blocker.url} for ${blocker.elapsedMs} ms`;
  }
  if (blocker?.kind === "navigation") {
    const url: string | null | undefined = blocker.url;
    const elapsedMs: number = blocker.elapsedMs;
    return `${url ?? "a navigation"} pending for ${elapsedMs} ms`;
  }
  return undefined;
}
export const blockedDetails: ErrorDetails = { blocker: { kind: "navigation", elapsedMs: 6500 } };

export async function useClient<M extends MethodName>(client: InvokeClient, method: M, params: MethodParams[M]): Promise<MethodResults[M]> {
  return client.invoke(method, params, callOptions);
}

export async function usePage(page: Page): Promise<{ receipt: Receipt; record: OperationRecord; evaluation: MethodResults["eval"] }> {
  const receipt = await page.fill(locator, "Ada", performOptions);
  const operation: Operation = await page.perform(action, { ...performOptions, expect: expectation });
  const record = await operation.wait(waitOptions);
  await operation.get(callOptions);
  await page.operation(operation.id).get(callOptions);
  const evaluation = await page.invoke("eval", { pageId: page.id, code: "()=>({ answer: 42 })", function: true });
  const sum: number = await page.evaluate((a: number, b: number) => a + b, [2, 3]);
  const awaited: { answer: number } = await page.evaluate(async () => ({ answer: 42 }), [], callOptions);
  const dynamic: JsonValue = await page.evaluate("()=>({ answer: 42 })");
  const stamped: string = await page.evaluate(() => new Date());
  const dropped: { kept: number } = await page.evaluate(() => ({ kept: 1, skipped: undefined, run: () => 1 }));
  await page.execute(() => undefined);
  await page.execute("(value)=>{ void value; }", [sum]);
  void [awaited, dynamic];
  const bounded = await page.fetchBounded("/text", { maxBytes: 8192 });
  const retainedBytes: number = bounded.bytesRead;
  const omission: string | null | undefined = bounded.bodyOmitted;
  void [retainedBytes, omission];
  return { receipt, record, evaluation };
}
export const textClickOptions: TextClickOptions = { exact: true, expect: expectation, timeoutMs: 5000 };
export const mouseButton: MouseButton = "right";
export const mouseButtonOptions: MouseButtonOptions = { button: mouseButton, ...callOptions };
export const turnstileOptions: SolveTurnstileOptions = { timeoutMs: 60000 };
export const captchaOptions: SolveCaptchaOptions = { apiKey: "key", websiteUrl: "https://example.com/", websiteKey: "site", enterprisePayload: { s: "token" }, timeoutMs: 180000 };

export async function useInputHelpers(page: Page): Promise<{ receipts: Receipt[]; turnstile: TurnstileResult; injection: CaptchaInjection }> {
  const receipts: Receipt[] = [
    await page.clickText("Sign in", textClickOptions),
    await page.humanClick("#submit", { ...performOptions, expect: expectation }),
    await page.humanClick(locator, { expect: expectation }),
    await page.doubleClick(css("#row"), { expect: { kind: "visible", target: role("dialog", { name: "Edit" }) } }),
    await page.upload(label("Avatar"), "./avatar.png"),
    await page.focus(placeholder("Search")),
    await page.scrollIntoView(text("Footer", { exact: true })),
    await page.back(),
    await page.forward(performOptions),
    await page.reload(),
    await page.humanClickText("Next", { expect: expectation }),
    await page.humanFill("#name", "Ada"),
    await page.humanFill(locator, "Ada", performOptions),
  ];
  await page.mouseMove(10, 20);
  await page.mouseDown(10, 20, mouseButtonOptions);
  await page.mouseUp(10, 20);
  await page.keyDown("Shift", callOptions);
  await page.keyUp("Shift");
  await page.releaseAllInputs(callOptions);
  const turnstile = await page.solveTurnstile(turnstileOptions);
  await page.solveTurnstile({ timeoutMs: 5000 });
  const injection = await page.solveCaptcha(captchaOptions);
  const updated: number = injection.updatedCount;
  const agent: string | undefined = injection.solverUserAgent;
  void [updated, agent];
  return { receipts, turnstile, injection };
}

export const screenshotOptions: ScreenshotOptions = { format: "jpeg", quality: 80, clip: { x: 0, y: 0, width: 640, height: 360 } };
export const screenshotFileOptions: ScreenshotFileOptions = { path: "./captures/page.webp", format: "webp", fullPage: true, ...callOptions };
export const recordOptions: RecordOptions = { path: "./captures/session.mp4", fps: 30, maxWidth: 1280, maxHeight: 720, ...callOptions };

export async function useCapture(browser: Browser, page: Page): Promise<Artifact> {
  const image: Buffer = await page.screenshot({ ...screenshotOptions, ...callOptions });
  const legacyImage: Buffer = await page.screenshot(callOptions);
  const screenshot: Artifact = await page.screenshotToFile(screenshotFileOptions);
  const recording: Recording = await page.record(recordOptions);
  const record: RecordingRecord = await recording.status(callOptions);
  const state: RecordingState = record.state;
  const failure: RecordingFailure | null | undefined = record.failure;
  const completed: Artifact = await recording.stop(callOptions);
  const recovered: Recording = browser.recording(recording.id);
  const terminal: RecordingRecord = await recovered.cancel(callOptions);
  const evidence = new RecordingError("RecordingFailed", "Retained evidence", recording.id, terminal);
  const partial: string | undefined = evidence.partialPath;
  void [image, legacyImage, screenshot, state, failure, partial];
  return completed;
}


export async function useBrowser(): Promise<void> {
  const browser = await Browser.launch(launchOptions);
  try {
    const page: Page = await browser.newPage("https://example.com/", { timeoutMs: 15000 });
    const receipt: Receipt = await page.goto("https://example.com/", { timeoutMs: 15000 });
    const supported: boolean = browser.supports("eval");
    const ownership: "owned" | "borrowed" = browser.ownership;
    const records: OperationRecord[] = await browser.operations();
    const satisfied: boolean = receipt.alreadySatisfied;
    const errorCode: string | undefined = records[0]?.errorCode;
    void [satisfied, errorCode];
    void [receipt, supported, ownership, records];
  } finally {
    await browser.close();
  }
}

export function runConsumer() {
  if (protocolVersion.major !== wireVersion.major || !methodNames.includes("eval")) {
    throw new Error("Generated protocol exports disagree");
  }
  const error = new InstallationError("BrowserNotInstalled", "Offline cache is not prepared", details);
  if (!(error instanceof EokaError)) throw new Error("Public errors do not share EokaError");
  return {
    protocol: protocolVersion,
    runtimeExports: [Browser, Page, Operation, OperationError, Recording, RecordingError, SidecarTransport, ConfigurationError, InstallationError, installBrowser].map((value) => value.name),
    error: { code: error.code, operationId: error.operationId },
  };
}
