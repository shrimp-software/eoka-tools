export { Browser } from "./browser.js";
export type { BrowserOptions, LaunchOptions, ConnectOptions } from "./browser.js";
export type { CloudflareOptions } from "./cloudflare.js";
export { installBrowser } from "./browser-install.js";
export type { InstallBrowserOptions, InstallProgress, BrowserInstallation } from "./browser-install.js";
export { InstallationError } from "./install-errors.js";
export type { PlatformId } from "./platform.js";
export { Page } from "./page.js";
export { css, text, label, placeholder, role, locator, nth, inFrame, expectation } from "./locators.js";
export {
  expectText, expectTextContains, expectURL, expectURLContains, expectValue, expectVisible, expectHidden,
  expectFocused, expectEnabled, expectChecked, expectSelected, expectDocumentReady, expectDownloadStarted, expectAll,
} from "./expectations.js";
export type { LocatorInput, LocatorObject, ExactOptions, RoleOptions } from "./locators.js";
export type { CatalogOperations, CatalogMethod, CatalogInput, Declared } from "./generated/catalog.js";
export type {
  PageFunction,
  JsonValue,
  Jsonified,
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
} from "./page.js";
export { Operation, OperationError } from "./operations.js";
export type {
  Receipt, OperationRecord, ErrorDetail, ErrorContext, AgentObservation, AgentStepResult, AgentControl, AgentPage, AgentFrame, AgentTab, FrameInfo, TabInfo,
  ScriptRunResult, ScriptTrace, StepStatus, ScriptTraceStep, ScriptStepSummary, ScriptFailedStep,
} from "./records.js";
export type { WaitOptions } from "./operations.js";
export { Recording, RecordingError } from "./recording.js";
export {
  EokaError,
  ConfigurationError,
  TransportError,
  ProtocolError,
  ServerOperationError,
  ScriptRunError,
  EokaAggregateError,
  isEokaError,
} from "./errors.js";
export type { ClientErrorCode, EokaErrorCode, ErrorClass, ErrorDetails, RequestState } from "./errors.js";
export type { CallOptions, InvokeClient } from "./client.js";
export { protocolVersion, methodNames } from "./generated/protocol.js";
export type {
  Action,
  ActionOutcome,
  AgentAction,
  AgentMode,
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
  Expectation,
  HelloParams,
  HelloResult,
  LocatorQuery,
  LocatorSpec,
  MethodName,
  MethodParams,
  MethodResults,
  OperationState,
  PageBlocker,
  ProtocolRequest,
  ProtocolResponse,
  ProtocolVersion,
  ServerError,
  TransportLimits,
} from "./generated/protocol.js";
