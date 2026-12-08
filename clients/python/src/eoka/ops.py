# Generated from the eoka operation catalog by clients/node/scripts/generate-protocol.mjs. Do not edit.
"""Every eoka catalog operation (the operations of the eoka CLI) as a typed method on one page.

Get one from `page.ops`. Inputs are keyword arguments and results are the wire-shaped
`TypedDict` types below. Prefer the verified `Page` methods where one exists: catalog
actions return their operation record without verifying the outcome.
"""

from __future__ import annotations

from typing import TYPE_CHECKING, Any, Literal, NotRequired, Protocol, TypedDict, cast

if TYPE_CHECKING:
    from ._expectations import Expectation

__all__ = [
    "METHODS",
    "Operations",
    "SyncOperations",
    "FrameContext",
    "PageContext",
    "ErrorContext",
    "ErrorDetail",
    "ActionReceipt",
    "ActionResult",
    "CaptchaDatadomeResult",
    "CaptchaDetection",
    "ClickAfter",
    "CaptchaInjectResult",
    "CaptchaTurnstileResult",
    "ShadowClick",
    "ConsoleEntry",
    "CookiePartition",
    "Cookie",
    "DownloadResult",
    "DownloadRecord",
    "StorageDump",
    "Viewport",
    "PageError",
    "Existence",
    "FetchedResponse",
    "FrameSummary",
    "AttributeValue",
    "PageInfo",
    "InterceptRuleSummary",
    "InterceptLogRecord",
    "ScriptPolicy",
    "NetworkMeta",
    "NetworkCleared",
    "NetworkExport",
    "NetworkBodySummary",
    "NetworkLogEntry",
    "NetworkCompactEntry",
    "NetworkLogFilters",
    "NetworkLog",
    "NetworkStatus",
    "NetworkRecording",
    "NetworkRequestDetail",
    "NetworkResponseDetail",
    "NetworkEntryDetail",
    "NetworkBody",
    "NetworkRequestDetail2",
    "NetworkResponseDetail2",
    "NetworkEntryDetail2",
    "NetworkShow",
    "NetworkMatch",
    "ElementBox",
    "ObservedElement",
    "StructuredObservation",
    "ScreenshotClip",
    "InlineScreenshot",
    "ScreenshotFile",
    "ScriptClearResult",
    "ScriptFailedStep",
    "AgentControl",
    "AgentTab",
    "AgentObservation",
    "ScriptStepSummary",
    "ScriptRunResult",
    "ScriptSaveResult",
    "ScriptTraceStepVariant1",
    "ScriptFrame",
    "ScriptTraceStepVariant2",
    "ScriptTrace",
    "SpaInfo",
    "WasmMemory",
]

METHODS: tuple[str, ...] = (
    "back",
    "captcha.datadome",
    "captcha.detect",
    "captcha.inject",
    "captcha.turnstile",
    "clear_cookies",
    "click",
    "click_shadow",
    "clone_from",
    "console",
    "content",
    "cookies",
    "delete_cookie",
    "dialog.accept",
    "dialog.dismiss",
    "double_click",
    "download.cancel",
    "download.get",
    "download.list",
    "download.start",
    "download.wait",
    "dump_storage",
    "emulate",
    "errors",
    "eval",
    "exec",
    "exists",
    "fake_camera",
    "fetch",
    "fill",
    "find",
    "forward",
    "frame_eval",
    "frames",
    "get_attribute",
    "get_text",
    "headers",
    "hover",
    "info",
    "intercept.add",
    "intercept.list",
    "intercept.log",
    "intercept.remove",
    "js.allow",
    "js.block",
    "js.list",
    "js.mode",
    "js.remove",
    "key",
    "key.down",
    "key.up",
    "load_state",
    "mouse.down",
    "mouse.move",
    "mouse.up",
    "network.clear",
    "network.export",
    "network.log",
    "network.record.start",
    "network.record.status",
    "network.record.stop",
    "network.show",
    "network.wait",
    "observe",
    "open",
    "release_all_inputs",
    "reload",
    "save_state",
    "screenshot",
    "script.clear",
    "script.run",
    "script.save",
    "script.show",
    "scroll",
    "select",
    "set_cookie",
    "set_storage",
    "snapshot",
    "spa.info",
    "spa.navigate",
    "storage",
    "text",
    "wait",
    "wasm.find",
    "wasm.info",
    "wasm.read",
    "wasm.write",
)
"""Every catalog method this module was generated against, for `Page.invoke`."""


class _AsyncPage(Protocol):
    async def invoke(self, method: str, params: dict[str, Any] | None = None, *, timeout: float | None = None) -> Any: ...


class _SyncPage(Protocol):
    def invoke(self, method: str, params: dict[str, Any] | None = None, *, timeout: float | None = None) -> Any: ...


def _params(fields: dict[str, Any]) -> dict[str, Any]:
    return {key: value for key, value in fields.items() if value is not None}


class FrameContext(TypedDict):
    """Part of a catalog operation's result."""

    headings: list[str]
    messages: list[str]
    text_excerpt: str
    title: str
    truncated: bool
    url: str


class PageContext(TypedDict):
    """Part of a catalog operation's result."""

    frames: NotRequired[list[FrameContext]]
    headings: list[str]
    messages: list[str]
    ready_state: str
    tab_id: str
    text_excerpt: str
    title: str
    truncated: bool
    url: str


class ErrorContext(TypedDict):
    """Part of a catalog operation's result."""

    action_status: NotRequired[Literal["not_attempted", "may_have_executed"] | None]
    download_id: NotRequired[str | None]
    operation_id: NotRequired[str | None]
    page: NotRequired[PageContext | None]
    phase: NotRequired[str | None]


class ErrorDetail(TypedDict):
    """Part of a catalog operation's result."""

    code: str
    context: NotRequired[ErrorContext | None]
    hint: NotRequired[str | None]
    message: str
    retryable: NotRequired[bool | None]


class ActionReceipt(TypedDict):
    """Evidence about an action, deliberately excluding input values and page text."""

    action: str
    """Action kind, without submitted values."""
    already_satisfied: bool
    """Whether the intrinsic result required no mutation."""
    cleanup_pending: bool
    """Whether input release is continuing after return."""
    destination_target_id: NotRequired[str | None]
    """Page that satisfied the completion expectation, if known."""
    dispatch: Literal["not_sent", "may_have_been_sent", "acknowledged"]
    """Evidence about primary command dispatch."""
    download_guid: NotRequired[str | None]
    """Native GUID observed for a download expectation."""
    effect: NotRequired[str | None]
    """What a click without an expectation visibly did in a short window after
    dispatch: `navigation`, `new_tab`, `download`, `form_submit`,
    `same_document_navigation`, `value_change`, `dom_change` or `none`. A hint for
    exploration, never proof of completion; absent otherwise.
    """
    elapsed_ms: int
    """Elapsed wall-clock time in milliseconds."""
    finished_at_ms: int
    """Unix time when this receipt was produced, in milliseconds."""
    outcome: Literal["not_dispatched", "outcome_unknown", "verified_complete"]
    """Conservative classification of the result."""
    preparation_may_have_executed: bool
    """Whether focus, scrolling, or other preparatory input may have run."""
    started_at_ms: int
    """Unix time at admission, in milliseconds."""
    target_id: str
    """Chrome target identifier."""
    verification: NotRequired[str | None]
    """Kind of completion evidence observed, without sensitive values."""


class ActionResult(TypedDict):
    """Part of a catalog operation's result."""

    action: str
    dispatch_intent: bool
    error: NotRequired[ErrorDetail | None]
    error_code: NotRequired[str | None]
    finished_at_ms: NotRequired[int | None]
    id: str
    outcome: Literal["not_dispatched", "outcome_unknown", "verified_complete"]
    """Whether completion is proven, uncertain, or undispatched."""
    preparation_intent: bool
    receipt: NotRequired[ActionReceipt | None]
    runtime_id: str
    started_at_ms: int
    state: Literal["running", "finished", "interrupted", "expired"]
    status: Literal["running", "verified_complete", "not_dispatched", "outcome_unknown"]
    target_id: str


class CaptchaDatadomeResult(TypedDict):
    """Part of a catalog operation's result."""

    elapsed_ms: int
    outcome: Literal["challenge_cleared", "not_present", "blocked", "ip_banned", "failed"]
    tab_id: str


class CaptchaDetection(TypedDict):
    """Part of a catalog operation's result."""

    detected: bool
    sitekey: NotRequired[str | None]
    type: NotRequired[str | None]


class ClickAfter(TypedDict):
    """Part of a catalog operation's result."""

    clicked: str
    target: str


class CaptchaInjectResult(TypedDict):
    """Part of a catalog operation's result."""

    callbacks: list[str]
    click_after: NotRequired[ClickAfter | None]
    created: list[str]
    errors: list[str]
    kind: str
    next_action: NotRequired[str | None]
    solverUserAgent: NotRequired[str | None]
    updated_count: int


class CaptchaTurnstileResult(TypedDict):
    """Part of a catalog operation's result."""

    clicks: int
    elapsed_ms: int
    tab_id: str


class ShadowClick(TypedDict):
    """Part of a catalog operation's result."""

    frame_id: str
    selector: str
    x: float
    y: float


class ConsoleEntry(TypedDict):
    """Part of a catalog operation's result."""

    level: Literal["log", "warn", "error", "info", "debug"]
    text: str
    ts: int


class CookiePartition(TypedDict):
    """Part of a catalog operation's result."""

    hasCrossSiteAncestor: NotRequired[bool]
    topLevelSite: str


class Cookie(TypedDict):
    """Part of a catalog operation's result."""

    domain: str
    expires: NotRequired[float | None]
    httpOnly: bool
    name: str
    partitionKey: NotRequired[CookiePartition | None]
    path: str
    sameSite: NotRequired[str | None]
    secure: bool
    value: str


class DownloadResult(TypedDict):
    """Part of a catalog operation's result."""

    completion: NotRequired[str | None]
    created_at_ms: int
    error: NotRequired[ErrorDetail | None]
    id: str
    native_complete: NotRequired[bool]
    native_guid: NotRequired[str | None]
    output: str
    published_path: NotRequired[str | None]
    received_bytes: int
    sha256: NotRequired[str | None]
    source_url: NotRequired[str | None]
    staging_path: NotRequired[str | None]
    state: Literal["pending", "downloading", "verifying", "completed", "canceled", "failed"]
    suggested_filename: NotRequired[str | None]
    tab_id: str
    total_bytes: NotRequired[int | None]
    updated_at_ms: int


class DownloadRecord(TypedDict):
    """Part of a catalog operation's result."""

    created_at_ms: int
    error: NotRequired[ErrorDetail | None]
    id: str
    native_complete: NotRequired[bool]
    native_guid: NotRequired[str | None]
    output: str
    published_path: NotRequired[str | None]
    received_bytes: int
    sha256: NotRequired[str | None]
    source_url: NotRequired[str | None]
    staging_path: NotRequired[str | None]
    state: Literal["pending", "downloading", "verifying", "completed", "canceled", "failed"]
    suggested_filename: NotRequired[str | None]
    tab_id: str
    total_bytes: NotRequired[int | None]
    updated_at_ms: int


class StorageDump(TypedDict):
    """Part of a catalog operation's result."""

    localStorage: dict[str, str]
    sessionStorage: dict[str, str]


class Viewport(TypedDict):
    """Part of a catalog operation's result."""

    dpr: float
    height: int
    mobile: bool
    width: int


class PageError(TypedDict):
    """Part of a catalog operation's result."""

    col: int
    line: int
    message: str
    source: str
    stack: str
    ts: int


class Existence(TypedDict):
    """Part of a catalog operation's result."""

    exists: bool


class FetchedResponse(TypedDict):
    """Part of a catalog operation's result."""

    body: str
    bodyOmitted: NotRequired[str | None]
    bytesRead: int
    headers: dict[str, str]
    redirected: bool
    status: int
    statusText: str
    truncated: bool
    type: str
    url: str


class FrameSummary(TypedDict):
    """Part of a catalog operation's result."""

    id: str
    name: NotRequired[str | None]
    url: str


class AttributeValue(TypedDict):
    """Part of a catalog operation's result."""

    value: NotRequired[str | None]


class PageInfo(TypedDict):
    """Part of a catalog operation's result."""

    title: str
    url: str


class InterceptRuleSummary(TypedDict):
    """Part of a catalog operation's result."""

    capture: NotRequired[str | None]
    id: int
    pattern: str
    respond: NotRequired[str | None]
    status: int


class InterceptLogRecord(TypedDict):
    """Part of a catalog operation's result."""

    action: str
    has_body: bool
    method: str
    network_entry_id: NotRequired[int | None]
    network_id: NotRequired[str | None]
    rule_id: int
    session_id: NotRequired[str | None]
    url: str


class ScriptPolicy(TypedDict):
    """Part of a catalog operation's result."""

    allow: list[str]
    block: list[str]
    mode: Literal["allow-all", "block-all"]


class NetworkMeta(TypedDict):
    """Part of a catalog operation's result."""

    active: bool
    body_failed: int
    body_pending: int
    entry_count: int
    in_flight: int
    last_id: int
    namespace: str
    next_since: int
    suggested_commands: list[str]
    warnings: list[str]


class NetworkCleared(TypedDict):
    """Part of a catalog operation's result."""

    cleared: bool
    meta: NetworkMeta


class NetworkExport(TypedDict):
    """Part of a catalog operation's result."""

    body_omitted: int
    body_pending: int
    entries: int
    exported: int
    format: str
    meta: NetworkMeta
    path: str
    skipped_in_flight: int
    warnings: list[str]


class NetworkBodySummary(TypedDict):
    """Part of a catalog operation's result."""

    base64: bool
    bytes: int
    omitted: NotRequired[str | None]


class NetworkLogEntry(TypedDict):
    """Part of a catalog operation's result."""

    complete: bool
    duration_ms: float
    failed: NotRequired[str | None]
    id: int
    method: str
    request_body: NotRequired[NetworkBodySummary | None]
    resource_type: NotRequired[str | None]
    response_body: NotRequired[NetworkBodySummary | None]
    status: NotRequired[int | None]
    url: str


class NetworkCompactEntry(TypedDict):
    """Part of a catalog operation's result."""

    complete: bool
    id: int
    method: str
    status: NotRequired[int | None]
    url: str


class NetworkLogFilters(TypedDict):
    """Part of a catalog operation's result."""

    compact: bool
    limit: int
    method: NotRequired[str | None]
    pattern: NotRequired[str | None]
    since: NotRequired[int | None]
    status: NotRequired[int | None]


class NetworkLog(TypedDict):
    """Part of a catalog operation's result."""

    count: int
    entries: list[NetworkLogEntry | NetworkCompactEntry]
    filters: NetworkLogFilters
    meta: NetworkMeta


class NetworkStatus(TypedDict):
    """Part of a catalog operation's result."""

    active: bool
    body_failed: int
    body_limit_bytes: int
    body_pending: int
    captured_body_bytes: int
    dropped_events: int
    entry_count: int
    in_flight: int
    lagged_events: int
    last_id: int
    next_since: int
    patterns: list[str]
    per_body_limit_bytes: int
    session_id: NotRequired[str | None]
    started_at: NotRequired[int | None]
    target_id: NotRequired[str | None]


class NetworkRecording(TypedDict):
    """Part of a catalog operation's result."""

    meta: NetworkMeta
    status: NetworkStatus


class NetworkRequestDetail(TypedDict):
    """Part of a catalog operation's result."""

    headers: dict[str, str]
    headers_text: NotRequired[str | None]
    post_data: NotRequired[NetworkBodySummary | None]


class NetworkResponseDetail(TypedDict):
    """Part of a catalog operation's result."""

    body: NotRequired[NetworkBodySummary | None]
    encoded_data_length: NotRequired[float | None]
    headers: dict[str, str]
    headers_text: NotRequired[str | None]
    mime_type: NotRequired[str | None]
    protocol: NotRequired[str | None]
    redirect_url: NotRequired[str | None]
    remote_ip: NotRequired[str | None]
    remote_port: NotRequired[int | None]
    status: NotRequired[int | None]
    status_text: NotRequired[str | None]
    timing: NotRequired[dict[str, float] | None]


class NetworkEntryDetail(TypedDict):
    """Part of a catalog operation's result."""

    canceled: bool
    complete: bool
    duration_ms: float
    failure: NotRequired[str | None]
    hop: int
    id: int
    method: str
    request: NetworkRequestDetail
    request_id: str
    resource_type: NotRequired[str | None]
    response: NetworkResponseDetail
    session_id: str
    started_at: NotRequired[float | None]
    target_id: str
    url: str


class NetworkBody(TypedDict):
    """Part of a catalog operation's result."""

    base64: bool
    bytes: int
    mime_type: NotRequired[str | None]
    omitted: NotRequired[str | None]
    text: NotRequired[str | None]
    truncated: NotRequired[bool | None]


class NetworkRequestDetail2(TypedDict):
    """Part of a catalog operation's result."""

    headers: dict[str, str]
    headers_text: NotRequired[str | None]
    post_data: NotRequired[NetworkBody | None]


class NetworkResponseDetail2(TypedDict):
    """Part of a catalog operation's result."""

    body: NotRequired[NetworkBody | None]
    encoded_data_length: NotRequired[float | None]
    headers: dict[str, str]
    headers_text: NotRequired[str | None]
    mime_type: NotRequired[str | None]
    protocol: NotRequired[str | None]
    redirect_url: NotRequired[str | None]
    remote_ip: NotRequired[str | None]
    remote_port: NotRequired[int | None]
    status: NotRequired[int | None]
    status_text: NotRequired[str | None]
    timing: NotRequired[dict[str, float] | None]


class NetworkEntryDetail2(TypedDict):
    """Part of a catalog operation's result."""

    canceled: bool
    complete: bool
    duration_ms: float
    failure: NotRequired[str | None]
    hop: int
    id: int
    method: str
    request: NetworkRequestDetail2
    request_id: str
    resource_type: NotRequired[str | None]
    response: NetworkResponseDetail2
    session_id: str
    started_at: NotRequired[float | None]
    target_id: str
    url: str


class NetworkShow(TypedDict):
    """Part of a catalog operation's result."""

    entry: NetworkEntryDetail | NetworkEntryDetail2
    meta: NetworkMeta


class NetworkMatch(TypedDict):
    """Part of a catalog operation's result."""

    entry: NetworkLogEntry
    matched: bool
    meta: NetworkMeta


class ElementBox(TypedDict):
    """Part of a catalog operation's result."""

    height: float
    width: float
    x: float
    y: float


class ObservedElement(TypedDict):
    """Part of a catalog operation's result."""

    bbox: ElementBox
    checked: bool
    disabled: bool
    index: int
    input_type: NotRequired[str | None]
    placeholder: NotRequired[str | None]
    role: NotRequired[str | None]
    selector: str
    tag: str
    text: str
    value: NotRequired[str | None]
    visible: bool


class StructuredObservation(TypedDict):
    """Part of a catalog operation's result."""

    elements: list[ObservedElement]
    page: NotRequired[PageContext | None]
    text: str


class ScreenshotClip(TypedDict):
    """Part of a catalog operation's result."""

    height: float
    width: float
    x: float
    y: float


class InlineScreenshot(TypedDict):
    """Part of a catalog operation's result."""

    dataBase64: str
    elements: NotRequired[str | None]


class ScreenshotFile(TypedDict):
    """Part of a catalog operation's result."""

    bytes: int
    elements: NotRequired[str | None]
    mimeType: str
    path: str
    size: int


class ScriptClearResult(TypedDict):
    """Part of a catalog operation's result."""

    cleared: int


class ScriptFailedStep(TypedDict):
    """Part of a catalog operation's result."""

    action: str
    detail: NotRequired[str | None]
    error: NotRequired[ErrorDetail | None]
    frame: NotRequired[str | None]
    """The iframe the step acts in, as its saved address describes it."""
    index: int
    locator: NotRequired[str | None]
    operation_id: NotRequired[str | None]
    result: NotRequired[Any]
    """The step's own reply data, such as its operation record."""
    status: Literal["running", "verified_complete", "not_dispatched", "outcome_unknown"]
    url: NotRequired[str | None]


class AgentControl(TypedDict):
    """Part of a catalog operation's result."""

    checked: NotRequired[bool | None]
    disabled: bool
    editable: bool
    expanded: NotRequired[bool | None]
    focused: bool
    frame: NotRequired[str | None]
    invalid: bool
    name: str
    readonly: bool
    required: bool
    role: str
    target: str
    validation_message: NotRequired[str | None]


class AgentTab(TypedDict):
    """Part of a catalog operation's result."""

    id: str
    selected: bool
    title: str
    url: str


class AgentObservation(TypedDict):
    """Part of a catalog operation's result."""

    controls: list[AgentControl]
    next_cursor: NotRequired[str | None]
    observation_id: str
    page: NotRequired[PageContext | None]
    tab_id: str
    tabs: list[AgentTab]
    total_controls: int
    truncated: bool
    warnings: list[str]


class ScriptStepSummary(TypedDict):
    """Part of a catalog operation's result."""

    action: str
    detail: NotRequired[str | None]
    frame: NotRequired[str | None]
    """The iframe the step acts in, as its saved address describes it."""
    index: int
    locator: NotRequired[str | None]
    url: NotRequired[str | None]


class ScriptRunResult(TypedDict):
    """Part of a catalog operation's result."""

    completed: int
    """Steps replayed and verified before the run stopped."""
    failed_step: NotRequired[ScriptFailedStep | None]
    """The first step that was not verified. Do not repeat it blindly: read observation
    first.
    """
    name: str
    next: NotRequired[str | None]
    """What to do next after a failure."""
    observation: NotRequired[AgentObservation | None]
    """Fresh page observation taken after the failure, with targets to continue by
    hand.
    """
    observation_error: NotRequired[str | None]
    remaining: list[ScriptStepSummary]
    """Steps after the failed one, not run."""
    status: Literal["running", "verified_complete", "not_dispatched", "outcome_unknown"]
    """verified_complete when every step was verified; otherwise the failed step's
    status.
    """
    steps: list[ScriptStepSummary]
    total: int


class ScriptSaveResult(TypedDict):
    """Part of a catalog operation's result."""

    name: str
    params: list[str]
    """Required params script_run needs values for."""
    steps: int
    """Steps in the script, the starting navigation included."""
    url: str
    """URL the script starts at."""
    warnings: list[str]
    """Unstable steps saved because allow_unstable was set, and steps recorded without
    an expectation whose saved expectation was inferred.
    """
    yaml: str
    """eoka-runner YAML. Pass it to script_run, or store it; it holds no typed values
    unless inline_values was set.
    """


class ScriptTraceStepVariant1(TypedDict):
    """Part of a catalog operation's result."""

    step: Literal["goto"]
    url: str


class ScriptFrame(TypedDict):
    """Stable address of the iframe a step acts in. Locators in the step that name
    frame_id "@frame" run in the first frame, in page order, whose URL without query
    or fragment equals url and whose name equals name; index picks a later match.
    """

    index: NotRequired[int | None]
    """Zero-based position among the frames that match url and name."""
    name: NotRequired[str | None]
    """The iframe's name attribute, matched exactly."""
    url: NotRequired[str | None]
    """Frame URL without query or fragment, matched exactly."""


class ScriptTraceStepVariant2(TypedDict):
    """Part of a catalog operation's result."""

    action: Any
    frame: NotRequired[ScriptFrame | None]
    options: NotRequired[Any]
    step: Literal["perform"]


class ScriptTrace(TypedDict):
    """Part of a catalog operation's result."""

    dropped: int
    """Older steps dropped because the session keeps at most 500."""
    steps: list[ScriptTraceStepVariant1 | ScriptTraceStepVariant2]
    """Recorded steps, oldest first. Filled and typed text is shown as a character
    count.
    """


class SpaInfo(TypedDict):
    """Part of a catalog operation's result."""

    can_navigate: bool
    current_path: str
    router_type: Literal["ReactRouter", "NextJs", "VueRouter", "AngularRouter", "HistoryApi", "Unknown"]


class WasmMemory(TypedDict):
    """Part of a catalog operation's result."""

    pages: float
    path: str
    size: int
    type: str


class Operations:
    """Every catalog operation, bound to one async `Page`. Get it from `page.ops`."""

    def __init__(self, page: _AsyncPage) -> None:
        """Binds the operations to a page; use `page.ops` instead."""
        self._page = page

    async def back(self, *, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "back" on the page.

        Args:
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("back", _params({"expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def captcha_datadome(self, *, max_attempts: int | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> CaptchaDatadomeResult:
        """Calls the catalog operation "captcha.datadome" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaDatadomeResult", await self._page.invoke("captcha.datadome", _params({"max_attempts": max_attempts, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def captcha_detect(self, *, call_timeout: float | None = None) -> CaptchaDetection:
        """Calls the catalog operation "captcha.detect" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaDetection", await self._page.invoke("captcha.detect", _params({}), timeout=call_timeout))

    async def captcha_inject(self, *, token: str, callback: str | None = None, captcha_type: str | None = None, click_after: str | None = None, call_timeout: float | None = None) -> CaptchaInjectResult:
        """Calls the catalog operation "captcha.inject" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaInjectResult", await self._page.invoke("captcha.inject", _params({"token": token, "callback": callback, "captcha_type": captcha_type, "click_after": click_after}), timeout=call_timeout))

    async def captcha_turnstile(self, *, timeout_ms: int | None = None, call_timeout: float | None = None) -> CaptchaTurnstileResult:
        """Calls the catalog operation "captcha.turnstile" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaTurnstileResult", await self._page.invoke("captcha.turnstile", _params({"timeout_ms": timeout_ms}), timeout=call_timeout))

    async def clear_cookies(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "clear_cookies" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("clear_cookies", _params({}), timeout=call_timeout))

    async def click(self, *, target: str, expect: Expectation | None = None, intercept_nav: Literal["block", "allow"] | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "click" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("click", _params({"target": target, "expect": expect, "intercept_nav": intercept_nav, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def click_shadow(self, *, selector: str, frame_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ShadowClick:
        """Calls the catalog operation "click_shadow" on the page.

        Args:
            selector: CSS selector, matched through open and closed shadow roots.
            frame_id: Frame ID from `frames`; the top frame when omitted.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ShadowClick", await self._page.invoke("click_shadow", _params({"selector": selector, "frame_id": frame_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def clone_from(self, *, source: str, to: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "clone_from" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("clone_from", _params({"source": source, "to": to}), timeout=call_timeout))

    async def console(self, *, clear: bool | None = None, level: str | None = None, call_timeout: float | None = None) -> list[ConsoleEntry]:
        """Calls the catalog operation "console" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[ConsoleEntry]", await self._page.invoke("console", _params({"clear": clear, "level": level}), timeout=call_timeout))

    async def content(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "content" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("content", _params({}), timeout=call_timeout))

    async def cookies(self, *, call_timeout: float | None = None) -> list[Cookie]:
        """Calls the catalog operation "cookies" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[Cookie]", await self._page.invoke("cookies", _params({}), timeout=call_timeout))

    async def delete_cookie(self, *, name: str, domain: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "delete_cookie" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("delete_cookie", _params({"name": name, "domain": domain}), timeout=call_timeout))

    async def dialog_accept(self, *, prompt_text: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "dialog.accept" on the page.

        Args:
            prompt_text: Text to enter for a prompt() dialog; ignored for alert and confirm.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("dialog.accept", _params({"prompt_text": prompt_text}), timeout=call_timeout))

    async def dialog_dismiss(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "dialog.dismiss" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("dialog.dismiss", _params({}), timeout=call_timeout))

    async def double_click(self, *, target: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "double_click" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("double_click", _params({"target": target, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def download_cancel(self, *, id: str, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.cancel" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", await self._page.invoke("download.cancel", _params({"id": id}), timeout=call_timeout))

    async def download_get(self, *, id: str, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.get" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", await self._page.invoke("download.get", _params({"id": id}), timeout=call_timeout))

    async def download_list(self, *, call_timeout: float | None = None) -> list[DownloadRecord]:
        """Calls the catalog operation "download.list" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[DownloadRecord]", await self._page.invoke("download.list", _params({}), timeout=call_timeout))

    async def download_start(self, *, output: str, click: str | None = None, expect_bytes: int | None = None, operation_id: str | None = None, start_timeout_ms: int | None = None, url: str | None = None, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.start" on the page.

        Args:
            output: Absolute output filename. Must not exist; its parent directory must
                exist.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", await self._page.invoke("download.start", _params({"output": output, "click": click, "expect_bytes": expect_bytes, "operation_id": operation_id, "start_timeout_ms": start_timeout_ms, "url": url}), timeout=call_timeout))

    async def download_wait(self, *, id: str, timeout_ms: int | None = None, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.wait" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", await self._page.invoke("download.wait", _params({"id": id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def dump_storage(self, *, call_timeout: float | None = None) -> StorageDump:
        """Calls the catalog operation "dump_storage" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("StorageDump", await self._page.invoke("dump_storage", _params({}), timeout=call_timeout))

    async def emulate(self, *, desktop: bool | None = None, dpr: float | None = None, height: int | None = None, reset: bool | None = None, width: int | None = None, call_timeout: float | None = None) -> Viewport | str:
        """Calls the catalog operation "emulate" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Viewport | str", await self._page.invoke("emulate", _params({"desktop": desktop, "dpr": dpr, "height": height, "reset": reset, "width": width}), timeout=call_timeout))

    async def errors(self, *, clear: bool | None = None, call_timeout: float | None = None) -> list[PageError]:
        """Calls the catalog operation "errors" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[PageError]", await self._page.invoke("errors", _params({"clear": clear}), timeout=call_timeout))

    async def eval(self, *, arguments: list[Any] | None = None, code: str | None = None, file: str | None = None, function: bool | None = None, json: bool | None = None, max_size: int | None = None, no_await: bool | None = None, raw: bool | None = None, call_timeout: float | None = None) -> Any:
        """Calls the catalog operation "eval" on the page.

        Args:
            function: Treat code as function source and call it with arguments as written,
                without expression or statement wrapping; conflicts with raw.
            json: With raw, return the expression's value as strict JSON, failing on
                values JSON cannot represent.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Any", await self._page.invoke("eval", _params({"arguments": arguments, "code": code, "file": file, "function": function, "json": json, "max_size": max_size, "no_await": no_await, "raw": raw}), timeout=call_timeout))

    async def exec(self, *, arguments: list[Any] | None = None, code: str | None = None, file: str | None = None, function: bool | None = None, json: bool | None = None, max_size: int | None = None, no_await: bool | None = None, raw: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "exec" on the page.

        Args:
            function: Treat code as function source and call it with arguments as written,
                without expression or statement wrapping; conflicts with raw.
            json: With raw, return the expression's value as strict JSON, failing on
                values JSON cannot represent.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("exec", _params({"arguments": arguments, "code": code, "file": file, "function": function, "json": json, "max_size": max_size, "no_await": no_await, "raw": raw}), timeout=call_timeout))

    async def exists(self, *, selector: str, call_timeout: float | None = None) -> Existence:
        """Calls the catalog operation "exists" on the page.

        Args:
            selector: CSS selector of the element.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Existence", await self._page.invoke("exists", _params({"selector": selector}), timeout=call_timeout))

    async def fake_camera(self, *, file: str, loop_video: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "fake_camera" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("fake_camera", _params({"file": file, "loop_video": loop_video}), timeout=call_timeout))

    async def fetch(self, *, url: str, body: str | None = None, body_only: bool | None = None, headers: Any = None, max_body: int | None = None, method: str | None = None, redirect: str | None = None, call_timeout: float | None = None) -> str | FetchedResponse:
        """Calls the catalog operation "fetch" on the page.

        Args:
            max_body: Raw text byte limit: default 8192, maximum 16777216; zero inspects
                headers only.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | FetchedResponse", await self._page.invoke("fetch", _params({"url": url, "body": body, "body_only": body_only, "headers": headers, "max_body": max_body, "method": method, "redirect": redirect}), timeout=call_timeout))

    async def fill(self, *, target: str, value: str, expect: Expectation | None = None, input_mode: Literal["sequential", "bulk", "human"] | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "fill" on the page.

        Args:
            target: Target input. Supports scoped refs from view, text:Email, label:Email,
                placeholder:Enter code, role:textbox:Email, css:input.search,
                id:email-field, or plain text search.
            value: Value to enter into the element (`text` is accepted too).
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            input_mode: Text event delivery, independent of pointer pacing.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("fill", _params({"target": target, "value": value, "expect": expect, "input_mode": input_mode, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def find(self, *, text: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "find" on the page.

        Args:
            text: Text substring to search for, matched case-insensitively.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("find", _params({"text": text}), timeout=call_timeout))

    async def forward(self, *, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "forward" on the page.

        Args:
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("forward", _params({"expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def frame_eval(self, *, frame: str, code: str | None = None, file: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "frame_eval" on the page.

        Args:
            frame: CSS selector matching exactly one iframe/frame in the top document, or
                id:<frame-id> from frames for explicit/nested selection. Bare URLs and
                indices are not supported. Evaluation uses an isolated world, not
                page-owned JavaScript globals.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("frame_eval", _params({"frame": frame, "code": code, "file": file}), timeout=call_timeout))

    async def frames(self, *, call_timeout: float | None = None) -> list[FrameSummary]:
        """Calls the catalog operation "frames" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[FrameSummary]", await self._page.invoke("frames", _params({}), timeout=call_timeout))

    async def get_attribute(self, *, name: str, selector: str, call_timeout: float | None = None) -> AttributeValue:
        """Calls the catalog operation "get_attribute" on the page.

        Args:
            name: Attribute name, for example href.
            selector: CSS selector of the element.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("AttributeValue", await self._page.invoke("get_attribute", _params({"name": name, "selector": selector}), timeout=call_timeout))

    async def get_text(self, *, selector: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "get_text" on the page.

        Args:
            selector: CSS selector of the element.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("get_text", _params({"selector": selector}), timeout=call_timeout))

    async def headers(self, *, headers_json: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "headers" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("headers", _params({"headers_json": headers_json}), timeout=call_timeout))

    async def hover(self, *, target: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "hover" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("hover", _params({"target": target, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def info(self, *, call_timeout: float | None = None) -> PageInfo:
        """Calls the catalog operation "info" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("PageInfo", await self._page.invoke("info", _params({}), timeout=call_timeout))

    async def intercept_add(self, *, url_pattern: str, capture: str | None = None, respond: str | None = None, status: int | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "intercept.add" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("intercept.add", _params({"url_pattern": url_pattern, "capture": capture, "respond": respond, "status": status}), timeout=call_timeout))

    async def intercept_list(self, *, call_timeout: float | None = None) -> list[InterceptRuleSummary]:
        """Calls the catalog operation "intercept.list" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[InterceptRuleSummary]", await self._page.invoke("intercept.list", _params({}), timeout=call_timeout))

    async def intercept_log(self, *, clear: bool | None = None, call_timeout: float | None = None) -> list[InterceptLogRecord]:
        """Calls the catalog operation "intercept.log" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[InterceptLogRecord]", await self._page.invoke("intercept.log", _params({"clear": clear}), timeout=call_timeout))

    async def intercept_remove(self, *, id: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "intercept.remove" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("intercept.remove", _params({"id": id}), timeout=call_timeout))

    async def js_allow(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.allow" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", await self._page.invoke("js.allow", _params({"domain": domain}), timeout=call_timeout))

    async def js_block(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.block" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", await self._page.invoke("js.block", _params({"domain": domain}), timeout=call_timeout))

    async def js_list(self, *, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.list" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", await self._page.invoke("js.list", _params({}), timeout=call_timeout))

    async def js_mode(self, *, mode: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.mode" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", await self._page.invoke("js.mode", _params({"mode": mode}), timeout=call_timeout))

    async def js_remove(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.remove" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", await self._page.invoke("js.remove", _params({"domain": domain}), timeout=call_timeout))

    async def key(self, *, key: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "key" on the page.

        Args:
            key: Key to press, for example Enter, Tab, Escape, ArrowDown, or Backspace.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("key", _params({"key": key, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def key_down(self, *, key: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "key.down" on the page.

        Args:
            key: Key to hold or release, for example Shift, Control, or a.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("key.down", _params({"key": key}), timeout=call_timeout))

    async def key_up(self, *, key: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "key.up" on the page.

        Args:
            key: Key to hold or release, for example Shift, Control, or a.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("key.up", _params({"key": key}), timeout=call_timeout))

    async def load_state(self, *, path: str, no_navigate: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "load_state" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("load_state", _params({"path": path, "no_navigate": no_navigate}), timeout=call_timeout))

    async def mouse_down(self, *, button: Literal["left", "middle", "right", "back", "forward"], x: float, y: float, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "mouse.down" on the page.

        Args:
            button: Mouse button to hold or release.
            x: Viewport horizontal coordinate in CSS pixels.
            y: Viewport vertical coordinate in CSS pixels.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("mouse.down", _params({"button": button, "x": x, "y": y}), timeout=call_timeout))

    async def mouse_move(self, *, x: float, y: float, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "mouse.move" on the page.

        Args:
            x: Viewport horizontal coordinate in CSS pixels.
            y: Viewport vertical coordinate in CSS pixels.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("mouse.move", _params({"x": x, "y": y}), timeout=call_timeout))

    async def mouse_up(self, *, button: Literal["left", "middle", "right", "back", "forward"], x: float, y: float, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "mouse.up" on the page.

        Args:
            button: Mouse button to hold or release.
            x: Viewport horizontal coordinate in CSS pixels.
            y: Viewport vertical coordinate in CSS pixels.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("mouse.up", _params({"button": button, "x": x, "y": y}), timeout=call_timeout))

    async def network_clear(self, *, call_timeout: float | None = None) -> NetworkCleared:
        """Calls the catalog operation "network.clear" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkCleared", await self._page.invoke("network.clear", _params({}), timeout=call_timeout))

    async def network_export(self, *, path: str, format: str | None = None, settle_ms: int | None = None, call_timeout: float | None = None) -> NetworkExport:
        """Calls the catalog operation "network.export" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkExport", await self._page.invoke("network.export", _params({"path": path, "format": format, "settle_ms": settle_ms}), timeout=call_timeout))

    async def network_log(self, *, compact: bool | None = None, limit: int | None = None, method: str | None = None, pattern: str | None = None, since: int | None = None, status: int | None = None, call_timeout: float | None = None) -> NetworkLog:
        """Calls the catalog operation "network.log" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkLog", await self._page.invoke("network.log", _params({"compact": compact, "limit": limit, "method": method, "pattern": pattern, "since": since, "status": status}), timeout=call_timeout))

    async def network_record_start(self, *, clear: bool | None = None, max_body_bytes: int | None = None, no_bodies: bool | None = None, patterns: list[str] | None = None, call_timeout: float | None = None) -> NetworkRecording:
        """Calls the catalog operation "network.record.start" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkRecording", await self._page.invoke("network.record.start", _params({"clear": clear, "max_body_bytes": max_body_bytes, "no_bodies": no_bodies, "patterns": patterns}), timeout=call_timeout))

    async def network_record_status(self, *, call_timeout: float | None = None) -> NetworkRecording:
        """Calls the catalog operation "network.record.status" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkRecording", await self._page.invoke("network.record.status", _params({}), timeout=call_timeout))

    async def network_record_stop(self, *, call_timeout: float | None = None) -> NetworkRecording:
        """Calls the catalog operation "network.record.stop" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkRecording", await self._page.invoke("network.record.stop", _params({}), timeout=call_timeout))

    async def network_show(self, *, id: int, body: bool | None = None, max_body: int | None = None, call_timeout: float | None = None) -> NetworkShow:
        """Calls the catalog operation "network.show" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkShow", await self._page.invoke("network.show", _params({"id": id, "body": body, "max_body": max_body}), timeout=call_timeout))

    async def network_wait(self, *, include_existing: bool | None = None, method: str | None = None, pattern: str | None = None, since: int | None = None, status: int | None = None, timeout: int | None = None, call_timeout: float | None = None) -> NetworkMatch:
        """Calls the catalog operation "network.wait" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkMatch", await self._page.invoke("network.wait", _params({"include_existing": include_existing, "method": method, "pattern": pattern, "since": since, "status": status, "timeout": timeout}), timeout=call_timeout))

    async def observe(self, *, filter: str | None = None, max: int | None = None, structured: bool | None = None, call_timeout: float | None = None) -> str | StructuredObservation:
        """Calls the catalog operation "observe" on the page.

        Args:
            filter: Filter: 'inputs' for form elements, 'buttons' for buttons and links, or
                'all' for all observed elements.
            max: Maximum elements to return.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | StructuredObservation", await self._page.invoke("observe", _params({"filter": filter, "max": max, "structured": structured}), timeout=call_timeout))

    async def open(self, *, url: str, bypass_csp: bool | None = None, expect: Expectation | None = None, headers: Any = None, inject_js: str | None = None, load_state: str | None = None, operation_id: str | None = None, timeout_ms: int | None = None, user_agent: str | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "open" on the page.

        Args:
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("open", _params({"url": url, "bypass_csp": bypass_csp, "expect": expect, "headers": headers, "inject_js": inject_js, "load_state": load_state, "operation_id": operation_id, "timeout_ms": timeout_ms, "user_agent": user_agent}), timeout=call_timeout))

    async def release_all_inputs(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "release_all_inputs" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("release_all_inputs", _params({}), timeout=call_timeout))

    async def reload(self, *, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "reload" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("reload", _params({}), timeout=call_timeout))

    async def save_state(self, *, path: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "save_state" on the page.

        Args:
            path: File path.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("save_state", _params({"path": path}), timeout=call_timeout))

    async def screenshot(self, *, annotate: bool | None = None, clip: ScreenshotClip | None = None, format: Literal["png", "jpeg", "webp"] | None = None, full_page: bool | None = None, inline: bool | None = None, output: str | None = None, quality: int | None = None, call_timeout: float | None = None) -> InlineScreenshot | ScreenshotFile:
        """Calls the catalog operation "screenshot" on the page.

        Args:
            clip: Document-relative CSS pixel region; conflicts with full_page.
            format: Image format; PNG when omitted.
            full_page: Capture the whole scrollable page instead of the viewport.
            inline: Return the image as base64 dataBase64 instead of writing a file;
                conflicts with output.
            quality: JPEG or WebP quality, 0 to 100.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("InlineScreenshot | ScreenshotFile", await self._page.invoke("screenshot", _params({"annotate": annotate, "clip": clip, "format": format, "full_page": full_page, "inline": inline, "output": output, "quality": quality}), timeout=call_timeout))

    async def script_clear(self, *, call_timeout: float | None = None) -> ScriptClearResult:
        """Calls the catalog operation "script.clear" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptClearResult", await self._page.invoke("script.clear", _params({}), timeout=call_timeout))

    async def script_run(self, *, yaml: str, base_dir: str | None = None, params: dict[str, str] | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ScriptRunResult:
        """Calls the catalog operation "script.run" on the page.

        Args:
            yaml: Script YAML text, as script_save returned it, or any eoka-runner YAML.
            base_dir: Absolute directory that relative `include` paths in eoka-runner YAML
                resolve against. Defaults to the server's working directory.
            params: Values for the script's ${name} params, for example
                {"email":"ada@example.com","password":"..."}. Every required param needs
                a value.
            timeout_ms: Deadline for the whole replay in milliseconds. Defaults to 300000. Each
                step also keeps its own recorded timeout.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptRunResult", await self._page.invoke("script.run", _params({"yaml": yaml, "base_dir": base_dir, "params": params, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def script_save(self, *, allow_unstable: bool | None = None, from_step: int | None = None, inline_values: bool | None = None, name: str | None = None, call_timeout: float | None = None) -> ScriptSaveResult:
        """Calls the catalog operation "script.save" on the page.

        Args:
            allow_unstable: Save steps whose target has no replayable locator. Off by default: such
                steps are refused with the reason, so act on them again with a role:,
                label:, placeholder: or css: target first.
            from_step: First recorded step to save, numbered as script_show lists them.
                Defaults to 1.
            inline_values: Write filled and typed text literally, passwords included. Off by
                default: each typed value becomes a required ${param} and never appears
                in the YAML.
            name: Script name written to the YAML. Defaults to "Recorded flow".
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptSaveResult", await self._page.invoke("script.save", _params({"allow_unstable": allow_unstable, "from_step": from_step, "inline_values": inline_values, "name": name}), timeout=call_timeout))

    async def script_show(self, *, call_timeout: float | None = None) -> ScriptTrace:
        """Calls the catalog operation "script.show" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptTrace", await self._page.invoke("script.show", _params({}), timeout=call_timeout))

    async def scroll(self, *, target: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> str | ActionResult:
        """Calls the catalog operation "scroll" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | ActionResult", await self._page.invoke("scroll", _params({"target": target, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def select(self, *, target: str, value: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "select" on the page.

        Args:
            target: Target select element by scoped reference, text, CSS selector, id, or
                role.
            value: Option value or visible text to select.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("select", _params({"target": target, "value": value, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def set_cookie(self, *, name: str, value: str, domain: str | None = None, path: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "set_cookie" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("set_cookie", _params({"name": name, "value": value, "domain": domain, "path": path}), timeout=call_timeout))

    async def set_storage(self, *, key: str, value: str, session_storage: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "set_storage" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("set_storage", _params({"key": key, "value": value, "session_storage": session_storage}), timeout=call_timeout))

    async def snapshot(self, *, all: bool | None = None, interactive: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "snapshot" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("snapshot", _params({"all": all, "interactive": interactive}), timeout=call_timeout))

    async def spa_info(self, *, call_timeout: float | None = None) -> SpaInfo:
        """Calls the catalog operation "spa.info" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("SpaInfo", await self._page.invoke("spa.info", _params({}), timeout=call_timeout))

    async def spa_navigate(self, *, path: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "spa.navigate" on the page.

        Args:
            path: Target path, for example /docs or /about.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("spa.navigate", _params({"path": path}), timeout=call_timeout))

    async def storage(self, *, key: str | None = None, session_storage: bool | None = None, call_timeout: float | None = None) -> str | None | dict[str, str]:
        """Calls the catalog operation "storage" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | None | dict[str, str]", await self._page.invoke("storage", _params({"key": key, "session_storage": session_storage}), timeout=call_timeout))

    async def text(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "text" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("text", _params({}), timeout=call_timeout))

    async def wait(self, *, expect: Expectation | None = None, load: str | None = None, ms: int | None = None, network_idle: int | None = None, selector: str | None = None, state: Literal["attached", "visible", "hidden"] | None = None, text: str | None = None, timeout: int | None = None, url: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wait" on the page.

        Args:
            network_idle: Wait until no XHR or fetch request has run for this many milliseconds.
            selector: CSS selector to wait for; see `state`.
            state: What the selector must become. Defaults to visible.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("wait", _params({"expect": expect, "load": load, "ms": ms, "network_idle": network_idle, "selector": selector, "state": state, "text": text, "timeout": timeout, "url": url}), timeout=call_timeout))

    async def wasm_find(self, *, pattern: str, end: str | None = None, max: int | None = None, memory: str | None = None, start: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.find" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("wasm.find", _params({"pattern": pattern, "end": end, "max": max, "memory": memory, "start": start}), timeout=call_timeout))

    async def wasm_info(self, *, call_timeout: float | None = None) -> list[WasmMemory]:
        """Calls the catalog operation "wasm.info" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[WasmMemory]", await self._page.invoke("wasm.info", _params({}), timeout=call_timeout))

    async def wasm_read(self, *, addr: str, len: int, memory: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.read" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("wasm.read", _params({"addr": addr, "len": len, "memory": memory}), timeout=call_timeout))

    async def wasm_write(self, *, addr: str, hex: str, memory: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.write" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("wasm.write", _params({"addr": addr, "hex": hex, "memory": memory}), timeout=call_timeout))


class SyncOperations:
    """Every catalog operation, bound to one `eoka.sync.Page`. Get it from `page.ops`."""

    def __init__(self, page: _SyncPage) -> None:
        """Binds the operations to a page; use `page.ops` instead."""
        self._page = page

    def back(self, *, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "back" on the page.

        Args:
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("back", _params({"expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def captcha_datadome(self, *, max_attempts: int | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> CaptchaDatadomeResult:
        """Calls the catalog operation "captcha.datadome" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaDatadomeResult", self._page.invoke("captcha.datadome", _params({"max_attempts": max_attempts, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def captcha_detect(self, *, call_timeout: float | None = None) -> CaptchaDetection:
        """Calls the catalog operation "captcha.detect" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaDetection", self._page.invoke("captcha.detect", _params({}), timeout=call_timeout))

    def captcha_inject(self, *, token: str, callback: str | None = None, captcha_type: str | None = None, click_after: str | None = None, call_timeout: float | None = None) -> CaptchaInjectResult:
        """Calls the catalog operation "captcha.inject" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaInjectResult", self._page.invoke("captcha.inject", _params({"token": token, "callback": callback, "captcha_type": captcha_type, "click_after": click_after}), timeout=call_timeout))

    def captcha_turnstile(self, *, timeout_ms: int | None = None, call_timeout: float | None = None) -> CaptchaTurnstileResult:
        """Calls the catalog operation "captcha.turnstile" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaTurnstileResult", self._page.invoke("captcha.turnstile", _params({"timeout_ms": timeout_ms}), timeout=call_timeout))

    def clear_cookies(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "clear_cookies" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("clear_cookies", _params({}), timeout=call_timeout))

    def click(self, *, target: str, expect: Expectation | None = None, intercept_nav: Literal["block", "allow"] | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "click" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("click", _params({"target": target, "expect": expect, "intercept_nav": intercept_nav, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def click_shadow(self, *, selector: str, frame_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ShadowClick:
        """Calls the catalog operation "click_shadow" on the page.

        Args:
            selector: CSS selector, matched through open and closed shadow roots.
            frame_id: Frame ID from `frames`; the top frame when omitted.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ShadowClick", self._page.invoke("click_shadow", _params({"selector": selector, "frame_id": frame_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def clone_from(self, *, source: str, to: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "clone_from" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("clone_from", _params({"source": source, "to": to}), timeout=call_timeout))

    def console(self, *, clear: bool | None = None, level: str | None = None, call_timeout: float | None = None) -> list[ConsoleEntry]:
        """Calls the catalog operation "console" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[ConsoleEntry]", self._page.invoke("console", _params({"clear": clear, "level": level}), timeout=call_timeout))

    def content(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "content" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("content", _params({}), timeout=call_timeout))

    def cookies(self, *, call_timeout: float | None = None) -> list[Cookie]:
        """Calls the catalog operation "cookies" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[Cookie]", self._page.invoke("cookies", _params({}), timeout=call_timeout))

    def delete_cookie(self, *, name: str, domain: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "delete_cookie" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("delete_cookie", _params({"name": name, "domain": domain}), timeout=call_timeout))

    def dialog_accept(self, *, prompt_text: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "dialog.accept" on the page.

        Args:
            prompt_text: Text to enter for a prompt() dialog; ignored for alert and confirm.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("dialog.accept", _params({"prompt_text": prompt_text}), timeout=call_timeout))

    def dialog_dismiss(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "dialog.dismiss" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("dialog.dismiss", _params({}), timeout=call_timeout))

    def double_click(self, *, target: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "double_click" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("double_click", _params({"target": target, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def download_cancel(self, *, id: str, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.cancel" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", self._page.invoke("download.cancel", _params({"id": id}), timeout=call_timeout))

    def download_get(self, *, id: str, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.get" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", self._page.invoke("download.get", _params({"id": id}), timeout=call_timeout))

    def download_list(self, *, call_timeout: float | None = None) -> list[DownloadRecord]:
        """Calls the catalog operation "download.list" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[DownloadRecord]", self._page.invoke("download.list", _params({}), timeout=call_timeout))

    def download_start(self, *, output: str, click: str | None = None, expect_bytes: int | None = None, operation_id: str | None = None, start_timeout_ms: int | None = None, url: str | None = None, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.start" on the page.

        Args:
            output: Absolute output filename. Must not exist; its parent directory must
                exist.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", self._page.invoke("download.start", _params({"output": output, "click": click, "expect_bytes": expect_bytes, "operation_id": operation_id, "start_timeout_ms": start_timeout_ms, "url": url}), timeout=call_timeout))

    def download_wait(self, *, id: str, timeout_ms: int | None = None, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.wait" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", self._page.invoke("download.wait", _params({"id": id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def dump_storage(self, *, call_timeout: float | None = None) -> StorageDump:
        """Calls the catalog operation "dump_storage" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("StorageDump", self._page.invoke("dump_storage", _params({}), timeout=call_timeout))

    def emulate(self, *, desktop: bool | None = None, dpr: float | None = None, height: int | None = None, reset: bool | None = None, width: int | None = None, call_timeout: float | None = None) -> Viewport | str:
        """Calls the catalog operation "emulate" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Viewport | str", self._page.invoke("emulate", _params({"desktop": desktop, "dpr": dpr, "height": height, "reset": reset, "width": width}), timeout=call_timeout))

    def errors(self, *, clear: bool | None = None, call_timeout: float | None = None) -> list[PageError]:
        """Calls the catalog operation "errors" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[PageError]", self._page.invoke("errors", _params({"clear": clear}), timeout=call_timeout))

    def eval(self, *, arguments: list[Any] | None = None, code: str | None = None, file: str | None = None, function: bool | None = None, json: bool | None = None, max_size: int | None = None, no_await: bool | None = None, raw: bool | None = None, call_timeout: float | None = None) -> Any:
        """Calls the catalog operation "eval" on the page.

        Args:
            function: Treat code as function source and call it with arguments as written,
                without expression or statement wrapping; conflicts with raw.
            json: With raw, return the expression's value as strict JSON, failing on
                values JSON cannot represent.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Any", self._page.invoke("eval", _params({"arguments": arguments, "code": code, "file": file, "function": function, "json": json, "max_size": max_size, "no_await": no_await, "raw": raw}), timeout=call_timeout))

    def exec(self, *, arguments: list[Any] | None = None, code: str | None = None, file: str | None = None, function: bool | None = None, json: bool | None = None, max_size: int | None = None, no_await: bool | None = None, raw: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "exec" on the page.

        Args:
            function: Treat code as function source and call it with arguments as written,
                without expression or statement wrapping; conflicts with raw.
            json: With raw, return the expression's value as strict JSON, failing on
                values JSON cannot represent.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("exec", _params({"arguments": arguments, "code": code, "file": file, "function": function, "json": json, "max_size": max_size, "no_await": no_await, "raw": raw}), timeout=call_timeout))

    def exists(self, *, selector: str, call_timeout: float | None = None) -> Existence:
        """Calls the catalog operation "exists" on the page.

        Args:
            selector: CSS selector of the element.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Existence", self._page.invoke("exists", _params({"selector": selector}), timeout=call_timeout))

    def fake_camera(self, *, file: str, loop_video: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "fake_camera" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("fake_camera", _params({"file": file, "loop_video": loop_video}), timeout=call_timeout))

    def fetch(self, *, url: str, body: str | None = None, body_only: bool | None = None, headers: Any = None, max_body: int | None = None, method: str | None = None, redirect: str | None = None, call_timeout: float | None = None) -> str | FetchedResponse:
        """Calls the catalog operation "fetch" on the page.

        Args:
            max_body: Raw text byte limit: default 8192, maximum 16777216; zero inspects
                headers only.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | FetchedResponse", self._page.invoke("fetch", _params({"url": url, "body": body, "body_only": body_only, "headers": headers, "max_body": max_body, "method": method, "redirect": redirect}), timeout=call_timeout))

    def fill(self, *, target: str, value: str, expect: Expectation | None = None, input_mode: Literal["sequential", "bulk", "human"] | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "fill" on the page.

        Args:
            target: Target input. Supports scoped refs from view, text:Email, label:Email,
                placeholder:Enter code, role:textbox:Email, css:input.search,
                id:email-field, or plain text search.
            value: Value to enter into the element (`text` is accepted too).
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            input_mode: Text event delivery, independent of pointer pacing.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("fill", _params({"target": target, "value": value, "expect": expect, "input_mode": input_mode, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def find(self, *, text: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "find" on the page.

        Args:
            text: Text substring to search for, matched case-insensitively.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("find", _params({"text": text}), timeout=call_timeout))

    def forward(self, *, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "forward" on the page.

        Args:
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("forward", _params({"expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def frame_eval(self, *, frame: str, code: str | None = None, file: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "frame_eval" on the page.

        Args:
            frame: CSS selector matching exactly one iframe/frame in the top document, or
                id:<frame-id> from frames for explicit/nested selection. Bare URLs and
                indices are not supported. Evaluation uses an isolated world, not
                page-owned JavaScript globals.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("frame_eval", _params({"frame": frame, "code": code, "file": file}), timeout=call_timeout))

    def frames(self, *, call_timeout: float | None = None) -> list[FrameSummary]:
        """Calls the catalog operation "frames" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[FrameSummary]", self._page.invoke("frames", _params({}), timeout=call_timeout))

    def get_attribute(self, *, name: str, selector: str, call_timeout: float | None = None) -> AttributeValue:
        """Calls the catalog operation "get_attribute" on the page.

        Args:
            name: Attribute name, for example href.
            selector: CSS selector of the element.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("AttributeValue", self._page.invoke("get_attribute", _params({"name": name, "selector": selector}), timeout=call_timeout))

    def get_text(self, *, selector: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "get_text" on the page.

        Args:
            selector: CSS selector of the element.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("get_text", _params({"selector": selector}), timeout=call_timeout))

    def headers(self, *, headers_json: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "headers" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("headers", _params({"headers_json": headers_json}), timeout=call_timeout))

    def hover(self, *, target: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "hover" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("hover", _params({"target": target, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def info(self, *, call_timeout: float | None = None) -> PageInfo:
        """Calls the catalog operation "info" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("PageInfo", self._page.invoke("info", _params({}), timeout=call_timeout))

    def intercept_add(self, *, url_pattern: str, capture: str | None = None, respond: str | None = None, status: int | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "intercept.add" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("intercept.add", _params({"url_pattern": url_pattern, "capture": capture, "respond": respond, "status": status}), timeout=call_timeout))

    def intercept_list(self, *, call_timeout: float | None = None) -> list[InterceptRuleSummary]:
        """Calls the catalog operation "intercept.list" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[InterceptRuleSummary]", self._page.invoke("intercept.list", _params({}), timeout=call_timeout))

    def intercept_log(self, *, clear: bool | None = None, call_timeout: float | None = None) -> list[InterceptLogRecord]:
        """Calls the catalog operation "intercept.log" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[InterceptLogRecord]", self._page.invoke("intercept.log", _params({"clear": clear}), timeout=call_timeout))

    def intercept_remove(self, *, id: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "intercept.remove" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("intercept.remove", _params({"id": id}), timeout=call_timeout))

    def js_allow(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.allow" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", self._page.invoke("js.allow", _params({"domain": domain}), timeout=call_timeout))

    def js_block(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.block" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", self._page.invoke("js.block", _params({"domain": domain}), timeout=call_timeout))

    def js_list(self, *, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.list" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", self._page.invoke("js.list", _params({}), timeout=call_timeout))

    def js_mode(self, *, mode: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.mode" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", self._page.invoke("js.mode", _params({"mode": mode}), timeout=call_timeout))

    def js_remove(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.remove" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", self._page.invoke("js.remove", _params({"domain": domain}), timeout=call_timeout))

    def key(self, *, key: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "key" on the page.

        Args:
            key: Key to press, for example Enter, Tab, Escape, ArrowDown, or Backspace.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("key", _params({"key": key, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def key_down(self, *, key: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "key.down" on the page.

        Args:
            key: Key to hold or release, for example Shift, Control, or a.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("key.down", _params({"key": key}), timeout=call_timeout))

    def key_up(self, *, key: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "key.up" on the page.

        Args:
            key: Key to hold or release, for example Shift, Control, or a.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("key.up", _params({"key": key}), timeout=call_timeout))

    def load_state(self, *, path: str, no_navigate: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "load_state" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("load_state", _params({"path": path, "no_navigate": no_navigate}), timeout=call_timeout))

    def mouse_down(self, *, button: Literal["left", "middle", "right", "back", "forward"], x: float, y: float, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "mouse.down" on the page.

        Args:
            button: Mouse button to hold or release.
            x: Viewport horizontal coordinate in CSS pixels.
            y: Viewport vertical coordinate in CSS pixels.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("mouse.down", _params({"button": button, "x": x, "y": y}), timeout=call_timeout))

    def mouse_move(self, *, x: float, y: float, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "mouse.move" on the page.

        Args:
            x: Viewport horizontal coordinate in CSS pixels.
            y: Viewport vertical coordinate in CSS pixels.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("mouse.move", _params({"x": x, "y": y}), timeout=call_timeout))

    def mouse_up(self, *, button: Literal["left", "middle", "right", "back", "forward"], x: float, y: float, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "mouse.up" on the page.

        Args:
            button: Mouse button to hold or release.
            x: Viewport horizontal coordinate in CSS pixels.
            y: Viewport vertical coordinate in CSS pixels.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("mouse.up", _params({"button": button, "x": x, "y": y}), timeout=call_timeout))

    def network_clear(self, *, call_timeout: float | None = None) -> NetworkCleared:
        """Calls the catalog operation "network.clear" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkCleared", self._page.invoke("network.clear", _params({}), timeout=call_timeout))

    def network_export(self, *, path: str, format: str | None = None, settle_ms: int | None = None, call_timeout: float | None = None) -> NetworkExport:
        """Calls the catalog operation "network.export" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkExport", self._page.invoke("network.export", _params({"path": path, "format": format, "settle_ms": settle_ms}), timeout=call_timeout))

    def network_log(self, *, compact: bool | None = None, limit: int | None = None, method: str | None = None, pattern: str | None = None, since: int | None = None, status: int | None = None, call_timeout: float | None = None) -> NetworkLog:
        """Calls the catalog operation "network.log" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkLog", self._page.invoke("network.log", _params({"compact": compact, "limit": limit, "method": method, "pattern": pattern, "since": since, "status": status}), timeout=call_timeout))

    def network_record_start(self, *, clear: bool | None = None, max_body_bytes: int | None = None, no_bodies: bool | None = None, patterns: list[str] | None = None, call_timeout: float | None = None) -> NetworkRecording:
        """Calls the catalog operation "network.record.start" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkRecording", self._page.invoke("network.record.start", _params({"clear": clear, "max_body_bytes": max_body_bytes, "no_bodies": no_bodies, "patterns": patterns}), timeout=call_timeout))

    def network_record_status(self, *, call_timeout: float | None = None) -> NetworkRecording:
        """Calls the catalog operation "network.record.status" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkRecording", self._page.invoke("network.record.status", _params({}), timeout=call_timeout))

    def network_record_stop(self, *, call_timeout: float | None = None) -> NetworkRecording:
        """Calls the catalog operation "network.record.stop" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkRecording", self._page.invoke("network.record.stop", _params({}), timeout=call_timeout))

    def network_show(self, *, id: int, body: bool | None = None, max_body: int | None = None, call_timeout: float | None = None) -> NetworkShow:
        """Calls the catalog operation "network.show" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkShow", self._page.invoke("network.show", _params({"id": id, "body": body, "max_body": max_body}), timeout=call_timeout))

    def network_wait(self, *, include_existing: bool | None = None, method: str | None = None, pattern: str | None = None, since: int | None = None, status: int | None = None, timeout: int | None = None, call_timeout: float | None = None) -> NetworkMatch:
        """Calls the catalog operation "network.wait" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkMatch", self._page.invoke("network.wait", _params({"include_existing": include_existing, "method": method, "pattern": pattern, "since": since, "status": status, "timeout": timeout}), timeout=call_timeout))

    def observe(self, *, filter: str | None = None, max: int | None = None, structured: bool | None = None, call_timeout: float | None = None) -> str | StructuredObservation:
        """Calls the catalog operation "observe" on the page.

        Args:
            filter: Filter: 'inputs' for form elements, 'buttons' for buttons and links, or
                'all' for all observed elements.
            max: Maximum elements to return.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | StructuredObservation", self._page.invoke("observe", _params({"filter": filter, "max": max, "structured": structured}), timeout=call_timeout))

    def open(self, *, url: str, bypass_csp: bool | None = None, expect: Expectation | None = None, headers: Any = None, inject_js: str | None = None, load_state: str | None = None, operation_id: str | None = None, timeout_ms: int | None = None, user_agent: str | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "open" on the page.

        Args:
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("open", _params({"url": url, "bypass_csp": bypass_csp, "expect": expect, "headers": headers, "inject_js": inject_js, "load_state": load_state, "operation_id": operation_id, "timeout_ms": timeout_ms, "user_agent": user_agent}), timeout=call_timeout))

    def release_all_inputs(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "release_all_inputs" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("release_all_inputs", _params({}), timeout=call_timeout))

    def reload(self, *, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "reload" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("reload", _params({}), timeout=call_timeout))

    def save_state(self, *, path: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "save_state" on the page.

        Args:
            path: File path.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("save_state", _params({"path": path}), timeout=call_timeout))

    def screenshot(self, *, annotate: bool | None = None, clip: ScreenshotClip | None = None, format: Literal["png", "jpeg", "webp"] | None = None, full_page: bool | None = None, inline: bool | None = None, output: str | None = None, quality: int | None = None, call_timeout: float | None = None) -> InlineScreenshot | ScreenshotFile:
        """Calls the catalog operation "screenshot" on the page.

        Args:
            clip: Document-relative CSS pixel region; conflicts with full_page.
            format: Image format; PNG when omitted.
            full_page: Capture the whole scrollable page instead of the viewport.
            inline: Return the image as base64 dataBase64 instead of writing a file;
                conflicts with output.
            quality: JPEG or WebP quality, 0 to 100.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("InlineScreenshot | ScreenshotFile", self._page.invoke("screenshot", _params({"annotate": annotate, "clip": clip, "format": format, "full_page": full_page, "inline": inline, "output": output, "quality": quality}), timeout=call_timeout))

    def script_clear(self, *, call_timeout: float | None = None) -> ScriptClearResult:
        """Calls the catalog operation "script.clear" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptClearResult", self._page.invoke("script.clear", _params({}), timeout=call_timeout))

    def script_run(self, *, yaml: str, base_dir: str | None = None, params: dict[str, str] | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ScriptRunResult:
        """Calls the catalog operation "script.run" on the page.

        Args:
            yaml: Script YAML text, as script_save returned it, or any eoka-runner YAML.
            base_dir: Absolute directory that relative `include` paths in eoka-runner YAML
                resolve against. Defaults to the server's working directory.
            params: Values for the script's ${name} params, for example
                {"email":"ada@example.com","password":"..."}. Every required param needs
                a value.
            timeout_ms: Deadline for the whole replay in milliseconds. Defaults to 300000. Each
                step also keeps its own recorded timeout.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptRunResult", self._page.invoke("script.run", _params({"yaml": yaml, "base_dir": base_dir, "params": params, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def script_save(self, *, allow_unstable: bool | None = None, from_step: int | None = None, inline_values: bool | None = None, name: str | None = None, call_timeout: float | None = None) -> ScriptSaveResult:
        """Calls the catalog operation "script.save" on the page.

        Args:
            allow_unstable: Save steps whose target has no replayable locator. Off by default: such
                steps are refused with the reason, so act on them again with a role:,
                label:, placeholder: or css: target first.
            from_step: First recorded step to save, numbered as script_show lists them.
                Defaults to 1.
            inline_values: Write filled and typed text literally, passwords included. Off by
                default: each typed value becomes a required ${param} and never appears
                in the YAML.
            name: Script name written to the YAML. Defaults to "Recorded flow".
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptSaveResult", self._page.invoke("script.save", _params({"allow_unstable": allow_unstable, "from_step": from_step, "inline_values": inline_values, "name": name}), timeout=call_timeout))

    def script_show(self, *, call_timeout: float | None = None) -> ScriptTrace:
        """Calls the catalog operation "script.show" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptTrace", self._page.invoke("script.show", _params({}), timeout=call_timeout))

    def scroll(self, *, target: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> str | ActionResult:
        """Calls the catalog operation "scroll" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | ActionResult", self._page.invoke("scroll", _params({"target": target, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def select(self, *, target: str, value: str, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "select" on the page.

        Args:
            target: Target select element by scoped reference, text, CSS selector, id, or
                role.
            value: Option value or visible text to select.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("select", _params({"target": target, "value": value, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def set_cookie(self, *, name: str, value: str, domain: str | None = None, path: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "set_cookie" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("set_cookie", _params({"name": name, "value": value, "domain": domain, "path": path}), timeout=call_timeout))

    def set_storage(self, *, key: str, value: str, session_storage: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "set_storage" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("set_storage", _params({"key": key, "value": value, "session_storage": session_storage}), timeout=call_timeout))

    def snapshot(self, *, all: bool | None = None, interactive: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "snapshot" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("snapshot", _params({"all": all, "interactive": interactive}), timeout=call_timeout))

    def spa_info(self, *, call_timeout: float | None = None) -> SpaInfo:
        """Calls the catalog operation "spa.info" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("SpaInfo", self._page.invoke("spa.info", _params({}), timeout=call_timeout))

    def spa_navigate(self, *, path: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "spa.navigate" on the page.

        Args:
            path: Target path, for example /docs or /about.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("spa.navigate", _params({"path": path}), timeout=call_timeout))

    def storage(self, *, key: str | None = None, session_storage: bool | None = None, call_timeout: float | None = None) -> str | None | dict[str, str]:
        """Calls the catalog operation "storage" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | None | dict[str, str]", self._page.invoke("storage", _params({"key": key, "session_storage": session_storage}), timeout=call_timeout))

    def text(self, *, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "text" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("text", _params({}), timeout=call_timeout))

    def wait(self, *, expect: Expectation | None = None, load: str | None = None, ms: int | None = None, network_idle: int | None = None, selector: str | None = None, state: Literal["attached", "visible", "hidden"] | None = None, text: str | None = None, timeout: int | None = None, url: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wait" on the page.

        Args:
            network_idle: Wait until no XHR or fetch request has run for this many milliseconds.
            selector: CSS selector to wait for; see `state`.
            state: What the selector must become. Defaults to visible.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("wait", _params({"expect": expect, "load": load, "ms": ms, "network_idle": network_idle, "selector": selector, "state": state, "text": text, "timeout": timeout, "url": url}), timeout=call_timeout))

    def wasm_find(self, *, pattern: str, end: str | None = None, max: int | None = None, memory: str | None = None, start: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.find" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("wasm.find", _params({"pattern": pattern, "end": end, "max": max, "memory": memory, "start": start}), timeout=call_timeout))

    def wasm_info(self, *, call_timeout: float | None = None) -> list[WasmMemory]:
        """Calls the catalog operation "wasm.info" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[WasmMemory]", self._page.invoke("wasm.info", _params({}), timeout=call_timeout))

    def wasm_read(self, *, addr: str, len: int, memory: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.read" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("wasm.read", _params({"addr": addr, "len": len, "memory": memory}), timeout=call_timeout))

    def wasm_write(self, *, addr: str, hex: str, memory: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.write" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("wasm.write", _params({"addr": addr, "hex": hex, "memory": memory}), timeout=call_timeout))
