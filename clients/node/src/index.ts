export { Browser } from "./browser.js";
export type { BrowserOptions, LaunchOptions, ConnectOptions } from "./browser.js";
export type { CloudflareOptions } from "./cloudflare.js";
export { installBrowser } from "./browser-install.js";
export type { InstallBrowserOptions, InstallProgress, BrowserInstallation } from "./browser-install.js";
export { InstallationError } from "./install-errors.js";
export { releaseManifest } from "./release.js";
export type {
  ReleaseManifest,
  ChromeRelease,
  ChromePlatformRelease,
  ServerRelease,
  ServerPlatformRelease,
} from "./release.js";
export { detectPlatform, selectPlatform } from "./platform.js";
export type { PlatformId } from "./platform.js";
export { Page } from "./page.js";
export { css, text, label, placeholder, role, locator, expectation } from "./locators.js";
export {
  expectText, expectTextContains, expectURL, expectURLContains, expectValue, expectVisible, expectHidden,
  expectFocused, expectEnabled, expectChecked, expectSelected, expectDocumentReady, expectDownloadStarted, expectAll,
} from "./expectations.js";
export type { LocatorInput, LocatorObject, ExactOptions, RoleOptions } from "./locators.js";
export type { CatalogOperations, CatalogMethod, CatalogInput } from "./generated/catalog.js";
export type {
  ActionOptions,
  PageFunction,
  PerformOptions,
  ExpectingOptions,
  InputOptions,
  PageWaitOptions,
  AgentStepOptions,
  AgentObserveOptions,
  FetchOptions,
  BoundedFetchOptions,
  FetchResult,
  BoundedFetchResult,
  ScreenshotFile,
  ViewportOptions,
  ScreenshotOptions,
  ScreenshotFileOptions,
  RecordOptions,
  ShadowClickResult,
  TurnstileResult,
  SolveTurnstileOptions,
  SolveCaptchaOptions,
  CaptchaInjection,
  MouseButton,
  MouseButtonOptions,
  TextClickOptions,
  ScriptSaveOptions,
  ScriptRunOptions,
  ScriptSaveResult,
  ScriptRunResult,
  ScriptTrace,
} from "./page.js";
export { Operation, OperationError } from "./operations.js";
export type { WaitOptions } from "./operations.js";
export { Recording, RecordingError } from "./recording.js";
export { SidecarTransport } from "./transport.js";
export type { SidecarStartOptions } from "./transport.js";
export {
  EokaError,
  ConfigurationError,
  TransportError,
  ProtocolError,
  ServerOperationError,
  ScriptRunError,
  isEokaError,
} from "./errors.js";
export type { ClientErrorCode, EokaErrorCode, ErrorDetails, RequestState } from "./errors.js";
export type { CallOptions, InvokeClient } from "./client.js";
export { protocolVersion, methodNames } from "./generated/protocol.js";
export type {
  Action,
  ActionOutcome,
  ActionReceipt,
  AgentAction,
  AgentMode,
  AgentObservation,
  AgentStepResult,
  BrowserState,
  Artifact,
  ArtifactContainer,
  ScreenshotClip,
  ScreenshotFormat,
  RecordingRecord,
  RecordingState,
  RecordingFailure,
  RecordingFailureStage,
  DispatchState,
  Destination,
  InputMode,
  DetailCode,
  ErrorCode,
  ErrorData,
  ErrorDetail,
  Expectation,
  HelloParams,
  HelloResult,
  LocatorQuery,
  LocatorSpec,
  MethodName,
  MethodParams,
  MethodResults,
  OperationRecord,
  OperationState,
  PageBlocker,
  ProtocolRequest,
  ProtocolResponse,
  ProtocolVersion,
  ServerError,
  TransportLimits,
} from "./generated/protocol.js";
