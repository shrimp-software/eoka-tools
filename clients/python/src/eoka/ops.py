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
    "ApiCallResult",
    "ApiPagination",
    "ApiParam",
    "ApiTokenSourceVariant1",
    "ApiTokenSourceVariant2",
    "ApiTokenSourceVariant3",
    "ApiTokenSourceVariant4",
    "ApiToken",
    "ApiEndpoint",
    "ApiSpec",
    "ApiCompileResult",
    "ApiExport",
    "ApiList",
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
    "ExtractedGroup",
    "PageExtract",
    "Clearance",
    "FetchedResponse",
    "FrameSummary",
    "AttributeValue",
    "PageInfo",
    "InterceptRuleSummary",
    "InterceptLogRecord",
    "ScriptPolicy",
    "Handoff",
    "LiveView",
    "LiveStopped",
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
    "PageRead",
    "ScreenshotClip",
    "InlineScreenshot",
    "ScreenshotFile",
    "ScriptClearResult",
    "KeptScript",
    "ScriptList",
    "ScriptFailedStep",
    "AgentControl",
    "AgentTab",
    "AgentObservation",
    "ScriptStepSummary",
    "ScriptRetarget",
    "ScriptRunResult",
    "ScriptSaveResult",
    "ScriptTraceStepVariant1",
    "ScriptDialogVariant2",
    "ScriptFrame",
    "ScriptTraceStepVariant2",
    "ScriptTrace",
    "SpaInfo",
    "WasmMemory",
]

METHODS: tuple[str, ...] = (
    "api.call",
    "api.compile",
    "api.export",
    "api.list",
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
    "extract",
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
    "live.handoff",
    "live.start",
    "live.stop",
    "live.wait",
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
    "network.replay",
    "network.show",
    "network.wait",
    "open",
    "read",
    "release_all_inputs",
    "reload",
    "save_state",
    "screenshot",
    "script.clear",
    "script.list",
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


class ApiCallResult(TypedDict):
    """Part of a catalog operation's result."""

    data: Any
    """The response body: JSON when it parses, text otherwise."""
    next: NotRequired[dict[str, Any] | None]
    """Args for the next page, when the endpoint pages and there is one. Pass them to
    api_call as args.
    """
    refreshed: NotRequired[bool]
    """The first attempt was refused, so the page was loaded to refresh cookies and
    tokens before this one.
    """
    status: int
    """The "status" field."""


class ApiPagination(TypedDict):
    """Part of a catalog operation's result."""

    kind: Literal["page", "offset", "cursor"]
    """The "kind" field."""
    next: NotRequired[str | None]
    """JSON pointer to the next cursor in a response, or to the list an offset counts."""
    param: str
    """The param that selects the page."""


ApiParam = TypedDict("ApiParam", {"default": NotRequired[Any], "example": NotRequired[Any], "in": Literal["path", "query", "body", "header"], "required": NotRequired[bool], "type": Literal["string", "integer", "number", "boolean", "object", "array"]})
"""Part of a catalog operation's result."""


class ApiTokenSourceVariant1(TypedDict):
    """A cookie of the site, by name."""

    kind: Literal["cookie"]
    """The "kind" field."""
    name: str
    """The "name" field."""


class ApiTokenSourceVariant2(TypedDict):
    """The content of a <meta name> tag on the page."""

    kind: Literal["meta"]
    """The "kind" field."""
    name: str
    """The "name" field."""


class ApiTokenSourceVariant3(TypedDict):
    """The value of a named <input> on the page."""

    kind: Literal["input"]
    """The "kind" field."""
    name: str
    """The "name" field."""


class ApiTokenSourceVariant4(TypedDict):
    """A localStorage or sessionStorage key of the site."""

    kind: Literal["storage"]
    """The "kind" field."""
    name: str
    """The "name" field."""


ApiToken = TypedDict("ApiToken", {"from": ApiTokenSourceVariant1 | ApiTokenSourceVariant2 | ApiTokenSourceVariant3 | ApiTokenSourceVariant4, "in": Literal["path", "query", "body", "header"], "name": str, "prefix": NotRequired[str]})
"""Part of a catalog operation's result."""


class ApiEndpoint(TypedDict):
    """Part of a catalog operation's result."""

    body: NotRequired[Literal["json", "form"] | None]
    """How body params are encoded."""
    headers: NotRequired[dict[str, str]]
    """Headers the page sent with the same value every time."""
    method: str
    """The "method" field."""
    pagination: NotRequired[ApiPagination | None]
    """The "pagination" field; absent when the server omits it."""
    params: NotRequired[dict[str, ApiParam]]
    """The "params" field; absent when the server omits it."""
    path: str
    """Path on the site; {name} marks a path param."""
    returns: NotRequired[Any]
    """JSON Schema of the response, inferred from the captured responses."""
    tokens: NotRequired[list[ApiToken]]
    """Values read fresh on every call, such as CSRF tokens."""


class ApiSpec(TypedDict):
    """A site's JSON API as api_compile wrote it from captured traffic: the endpoints
    the page called, their params, where their tokens come from and how they page.
    """

    endpoints: dict[str, ApiEndpoint]
    """Endpoints by tool name."""
    name: str
    """The name the API was kept under."""
    page: str
    """Page the traffic was captured on. Calls are sent from a tab on the site; when
    tokens or cookies go stale this page is loaded once to refresh them.
    """
    site: str
    """Origin every endpoint path is relative to."""


class ApiCompileResult(TypedDict):
    """Part of a catalog operation's result."""

    kept: str
    """Library name; pass it to api_call as name."""
    spec: ApiSpec
    """A site's JSON API as api_compile wrote it from captured traffic: the endpoints
    the page called, their params, where their tokens come from and how they page.
    """
    warnings: list[str]
    """Requests left out, and values compile could not trace."""


class ApiExport(TypedDict):
    """Part of a catalog operation's result."""

    text: str
    """The exported file's text."""


class ApiList(TypedDict):
    """Part of a catalog operation's result."""

    apis: list[ApiSpec]
    """The "apis" field."""


class FrameContext(TypedDict):
    """Part of a catalog operation's result."""

    headings: list[str]
    """The "headings" field."""
    messages: list[str]
    """The "messages" field."""
    text_excerpt: str
    """The "text_excerpt" field."""
    title: str
    """The "title" field."""
    truncated: bool
    """The "truncated" field."""
    url: str
    """The "url" field."""


class PageContext(TypedDict):
    """Part of a catalog operation's result."""

    frames: NotRequired[list[FrameContext]]
    """The "frames" field; absent when the server omits it."""
    headings: list[str]
    """The "headings" field."""
    messages: list[str]
    """The "messages" field."""
    ready_state: str
    """The "ready_state" field."""
    tab_id: str
    """The "tab_id" field."""
    text_excerpt: str
    """The "text_excerpt" field."""
    title: str
    """The "title" field."""
    truncated: bool
    """The "truncated" field."""
    url: str
    """The "url" field."""


class ErrorContext(TypedDict):
    """Part of a catalog operation's result."""

    action_status: NotRequired[Literal["not_attempted", "may_have_executed"] | None]
    """The "action_status" field; absent when the server omits it."""
    download_id: NotRequired[str | None]
    """The "download_id" field; absent when the server omits it."""
    operation_id: NotRequired[str | None]
    """The "operation_id" field; absent when the server omits it."""
    page: NotRequired[PageContext | None]
    """The "page" field; absent when the server omits it."""
    phase: NotRequired[str | None]
    """The "phase" field; absent when the server omits it."""


class ErrorDetail(TypedDict):
    """Part of a catalog operation's result."""

    code: str
    """The "code" field."""
    context: NotRequired[ErrorContext | None]
    """The "context" field; absent when the server omits it."""
    hint: NotRequired[str | None]
    """The "hint" field; absent when the server omits it."""
    message: str
    """The "message" field."""
    retryable: NotRequired[bool | None]
    """The "retryable" field; absent when the server omits it."""


class ActionReceipt(TypedDict):
    """Evidence about an action, deliberately excluding input values and page text.
    Times serialize as Unix milliseconds (`started_at_ms`, `finished_at_ms`) and the
    duration as `elapsed_ms`.
    """

    action: Literal["click", "double_click", "hover", "fill", "type", "select", "upload", "press_key", "submit", "focus", "scroll_into_view", "drag", "navigate", "reload", "history", "back", "forward"]
    """Action kind, without submitted values."""
    already_satisfied: bool
    """Whether the intrinsic result required no mutation."""
    cleanup_pending: bool
    """Whether input release is continuing after return."""
    destination_target_id: NotRequired[str | None]
    """Page that satisfied the completion expectation, if known."""
    dialog: NotRequired[Literal["alert", "confirm", "prompt", "beforeunload"] | None]
    """The kind of JavaScript dialog the action opened and left open, if any (read it
    with [`Page::dialog`](crate::Page::dialog)).
    """
    dispatch: Literal["not_sent", "may_have_been_sent", "acknowledged"]
    """Evidence about primary command dispatch."""
    download_guid: NotRequired[str | None]
    """Native GUID observed for a download expectation."""
    effect: NotRequired[Literal["none", "dom_change", "value_change", "same_document_navigation", "navigation", "form_submit", "download", "new_tab"] | None]
    """What a click without an expectation visibly did, or `ValueChange` when the page
    keeps a filled value in its own format ("4242 4242 ..."); absent otherwise.
    """
    elapsed_ms: int
    """Elapsed wall-clock time."""
    finished_at_ms: int
    """When this receipt was produced."""
    outcome: Literal["not_dispatched", "outcome_unknown", "verified_complete"]
    """Conservative classification of the result."""
    preparation_may_have_executed: bool
    """Whether focus, scrolling, or other preparatory input may have run."""
    started_at_ms: int
    """When the action was admitted."""
    target_id: str
    """Chrome target identifier."""
    verification: NotRequired[Literal["document_ready", "download_started", "already_satisfied", "all", "enabled", "focused", "hovered", "inViewport", "url", "visible", "hidden", "text", "value", "checked", "selected", "files", "network_idle"] | None]
    """What proved completion; `Some` exactly when `outcome` is `VerifiedComplete`."""


class ActionResult(TypedDict):
    """Part of a catalog operation's result."""

    action: str
    """The "action" field."""
    dispatch_intent: bool
    """The "dispatch_intent" field."""
    error: NotRequired[ErrorDetail | None]
    """The "error" field; absent when the server omits it."""
    error_code: NotRequired[str | None]
    """The "error_code" field; absent when the server omits it."""
    finished_at_ms: NotRequired[int | None]
    """The "finished_at_ms" field; absent when the server omits it."""
    id: str
    """The "id" field."""
    outcome: Literal["not_dispatched", "outcome_unknown", "verified_complete"]
    """Whether completion is proven, uncertain, or undispatched."""
    preparation_intent: bool
    """The "preparation_intent" field."""
    receipt: NotRequired[ActionReceipt | None]
    """The "receipt" field; absent when the server omits it."""
    runtime_id: str
    """The "runtime_id" field."""
    started_at_ms: int
    """The "started_at_ms" field."""
    state: Literal["running", "finished", "interrupted", "expired"]
    """The "state" field."""
    status: Literal["running", "verified_complete", "not_dispatched", "outcome_unknown"]
    """The "status" field."""
    target_id: str
    """The "target_id" field."""


class CaptchaDatadomeResult(TypedDict):
    """Part of a catalog operation's result."""

    elapsed_ms: int
    """The "elapsed_ms" field."""
    outcome: Literal["challenge_cleared", "not_present", "blocked", "ip_banned", "failed"]
    """The "outcome" field."""
    tab_id: str
    """The "tab_id" field."""


class CaptchaDetection(TypedDict):
    """Part of a catalog operation's result."""

    detected: bool
    """The "detected" field."""
    sitekey: NotRequired[str | None]
    """The "sitekey" field; absent when the server omits it."""
    type: NotRequired[str | None]
    """The "type" field; absent when the server omits it."""


class ClickAfter(TypedDict):
    """Part of a catalog operation's result."""

    clicked: str
    """The "clicked" field."""
    target: str
    """The "target" field."""


class CaptchaInjectResult(TypedDict):
    """Part of a catalog operation's result."""

    callbacks: list[str]
    """The "callbacks" field."""
    click_after: NotRequired[ClickAfter | None]
    """The "click_after" field; absent when the server omits it."""
    created: list[str]
    """The "created" field."""
    errors: list[str]
    """The "errors" field."""
    kind: str
    """The "kind" field."""
    next_action: NotRequired[str | None]
    """The "next_action" field; absent when the server omits it."""
    solverUserAgent: NotRequired[str | None]
    """The "solverUserAgent" field; absent when the server omits it."""
    updated_count: int
    """The "updated_count" field."""


class CaptchaTurnstileResult(TypedDict):
    """Part of a catalog operation's result."""

    clicks: int
    """The "clicks" field."""
    elapsed_ms: int
    """The "elapsed_ms" field."""
    tab_id: str
    """The "tab_id" field."""


class ShadowClick(TypedDict):
    """Part of a catalog operation's result."""

    frame_id: str
    """The "frame_id" field."""
    selector: str
    """The "selector" field."""
    x: float
    """The "x" field."""
    y: float
    """The "y" field."""


class ConsoleEntry(TypedDict):
    """Part of a catalog operation's result."""

    level: Literal["log", "warn", "error", "info", "debug"]
    """The "level" field."""
    text: str
    """The "text" field."""
    ts: int
    """The "ts" field."""


class CookiePartition(TypedDict):
    """Part of a catalog operation's result."""

    hasCrossSiteAncestor: NotRequired[bool]
    """The "hasCrossSiteAncestor" field; absent when the server omits it."""
    topLevelSite: str
    """The "topLevelSite" field."""


class Cookie(TypedDict):
    """Part of a catalog operation's result."""

    domain: str
    """The "domain" field."""
    expires: NotRequired[float | None]
    """The "expires" field; absent when the server omits it."""
    httpOnly: bool
    """The "httpOnly" field."""
    name: str
    """The "name" field."""
    partitionKey: NotRequired[CookiePartition | None]
    """The "partitionKey" field; absent when the server omits it."""
    path: str
    """The "path" field."""
    sameSite: NotRequired[str | None]
    """The "sameSite" field; absent when the server omits it."""
    secure: bool
    """The "secure" field."""
    value: str
    """The "value" field."""


class DownloadResult(TypedDict):
    """Part of a catalog operation's result."""

    completion: NotRequired[str | None]
    """The "completion" field; absent when the server omits it."""
    created_at_ms: int
    """The "created_at_ms" field."""
    error: NotRequired[ErrorDetail | None]
    """The "error" field; absent when the server omits it."""
    id: str
    """The "id" field."""
    native_complete: NotRequired[bool]
    """The "native_complete" field; absent when the server omits it."""
    native_guid: NotRequired[str | None]
    """The "native_guid" field; absent when the server omits it."""
    output: str
    """The "output" field."""
    published_path: NotRequired[str | None]
    """The "published_path" field; absent when the server omits it."""
    received_bytes: int
    """The "received_bytes" field."""
    sha256: NotRequired[str | None]
    """The "sha256" field; absent when the server omits it."""
    source_url: NotRequired[str | None]
    """The "source_url" field; absent when the server omits it."""
    staging_path: NotRequired[str | None]
    """The "staging_path" field; absent when the server omits it."""
    state: Literal["pending", "downloading", "verifying", "completed", "canceled", "failed"]
    """The "state" field."""
    suggested_filename: NotRequired[str | None]
    """The "suggested_filename" field; absent when the server omits it."""
    tab_id: str
    """The "tab_id" field."""
    total_bytes: NotRequired[int | None]
    """The "total_bytes" field; absent when the server omits it."""
    updated_at_ms: int
    """The "updated_at_ms" field."""


class DownloadRecord(TypedDict):
    """Part of a catalog operation's result."""

    created_at_ms: int
    """The "created_at_ms" field."""
    error: NotRequired[ErrorDetail | None]
    """The "error" field; absent when the server omits it."""
    id: str
    """The "id" field."""
    native_complete: NotRequired[bool]
    """The "native_complete" field; absent when the server omits it."""
    native_guid: NotRequired[str | None]
    """The "native_guid" field; absent when the server omits it."""
    output: str
    """The "output" field."""
    published_path: NotRequired[str | None]
    """The "published_path" field; absent when the server omits it."""
    received_bytes: int
    """The "received_bytes" field."""
    sha256: NotRequired[str | None]
    """The "sha256" field; absent when the server omits it."""
    source_url: NotRequired[str | None]
    """The "source_url" field; absent when the server omits it."""
    staging_path: NotRequired[str | None]
    """The "staging_path" field; absent when the server omits it."""
    state: Literal["pending", "downloading", "verifying", "completed", "canceled", "failed"]
    """The "state" field."""
    suggested_filename: NotRequired[str | None]
    """The "suggested_filename" field; absent when the server omits it."""
    tab_id: str
    """The "tab_id" field."""
    total_bytes: NotRequired[int | None]
    """The "total_bytes" field; absent when the server omits it."""
    updated_at_ms: int
    """The "updated_at_ms" field."""


class StorageDump(TypedDict):
    """Part of a catalog operation's result."""

    localStorage: dict[str, str]
    """The "localStorage" field."""
    sessionStorage: dict[str, str]
    """The "sessionStorage" field."""


class Viewport(TypedDict):
    """Part of a catalog operation's result."""

    dpr: float
    """The "dpr" field."""
    height: int
    """The "height" field."""
    mobile: bool
    """The "mobile" field."""
    width: int
    """The "width" field."""


class PageError(TypedDict):
    """Part of a catalog operation's result."""

    col: int
    """The "col" field."""
    line: int
    """The "line" field."""
    message: str
    """The "message" field."""
    source: str
    """The "source" field."""
    stack: str
    """The "stack" field."""
    ts: int
    """The "ts" field."""


class Existence(TypedDict):
    """Part of a catalog operation's result."""

    exists: bool
    """The "exists" field."""


class ExtractedGroup(TypedDict):
    """Part of a catalog operation's result."""

    columns: list[str]
    """The "columns" field."""
    count: int
    """The "count" field."""
    frame: NotRequired[str | None]
    """The "frame" field; absent when the server omits it."""
    kind: str
    """The "kind" field."""
    name: NotRequired[str]
    """The "name" field; absent when the server omits it."""
    rows: list[list[str]]
    """The "rows" field."""
    selector: str
    """The "selector" field."""


class PageExtract(TypedDict):
    """Part of a catalog operation's result."""

    data: NotRequired[Any]
    """The "data" field; absent when the server omits it."""
    fields: NotRequired[dict[str, str]]
    """The "fields" field; absent when the server omits it."""
    groups: NotRequired[list[ExtractedGroup]]
    """The "groups" field; absent when the server omits it."""
    missing: NotRequired[list[str]]
    """The "missing" field; absent when the server omits it."""
    structured: NotRequired[list[Any]]
    """The "structured" field; absent when the server omits it."""
    truncated: bool
    """The "truncated" field."""
    url: str
    """The "url" field."""


class Clearance(TypedDict):
    """Part of a catalog operation's result."""

    elapsedMs: int
    """The "elapsedMs" field."""
    expires: NotRequired[float | None]
    """The "expires" field; absent when the server omits it."""
    vendor: Literal["cloudflare", "datadome", "akamai"]
    """The "vendor" field."""


class FetchedResponse(TypedDict):
    """Part of a catalog operation's result."""

    body: str
    """The "body" field."""
    bodyOmitted: NotRequired[str | None]
    """The "bodyOmitted" field; absent when the server omits it."""
    bytesRead: int
    """The "bytesRead" field."""
    clearance: NotRequired[Clearance | None]
    """The "clearance" field; absent when the server omits it."""
    headers: dict[str, str]
    """The "headers" field."""
    redirected: bool
    """The "redirected" field."""
    status: int
    """The "status" field."""
    statusText: str
    """The "statusText" field."""
    truncated: bool
    """The "truncated" field."""
    type: str
    """The "type" field."""
    url: str
    """The "url" field."""


class FrameSummary(TypedDict):
    """Part of a catalog operation's result."""

    id: str
    """The "id" field."""
    name: NotRequired[str | None]
    """The "name" field; absent when the server omits it."""
    url: str
    """The "url" field."""


class AttributeValue(TypedDict):
    """Part of a catalog operation's result."""

    value: NotRequired[str | None]
    """The "value" field; absent when the server omits it."""


class PageInfo(TypedDict):
    """Part of a catalog operation's result."""

    title: str
    """The "title" field."""
    url: str
    """The "url" field."""


class InterceptRuleSummary(TypedDict):
    """Part of a catalog operation's result."""

    capture: NotRequired[str | None]
    """The "capture" field; absent when the server omits it."""
    id: int
    """The "id" field."""
    pattern: str
    """The "pattern" field."""
    respond: NotRequired[str | None]
    """The "respond" field; absent when the server omits it."""
    status: int
    """The "status" field."""


class InterceptLogRecord(TypedDict):
    """Part of a catalog operation's result."""

    action: str
    """The "action" field."""
    has_body: bool
    """The "has_body" field."""
    method: str
    """The "method" field."""
    network_entry_id: NotRequired[int | None]
    """The "network_entry_id" field; absent when the server omits it."""
    network_id: NotRequired[str | None]
    """The "network_id" field; absent when the server omits it."""
    rule_id: int
    """The "rule_id" field."""
    session_id: NotRequired[str | None]
    """The "session_id" field; absent when the server omits it."""
    url: str
    """The "url" field."""


class ScriptPolicy(TypedDict):
    """Part of a catalog operation's result."""

    allow: list[str]
    """The "allow" field."""
    block: list[str]
    """The "block" field."""
    mode: Literal["allow-all", "block-all"]
    """The "mode" field."""


class Handoff(TypedDict):
    """Part of a catalog operation's result."""

    ended_at_ms: NotRequired[int | None]
    """The "ended_at_ms" field; absent when the server omits it."""
    note: NotRequired[str | None]
    """What the person typed when handing back. Untrusted text."""
    reason: str
    """The "reason" field."""
    requested_at_ms: int
    """The "requested_at_ms" field."""
    state: Literal["with_human", "returned", "cancelled"]
    """The "state" field."""


class LiveView(TypedDict):
    """Part of a catalog operation's result."""

    control: bool
    """Whether viewers can use the mouse and keyboard right now."""
    handoff: NotRequired[Handoff | None]
    """The "handoff" field; absent when the server omits it."""
    tab_id: NotRequired[str | None]
    """The "tab_id" field; absent when the server omits it."""
    url: str
    """Local URL of the live view. It carries a secret token after #: give it only to
    the person who should see and control this browser.
    """
    viewers: int
    """The "viewers" field."""


class LiveStopped(TypedDict):
    """Part of a catalog operation's result."""

    handoff: NotRequired[Handoff | None]
    """The "handoff" field; absent when the server omits it."""
    stopped: bool
    """The "stopped" field."""


class NetworkMeta(TypedDict):
    """Part of a catalog operation's result."""

    active: bool
    """The "active" field."""
    body_failed: int
    """The "body_failed" field."""
    body_pending: int
    """The "body_pending" field."""
    entry_count: int
    """The "entry_count" field."""
    in_flight: int
    """The "in_flight" field."""
    last_id: int
    """The "last_id" field."""
    namespace: str
    """The "namespace" field."""
    next_since: int
    """The "next_since" field."""
    suggested_commands: list[str]
    """The "suggested_commands" field."""
    warnings: list[str]
    """The "warnings" field."""


class NetworkCleared(TypedDict):
    """Part of a catalog operation's result."""

    cleared: bool
    """The "cleared" field."""
    meta: NetworkMeta
    """The "meta" field."""


class NetworkExport(TypedDict):
    """Part of a catalog operation's result."""

    body_omitted: int
    """The "body_omitted" field."""
    body_pending: int
    """The "body_pending" field."""
    entries: int
    """The "entries" field."""
    exported: int
    """The "exported" field."""
    format: str
    """The "format" field."""
    meta: NetworkMeta
    """The "meta" field."""
    path: str
    """The "path" field."""
    skipped_in_flight: int
    """The "skipped_in_flight" field."""
    warnings: list[str]
    """The "warnings" field."""


class NetworkBodySummary(TypedDict):
    """Part of a catalog operation's result."""

    base64: bool
    """The "base64" field."""
    bytes: int
    """The "bytes" field."""
    omitted: NotRequired[str | None]
    """The "omitted" field; absent when the server omits it."""


class NetworkLogEntry(TypedDict):
    """Part of a catalog operation's result."""

    complete: bool
    """The "complete" field."""
    duration_ms: float
    """The "duration_ms" field."""
    failed: NotRequired[str | None]
    """The "failed" field; absent when the server omits it."""
    id: int
    """The "id" field."""
    method: str
    """The "method" field."""
    request_body: NotRequired[NetworkBodySummary | None]
    """The "request_body" field; absent when the server omits it."""
    resource_type: NotRequired[str | None]
    """The "resource_type" field; absent when the server omits it."""
    response_body: NotRequired[NetworkBodySummary | None]
    """The "response_body" field; absent when the server omits it."""
    status: NotRequired[int | None]
    """The "status" field; absent when the server omits it."""
    url: str
    """The "url" field."""


class NetworkCompactEntry(TypedDict):
    """Part of a catalog operation's result."""

    complete: bool
    """The "complete" field."""
    id: int
    """The "id" field."""
    method: str
    """The "method" field."""
    status: NotRequired[int | None]
    """The "status" field; absent when the server omits it."""
    url: str
    """The "url" field."""


class NetworkLogFilters(TypedDict):
    """Part of a catalog operation's result."""

    compact: bool
    """The "compact" field."""
    limit: int
    """The "limit" field."""
    method: NotRequired[str | None]
    """The "method" field; absent when the server omits it."""
    pattern: NotRequired[str | None]
    """The "pattern" field; absent when the server omits it."""
    since: NotRequired[int | None]
    """The "since" field; absent when the server omits it."""
    status: NotRequired[int | None]
    """The "status" field; absent when the server omits it."""


class NetworkLog(TypedDict):
    """Part of a catalog operation's result."""

    count: int
    """The "count" field."""
    entries: list[NetworkLogEntry | NetworkCompactEntry]
    """The "entries" field."""
    filters: NetworkLogFilters
    """The "filters" field."""
    meta: NetworkMeta
    """The "meta" field."""


class NetworkStatus(TypedDict):
    """Part of a catalog operation's result."""

    active: bool
    """The "active" field."""
    body_failed: int
    """The "body_failed" field."""
    body_limit_bytes: int
    """The "body_limit_bytes" field."""
    body_pending: int
    """The "body_pending" field."""
    captured_body_bytes: int
    """The "captured_body_bytes" field."""
    dropped_events: int
    """The "dropped_events" field."""
    entry_count: int
    """The "entry_count" field."""
    in_flight: int
    """The "in_flight" field."""
    lagged_events: int
    """The "lagged_events" field."""
    last_id: int
    """The "last_id" field."""
    next_since: int
    """The "next_since" field."""
    patterns: list[str]
    """The "patterns" field."""
    per_body_limit_bytes: int
    """The "per_body_limit_bytes" field."""
    session_id: NotRequired[str | None]
    """The "session_id" field; absent when the server omits it."""
    started_at: NotRequired[int | None]
    """The "started_at" field; absent when the server omits it."""
    target_id: NotRequired[str | None]
    """The "target_id" field; absent when the server omits it."""


class NetworkRecording(TypedDict):
    """Part of a catalog operation's result."""

    meta: NetworkMeta
    """The "meta" field."""
    status: NetworkStatus
    """The "status" field."""


class NetworkRequestDetail(TypedDict):
    """Part of a catalog operation's result."""

    headers: dict[str, str]
    """The "headers" field."""
    headers_text: NotRequired[str | None]
    """The "headers_text" field; absent when the server omits it."""
    post_data: NotRequired[NetworkBodySummary | None]
    """The "post_data" field; absent when the server omits it."""


class NetworkResponseDetail(TypedDict):
    """Part of a catalog operation's result."""

    body: NotRequired[NetworkBodySummary | None]
    """The "body" field; absent when the server omits it."""
    encoded_data_length: NotRequired[float | None]
    """The "encoded_data_length" field; absent when the server omits it."""
    headers: dict[str, str]
    """The "headers" field."""
    headers_text: NotRequired[str | None]
    """The "headers_text" field; absent when the server omits it."""
    mime_type: NotRequired[str | None]
    """The "mime_type" field; absent when the server omits it."""
    protocol: NotRequired[str | None]
    """The "protocol" field; absent when the server omits it."""
    redirect_url: NotRequired[str | None]
    """The "redirect_url" field; absent when the server omits it."""
    remote_ip: NotRequired[str | None]
    """The "remote_ip" field; absent when the server omits it."""
    remote_port: NotRequired[int | None]
    """The "remote_port" field; absent when the server omits it."""
    status: NotRequired[int | None]
    """The "status" field; absent when the server omits it."""
    status_text: NotRequired[str | None]
    """The "status_text" field; absent when the server omits it."""
    timing: NotRequired[dict[str, float] | None]
    """The "timing" field; absent when the server omits it."""


class NetworkEntryDetail(TypedDict):
    """Part of a catalog operation's result."""

    canceled: bool
    """The "canceled" field."""
    complete: bool
    """The "complete" field."""
    duration_ms: float
    """The "duration_ms" field."""
    failure: NotRequired[str | None]
    """The "failure" field; absent when the server omits it."""
    hop: int
    """The "hop" field."""
    id: int
    """The "id" field."""
    method: str
    """The "method" field."""
    request: NetworkRequestDetail
    """The "request" field."""
    request_id: str
    """The "request_id" field."""
    resource_type: NotRequired[str | None]
    """The "resource_type" field; absent when the server omits it."""
    response: NetworkResponseDetail
    """The "response" field."""
    session_id: str
    """The "session_id" field."""
    started_at: NotRequired[float | None]
    """The "started_at" field; absent when the server omits it."""
    target_id: str
    """The "target_id" field."""
    url: str
    """The "url" field."""


class NetworkBody(TypedDict):
    """Part of a catalog operation's result."""

    base64: bool
    """The "base64" field."""
    bytes: int
    """The "bytes" field."""
    mime_type: NotRequired[str | None]
    """The "mime_type" field; absent when the server omits it."""
    omitted: NotRequired[str | None]
    """The "omitted" field; absent when the server omits it."""
    text: NotRequired[str | None]
    """The "text" field; absent when the server omits it."""
    truncated: NotRequired[bool | None]
    """The "truncated" field; absent when the server omits it."""


class NetworkRequestDetail2(TypedDict):
    """Part of a catalog operation's result."""

    headers: dict[str, str]
    """The "headers" field."""
    headers_text: NotRequired[str | None]
    """The "headers_text" field; absent when the server omits it."""
    post_data: NotRequired[NetworkBody | None]
    """The "post_data" field; absent when the server omits it."""


class NetworkResponseDetail2(TypedDict):
    """Part of a catalog operation's result."""

    body: NotRequired[NetworkBody | None]
    """The "body" field; absent when the server omits it."""
    encoded_data_length: NotRequired[float | None]
    """The "encoded_data_length" field; absent when the server omits it."""
    headers: dict[str, str]
    """The "headers" field."""
    headers_text: NotRequired[str | None]
    """The "headers_text" field; absent when the server omits it."""
    mime_type: NotRequired[str | None]
    """The "mime_type" field; absent when the server omits it."""
    protocol: NotRequired[str | None]
    """The "protocol" field; absent when the server omits it."""
    redirect_url: NotRequired[str | None]
    """The "redirect_url" field; absent when the server omits it."""
    remote_ip: NotRequired[str | None]
    """The "remote_ip" field; absent when the server omits it."""
    remote_port: NotRequired[int | None]
    """The "remote_port" field; absent when the server omits it."""
    status: NotRequired[int | None]
    """The "status" field; absent when the server omits it."""
    status_text: NotRequired[str | None]
    """The "status_text" field; absent when the server omits it."""
    timing: NotRequired[dict[str, float] | None]
    """The "timing" field; absent when the server omits it."""


class NetworkEntryDetail2(TypedDict):
    """Part of a catalog operation's result."""

    canceled: bool
    """The "canceled" field."""
    complete: bool
    """The "complete" field."""
    duration_ms: float
    """The "duration_ms" field."""
    failure: NotRequired[str | None]
    """The "failure" field; absent when the server omits it."""
    hop: int
    """The "hop" field."""
    id: int
    """The "id" field."""
    method: str
    """The "method" field."""
    request: NetworkRequestDetail2
    """The "request" field."""
    request_id: str
    """The "request_id" field."""
    resource_type: NotRequired[str | None]
    """The "resource_type" field; absent when the server omits it."""
    response: NetworkResponseDetail2
    """The "response" field."""
    session_id: str
    """The "session_id" field."""
    started_at: NotRequired[float | None]
    """The "started_at" field; absent when the server omits it."""
    target_id: str
    """The "target_id" field."""
    url: str
    """The "url" field."""


class NetworkShow(TypedDict):
    """Part of a catalog operation's result."""

    entry: NetworkEntryDetail | NetworkEntryDetail2
    """The "entry" field."""
    meta: NetworkMeta
    """The "meta" field."""


class NetworkMatch(TypedDict):
    """Part of a catalog operation's result."""

    entry: NetworkLogEntry
    """The "entry" field."""
    matched: bool
    """The "matched" field."""
    meta: NetworkMeta
    """The "meta" field."""


class PageRead(TypedDict):
    """Part of a catalog operation's result."""

    next_offset: NotRequired[int | None]
    """The "next_offset" field; absent when the server omits it."""
    text: str
    """The "text" field."""
    title: str
    """The "title" field."""
    truncated: bool
    """The "truncated" field."""
    url: str
    """The "url" field."""


class ScreenshotClip(TypedDict):
    """Part of the screenshot operation's input."""

    height: float
    """The "height" field; required."""
    width: float
    """The "width" field; required."""
    x: float
    """The "x" field; required."""
    y: float
    """The "y" field; required."""


class InlineScreenshot(TypedDict):
    """Part of a catalog operation's result."""

    dataBase64: str
    """The "dataBase64" field."""
    elements: NotRequired[str | None]
    """The "elements" field; absent when the server omits it."""


class ScreenshotFile(TypedDict):
    """Part of a catalog operation's result."""

    bytes: int
    """The "bytes" field."""
    elements: NotRequired[str | None]
    """The "elements" field; absent when the server omits it."""
    mimeType: str
    """The "mimeType" field."""
    path: str
    """The "path" field."""
    size: int
    """The "size" field."""


class ScriptClearResult(TypedDict):
    """Part of a catalog operation's result."""

    cleared: int
    """The "cleared" field."""


class KeptScript(TypedDict):
    """Part of a catalog operation's result."""

    name: str
    """Library name; pass it to script_run as name."""
    params: list[str]
    """Params script_run needs values for."""
    steps: int
    """Steps in the script, the starting navigation included."""
    title: str
    """The name the script was saved with."""
    url: str
    """URL the script starts at."""


class ScriptList(TypedDict):
    """Part of a catalog operation's result."""

    scripts: list[KeptScript]
    """Kept scripts, by name."""


class ScriptFailedStep(TypedDict):
    """Part of a catalog operation's result."""

    action: str
    """The "action" field."""
    detail: NotRequired[str | None]
    """The "detail" field; absent when the server omits it."""
    error: NotRequired[ErrorDetail | None]
    """The "error" field; absent when the server omits it."""
    frame: NotRequired[str | None]
    """The iframe the step acts in, as its saved address describes it."""
    index: int
    """The "index" field."""
    locator: NotRequired[str | None]
    """The "locator" field; absent when the server omits it."""
    operation_id: NotRequired[str | None]
    """The "operation_id" field; absent when the server omits it."""
    result: NotRequired[Any]
    """The step's own reply data, such as its operation record."""
    status: Literal["running", "verified_complete", "not_dispatched", "outcome_unknown"]
    """The "status" field."""
    url: NotRequired[str | None]
    """The "url" field; absent when the server omits it."""


class AgentControl(TypedDict):
    """Part of a catalog operation's result."""

    checked: NotRequired[bool | None]
    """The "checked" field; absent when the server omits it."""
    disabled: NotRequired[bool]
    """The "disabled" field; absent when the server omits it."""
    editable: NotRequired[bool]
    """The "editable" field; absent when the server omits it."""
    expanded: NotRequired[bool | None]
    """The "expanded" field; absent when the server omits it."""
    focused: NotRequired[bool]
    """The "focused" field; absent when the server omits it."""
    frame: NotRequired[str | None]
    """The "frame" field; absent when the server omits it."""
    invalid: NotRequired[bool]
    """The "invalid" field; absent when the server omits it."""
    name: str
    """The "name" field."""
    options: NotRequired[list[str]]
    """The "options" field; absent when the server omits it."""
    readonly: NotRequired[bool]
    """The "readonly" field; absent when the server omits it."""
    required: NotRequired[bool]
    """The "required" field; absent when the server omits it."""
    role: str
    """The "role" field."""
    row: NotRequired[str | None]
    """Text of the row or card the control sits in, for controls without a name or with
    a name others share.
    """
    target: str
    """The "target" field."""
    validation_message: NotRequired[str | None]
    """The "validation_message" field; absent when the server omits it."""
    value: NotRequired[str | None]
    """The "value" field; absent when the server omits it."""


class AgentTab(TypedDict):
    """Part of a catalog operation's result."""

    id: str
    """The "id" field."""
    selected: bool
    """The "selected" field."""
    title: str
    """The "title" field."""
    url: str
    """The "url" field."""


class AgentObservation(TypedDict):
    """Part of a catalog operation's result."""

    controls: list[AgentControl]
    """The "controls" field."""
    next_cursor: NotRequired[str | None]
    """The "next_cursor" field; absent when the server omits it."""
    observation_id: str
    """The "observation_id" field."""
    page: NotRequired[PageContext | None]
    """The "page" field; absent when the server omits it."""
    tab_id: str
    """The "tab_id" field."""
    tabs: list[AgentTab]
    """The "tabs" field."""
    total_controls: int
    """The "total_controls" field."""
    truncated: NotRequired[bool]
    """The "truncated" field; absent when the server omits it."""
    warnings: NotRequired[list[str]]
    """The "warnings" field; absent when the server omits it."""


class ScriptStepSummary(TypedDict):
    """Part of a catalog operation's result."""

    action: str
    """The "action" field."""
    detail: NotRequired[str | None]
    """The "detail" field; absent when the server omits it."""
    frame: NotRequired[str | None]
    """The iframe the step acts in, as its saved address describes it."""
    index: int
    """The "index" field."""
    locator: NotRequired[str | None]
    """The "locator" field; absent when the server omits it."""
    url: NotRequired[str | None]
    """The "url" field; absent when the server omits it."""


class ScriptRetarget(TypedDict):
    """Part of a catalog operation's result."""

    recorded: str
    """The step's recorded target, which matched nothing."""
    step: int
    """Step number, counting the starting navigation as 1."""
    used: str
    """The fallback target the step ran on."""


class ScriptRunResult(TypedDict):
    """Part of a catalog operation's result."""

    completed: int
    """Steps replayed and verified before the run stopped."""
    failed_step: NotRequired[ScriptFailedStep | None]
    """The first step that was not verified. Do not repeat it blindly: read observation
    first.
    """
    name: str
    """The "name" field."""
    next: NotRequired[str | None]
    """What to do next after a failure."""
    observation: NotRequired[AgentObservation | None]
    """Fresh page observation where the run ended: after a failure, with targets to
    continue by hand; after a complete run on agent surfaces (MCP, CLI --agent).
    """
    observation_error: NotRequired[str | None]
    """The "observation_error" field; absent when the server omits it."""
    remaining: list[ScriptStepSummary]
    """Steps after the failed one, not run."""
    retargeted: NotRequired[list[ScriptRetarget]]
    """Steps whose recorded target matched nothing and that ran on one of their
    fallback targets instead. The page changed since recording: update the script.
    """
    status: Literal["running", "verified_complete", "not_dispatched", "outcome_unknown"]
    """verified_complete when every step was verified; otherwise the failed step's
    status.
    """
    steps: list[ScriptStepSummary]
    """The "steps" field."""
    total: int
    """The "total" field."""


class ScriptSaveResult(TypedDict):
    """Part of a catalog operation's result."""

    kept: NotRequired[str | None]
    """Library name the script was kept under, when keep was set."""
    name: str
    """The "name" field."""
    params: list[str]
    """Required params script_run needs values for."""
    steps: int
    """Steps in the script, the starting navigation included."""
    url: str
    """URL the script starts at."""
    warnings: list[str]
    """Unstable steps saved because allow_unstable was set, steps recorded without an
    expectation whose saved expectation was inferred, steps that pick their target
    by position, and actions left out because they were sent but did not verify.
    """
    yaml: str
    """eoka-runner YAML. Pass it to script_run, or store it; it holds no typed values
    unless inline_values was set.
    """


class ScriptTraceStepVariant1(TypedDict):
    """Part of a catalog operation's result."""

    step: Literal["goto"]
    """The "step" field."""
    url: str
    """The "url" field."""


class ScriptDialogVariant2(TypedDict):
    """Part of a catalog operation's result."""

    prompt: str
    """The "prompt" field."""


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
    """The "action" field."""
    dialog: NotRequired[Literal["accept", "dismiss"] | ScriptDialogVariant2 | None]
    """The "dialog" field; absent when the server omits it."""
    fallback: NotRequired[list[Any]]
    """The "fallback" field; absent when the server omits it."""
    frame: NotRequired[ScriptFrame | None]
    """The "frame" field; absent when the server omits it."""
    options: NotRequired[Any]
    """The "options" field; absent when the server omits it."""
    row: NotRequired[list[str]]
    """Text of the row the target sits in; replay acts only in the row that holds every
    entry.
    """
    step: Literal["perform"]
    """The "step" field."""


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
    """The "can_navigate" field."""
    current_path: str
    """The "current_path" field."""
    router_type: Literal["ReactRouter", "NextJs", "VueRouter", "AngularRouter", "HistoryApi", "Unknown"]
    """The "router_type" field."""


class WasmMemory(TypedDict):
    """Part of a catalog operation's result."""

    pages: float
    """The "pages" field."""
    path: str
    """The "path" field."""
    size: int
    """The "size" field."""
    type: str
    """The "type" field."""


class Operations:
    """Every catalog operation, bound to one async `Page`. Get it from `page.ops`."""

    def __init__(self, page: _AsyncPage) -> None:
        """Binds the operations to a page; use `page.ops` instead."""
        self._page = page

    async def api_call(self, *, endpoint: str, name: str, args: dict[str, Any] | None = None, call_timeout: float | None = None) -> ApiCallResult:
        """Calls the catalog operation "api.call" on the page.

        Args:
            endpoint: Endpoint name, as api_list shows it.
            name: Name of a kept API, as api_list shows it.
            args: Param values, for example {"q":"lamp","page":2}. Params left out use
                their default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ApiCallResult", await self._page.invoke("api.call", _params({"endpoint": endpoint, "name": name, "args": args}), timeout=call_timeout))

    async def api_compile(self, *, name: str, call_timeout: float | None = None) -> ApiCompileResult:
        """Calls the catalog operation "api.compile" on the page.

        Args:
            name: Name to keep the API under, such as the site's name. Endpoints of a
                later compile with the same name are added to it.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ApiCompileResult", await self._page.invoke("api.compile", _params({"name": name}), timeout=call_timeout))

    async def api_export(self, *, name: str, format: Literal["openapi", "typescript"] | None = None, call_timeout: float | None = None) -> ApiExport:
        """Calls the catalog operation "api.export" on the page.

        Args:
            name: Name of a kept API, as api_list shows it.
            format: The "format" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ApiExport", await self._page.invoke("api.export", _params({"name": name, "format": format}), timeout=call_timeout))

    async def api_list(self, *, url: str | None = None, call_timeout: float | None = None) -> ApiList:
        """Calls the catalog operation "api.list" on the page.

        Args:
            url: Only APIs of this URL's site.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ApiList", await self._page.invoke("api.list", _params({"url": url}), timeout=call_timeout))

    async def back(self, *, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "back" on the page.

        Args:
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("back", _params({"expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def captcha_datadome(self, *, max_attempts: int | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> CaptchaDatadomeResult:
        """Calls the catalog operation "captcha.datadome" on the page.

        Args:
            max_attempts: The "max_attempts" parameter; None leaves it to the server default.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            token: The "token" parameter.
            callback: The "callback" parameter; None leaves it to the server default.
            captcha_type: The "captcha_type" parameter; None leaves it to the server default.
            click_after: The "click_after" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaInjectResult", await self._page.invoke("captcha.inject", _params({"token": token, "callback": callback, "captcha_type": captcha_type, "click_after": click_after}), timeout=call_timeout))

    async def captcha_turnstile(self, *, timeout_ms: int | None = None, call_timeout: float | None = None) -> CaptchaTurnstileResult:
        """Calls the catalog operation "captcha.turnstile" on the page.

        Args:
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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

    async def click(self, *, target: str, expect: Expectation | None = None, human: bool | None = None, intercept_nav: Literal["block", "allow"] | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "click" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            human: Move and press like a person: a curved pointer path, an aim point inside
                the target and human press timing, with wheel scrolling to an off-screen
                target. Already the default in a stealth session; asks for it without
                stealth.
            intercept_nav: The "intercept_nav" parameter; None leaves it to the server default.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("click", _params({"target": target, "expect": expect, "human": human, "intercept_nav": intercept_nav, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def click_shadow(self, *, selector: str, frame_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ShadowClick:
        """Calls the catalog operation "click_shadow" on the page.

        Args:
            selector: CSS selector, matched through open and closed shadow roots.
            frame_id: Frame ID from `frames`; the top frame when omitted.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ShadowClick", await self._page.invoke("click_shadow", _params({"selector": selector, "frame_id": frame_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def clone_from(self, *, source: str, to: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "clone_from" on the page.

        Args:
            source: The "source" parameter.
            to: The "to" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("clone_from", _params({"source": source, "to": to}), timeout=call_timeout))

    async def console(self, *, clear: bool | None = None, level: str | None = None, call_timeout: float | None = None) -> list[ConsoleEntry]:
        """Calls the catalog operation "console" on the page.

        Args:
            clear: The "clear" parameter; None leaves it to the server default.
            level: The "level" parameter; None leaves it to the server default.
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
            name: The "name" parameter.
            domain: The "domain" parameter; None leaves it to the server default.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("double_click", _params({"target": target, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def download_cancel(self, *, id: str, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.cancel" on the page.

        Args:
            id: The "id" parameter.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", await self._page.invoke("download.cancel", _params({"id": id}), timeout=call_timeout))

    async def download_get(self, *, id: str, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.get" on the page.

        Args:
            id: The "id" parameter.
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
            output: Absolute output filename that must not exist (its parent must), or an
                existing directory: the file then takes the browser's suggested name,
                numbered if taken.
            click: The "click" parameter; None leaves it to the server default.
            expect_bytes: The "expect_bytes" parameter; None leaves it to the server default.
            operation_id: The "operation_id" parameter; None leaves it to the server default.
            start_timeout_ms: The "start_timeout_ms" parameter; None leaves it to the server default.
            url: The "url" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", await self._page.invoke("download.start", _params({"output": output, "click": click, "expect_bytes": expect_bytes, "operation_id": operation_id, "start_timeout_ms": start_timeout_ms, "url": url}), timeout=call_timeout))

    async def download_wait(self, *, id: str, timeout_ms: int | None = None, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.wait" on the page.

        Args:
            id: The "id" parameter.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            desktop: The "desktop" parameter; None leaves it to the server default.
            dpr: The "dpr" parameter; None leaves it to the server default.
            height: The "height" parameter; None leaves it to the server default.
            reset: The "reset" parameter; None leaves it to the server default.
            width: The "width" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Viewport | str", await self._page.invoke("emulate", _params({"desktop": desktop, "dpr": dpr, "height": height, "reset": reset, "width": width}), timeout=call_timeout))

    async def errors(self, *, clear: bool | None = None, call_timeout: float | None = None) -> list[PageError]:
        """Calls the catalog operation "errors" on the page.

        Args:
            clear: The "clear" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[PageError]", await self._page.invoke("errors", _params({"clear": clear}), timeout=call_timeout))

    async def eval(self, *, arguments: list[Any] | None = None, code: str | None = None, file: str | None = None, function: bool | None = None, json: bool | None = None, max_size: int | None = None, no_await: bool | None = None, raw: bool | None = None, call_timeout: float | None = None) -> Any:
        """Calls the catalog operation "eval" on the page.

        Args:
            arguments: The "arguments" parameter; None leaves it to the server default.
            code: The "code" parameter; None leaves it to the server default.
            file: The "file" parameter; None leaves it to the server default.
            function: Treat code as function source and call it with arguments as written,
                without expression or statement wrapping; conflicts with raw.
            json: With raw, return the expression's value as strict JSON, failing on
                values JSON cannot represent.
            max_size: The "max_size" parameter; None leaves it to the server default.
            no_await: The "no_await" parameter; None leaves it to the server default.
            raw: The "raw" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Any", await self._page.invoke("eval", _params({"arguments": arguments, "code": code, "file": file, "function": function, "json": json, "max_size": max_size, "no_await": no_await, "raw": raw}), timeout=call_timeout))

    async def exec(self, *, arguments: list[Any] | None = None, code: str | None = None, file: str | None = None, function: bool | None = None, json: bool | None = None, max_size: int | None = None, no_await: bool | None = None, raw: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "exec" on the page.

        Args:
            arguments: The "arguments" parameter; None leaves it to the server default.
            code: The "code" parameter; None leaves it to the server default.
            file: The "file" parameter; None leaves it to the server default.
            function: Treat code as function source and call it with arguments as written,
                without expression or statement wrapping; conflicts with raw.
            json: With raw, return the expression's value as strict JSON, failing on
                values JSON cannot represent.
            max_size: The "max_size" parameter; None leaves it to the server default.
            no_await: The "no_await" parameter; None leaves it to the server default.
            raw: The "raw" parameter; None leaves it to the server default.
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

    async def extract(self, *, full: bool | None = None, images: bool | None = None, max_groups: int | None = None, max_rows: int | None = None, schema: Any = None, selector: str | None = None, call_timeout: float | None = None) -> PageExtract:
        """Calls the catalog operation "extract" on the page.

        Args:
            full: Include lists and tables inside navigation, headers, footers and
                sidebars.
            images: Add image URL columns to lists.
            max_groups: Maximum tables and lists to return, largest first.
            max_rows: Maximum rows per table or list; count reports the full number.
            schema: Optional JSON Schema to fill by rules, without a model: an array of
                objects maps columns to properties by name, an object maps labelled
                fields and JSON-LD. Properties it cannot map are listed in missing; map
                those yourself from rows.
            selector: CSS selector of the element to extract from, such as a selector from an
                earlier extract. Searched in the page and its iframes.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("PageExtract", await self._page.invoke("extract", _params({"full": full, "images": images, "max_groups": max_groups, "max_rows": max_rows, "schema": schema, "selector": selector}), timeout=call_timeout))

    async def fake_camera(self, *, file: str, loop_video: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "fake_camera" on the page.

        Args:
            file: The "file" parameter.
            loop_video: The "loop_video" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("fake_camera", _params({"file": file, "loop_video": loop_video}), timeout=call_timeout))

    async def fetch(self, *, url: str, body: str | None = None, body_only: bool | None = None, from_: str | None = None, headers: Any = None, max_body: int | None = None, method: str | None = None, redirect: str | None = None, call_timeout: float | None = None) -> str | FetchedResponse:
        """Calls the catalog operation "fetch" on the page.

        Args:
            url: The "url" parameter.
            body: The "body" parameter; None leaves it to the server default.
            body_only: The "body_only" parameter; None leaves it to the server default.
            from_: Page URL to send from: the request goes out from a hidden document at
                that origin with it as Referer, using the session's cookies. Without it
                the current page sends it, or the URL's own origin when no web page is
                open.
            headers: The "headers" parameter; None leaves it to the server default.
            max_body: Raw text byte limit: default 8192, maximum 16777216; zero inspects
                headers only.
            method: The "method" parameter; None leaves it to the server default.
            redirect: The "redirect" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | FetchedResponse", await self._page.invoke("fetch", _params({"url": url, "body": body, "body_only": body_only, "from": from_, "headers": headers, "max_body": max_body, "method": method, "redirect": redirect}), timeout=call_timeout))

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
            input_mode: How text is entered. human (the default in a stealth session) clicks the
                field and types at a person's pace, about 4 characters a second,
                speeding up only when long text would miss the deadline; sequential
                enters one character at a time at machine speed (the default without
                stealth); bulk inserts the value at once. Bot checks such as Amazon's
                flag machine-speed typing.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            code: The "code" parameter; None leaves it to the server default.
            file: The "file" parameter; None leaves it to the server default.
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
            headers_json: The "headers_json" parameter.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            url_pattern: The "url_pattern" parameter.
            capture: The "capture" parameter; None leaves it to the server default.
            respond: The "respond" parameter; None leaves it to the server default.
            status: The "status" parameter; None leaves it to the server default.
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
            clear: The "clear" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[InterceptLogRecord]", await self._page.invoke("intercept.log", _params({"clear": clear}), timeout=call_timeout))

    async def intercept_remove(self, *, id: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "intercept.remove" on the page.

        Args:
            id: The "id" parameter.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("intercept.remove", _params({"id": id}), timeout=call_timeout))

    async def js_allow(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.allow" on the page.

        Args:
            domain: The "domain" parameter.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", await self._page.invoke("js.allow", _params({"domain": domain}), timeout=call_timeout))

    async def js_block(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.block" on the page.

        Args:
            domain: The "domain" parameter.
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
            mode: The "mode" parameter.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", await self._page.invoke("js.mode", _params({"mode": mode}), timeout=call_timeout))

    async def js_remove(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.remove" on the page.

        Args:
            domain: The "domain" parameter.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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

    async def live_handoff(self, *, reason: str, call_timeout: float | None = None) -> LiveView:
        """Calls the catalog operation "live.handoff" on the page.

        Args:
            reason: What the person should do, shown at the top of the live view, such as
                "Enter the SMS code". At most 500 characters.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("LiveView", await self._page.invoke("live.handoff", _params({"reason": reason}), timeout=call_timeout))

    async def live_start(self, *, control: bool | None = None, call_timeout: float | None = None) -> LiveView:
        """Calls the catalog operation "live.start" on the page.

        Args:
            control: Let viewers control the page with mouse and keyboard (true) or only
                watch (false). Omit it to keep a running view's setting; a new view
                starts watch only. A handoff gives control until the person hands back.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("LiveView", await self._page.invoke("live.start", _params({"control": control}), timeout=call_timeout))

    async def live_stop(self, *, call_timeout: float | None = None) -> LiveStopped:
        """Calls the catalog operation "live.stop" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("LiveStopped", await self._page.invoke("live.stop", _params({}), timeout=call_timeout))

    async def live_wait(self, *, timeout_ms: int | None = None, call_timeout: float | None = None) -> LiveView:
        """Calls the catalog operation "live.wait" on the page.

        Args:
            timeout_ms: How long to wait for the person to hand back, 1 to 600000 ms. A timeout
                is not an error: the handoff stays open and its state stays with_human.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("LiveView", await self._page.invoke("live.wait", _params({"timeout_ms": timeout_ms}), timeout=call_timeout))

    async def load_state(self, *, path: str, no_navigate: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "load_state" on the page.

        Args:
            path: The "path" parameter.
            no_navigate: The "no_navigate" parameter; None leaves it to the server default.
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
            path: The "path" parameter.
            format: The "format" parameter; None leaves it to the server default.
            settle_ms: The "settle_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkExport", await self._page.invoke("network.export", _params({"path": path, "format": format, "settle_ms": settle_ms}), timeout=call_timeout))

    async def network_log(self, *, compact: bool | None = None, limit: int | None = None, method: str | None = None, pattern: str | None = None, since: int | None = None, status: int | None = None, call_timeout: float | None = None) -> NetworkLog:
        """Calls the catalog operation "network.log" on the page.

        Args:
            compact: Only id, method, status and URL per request.
            limit: The "limit" parameter; None leaves it to the server default.
            method: The "method" parameter; None leaves it to the server default.
            pattern: Part of the URL such as /api/, or a glob such as */api/*. A word with no
                / or * matches only that host, such as crates.io.
            since: The "since" parameter; None leaves it to the server default.
            status: The "status" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkLog", await self._page.invoke("network.log", _params({"compact": compact, "limit": limit, "method": method, "pattern": pattern, "since": since, "status": status}), timeout=call_timeout))

    async def network_record_start(self, *, clear: bool | None = None, max_body_bytes: int | None = None, no_bodies: bool | None = None, patterns: list[str] | None = None, call_timeout: float | None = None) -> NetworkRecording:
        """Calls the catalog operation "network.record.start" on the page.

        Args:
            clear: The "clear" parameter; None leaves it to the server default.
            max_body_bytes: The "max_body_bytes" parameter; None leaves it to the server default.
            no_bodies: The "no_bodies" parameter; None leaves it to the server default.
            patterns: The "patterns" parameter; None leaves it to the server default.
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

    async def network_replay(self, *, id: int, body: str | None = None, body_only: bool | None = None, headers: Any = None, max_body: int | None = None, method: str | None = None, url: str | None = None, call_timeout: float | None = None) -> str | FetchedResponse:
        """Calls the catalog operation "network.replay" on the page.

        Args:
            id: The "id" parameter.
            body: The "body" parameter; None leaves it to the server default.
            body_only: The "body_only" parameter; None leaves it to the server default.
            headers: Headers to add or replace, as an object of strings; an empty string
                removes one.
            max_body: The "max_body" parameter; None leaves it to the server default.
            method: The "method" parameter; None leaves it to the server default.
            url: The "url" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | FetchedResponse", await self._page.invoke("network.replay", _params({"id": id, "body": body, "body_only": body_only, "headers": headers, "max_body": max_body, "method": method, "url": url}), timeout=call_timeout))

    async def network_show(self, *, id: int, body: bool | None = None, max_body: int | None = None, call_timeout: float | None = None) -> NetworkShow:
        """Calls the catalog operation "network.show" on the page.

        Args:
            id: The "id" parameter.
            body: The "body" parameter; None leaves it to the server default.
            max_body: The "max_body" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkShow", await self._page.invoke("network.show", _params({"id": id, "body": body, "max_body": max_body}), timeout=call_timeout))

    async def network_wait(self, *, include_existing: bool | None = None, method: str | None = None, pattern: str | None = None, since: int | None = None, status: int | None = None, timeout: int | None = None, call_timeout: float | None = None) -> NetworkMatch:
        """Calls the catalog operation "network.wait" on the page.

        Args:
            include_existing: The "include_existing" parameter; None leaves it to the server default.
            method: The "method" parameter; None leaves it to the server default.
            pattern: The "pattern" parameter; None leaves it to the server default.
            since: The "since" parameter; None leaves it to the server default.
            status: The "status" parameter; None leaves it to the server default.
            timeout: The "timeout" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkMatch", await self._page.invoke("network.wait", _params({"include_existing": include_existing, "method": method, "pattern": pattern, "since": since, "status": status, "timeout": timeout}), timeout=call_timeout))

    async def open(self, *, url: str, bypass_csp: bool | None = None, expect: Expectation | None = None, headers: Any = None, inject_js: str | None = None, load_state: str | None = None, operation_id: str | None = None, timeout_ms: int | None = None, user_agent: str | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "open" on the page.

        Args:
            url: The "url" parameter.
            bypass_csp: The "bypass_csp" parameter; None leaves it to the server default.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            headers: The "headers" parameter; None leaves it to the server default.
            inject_js: The "inject_js" parameter; None leaves it to the server default.
            load_state: The "load_state" parameter; None leaves it to the server default.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            user_agent: The "user_agent" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("open", _params({"url": url, "bypass_csp": bypass_csp, "expect": expect, "headers": headers, "inject_js": inject_js, "load_state": load_state, "operation_id": operation_id, "timeout_ms": timeout_ms, "user_agent": user_agent}), timeout=call_timeout))

    async def read(self, *, full: bool | None = None, images: bool | None = None, max_chars: int | None = None, no_links: bool | None = None, offset: int | None = None, selector: str | None = None, call_timeout: float | None = None) -> PageRead:
        """Calls the catalog operation "read" on the page.

        Args:
            full: Read the whole page instead of the detected main content (navigation,
                headers, footers and sidebars included).
            images: Include images as ![alt](src).
            max_chars: Maximum characters of markdown to return. A longer page is cut and
                reports next_offset.
            no_links: Print links as plain text without their URLs.
            offset: Character offset to continue from, as next_offset reported.
            selector: CSS selector of one element to read instead of the main content,
                searched in the page and its iframes.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("PageRead", await self._page.invoke("read", _params({"full": full, "images": images, "max_chars": max_chars, "no_links": no_links, "offset": offset, "selector": selector}), timeout=call_timeout))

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
            annotate: The "annotate" parameter; None leaves it to the server default.
            clip: Document-relative CSS pixel region; conflicts with full_page.
            format: Image format; PNG when omitted.
            full_page: Capture the whole scrollable page instead of the viewport.
            inline: Return the image as base64 dataBase64 instead of writing a file;
                conflicts with output.
            output: The "output" parameter; None leaves it to the server default.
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

    async def script_list(self, *, url: str | None = None, call_timeout: float | None = None) -> ScriptList:
        """Calls the catalog operation "script.list" on the page.

        Args:
            url: Only scripts that start on this URL's site (same host, ignoring www. and
                the port).
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptList", await self._page.invoke("script.list", _params({"url": url}), timeout=call_timeout))

    async def script_run(self, *, base_dir: str | None = None, fast: bool | None = None, name: str | None = None, params: dict[str, str] | None = None, timeout_ms: int | None = None, yaml: str | None = None, call_timeout: float | None = None) -> ScriptRunResult:
        """Calls the catalog operation "script.run" on the page.

        Args:
            base_dir: Absolute directory that relative `include` paths in eoka-runner YAML
                resolve against. Defaults to the server's working directory.
            fast: Machine-speed clicks and typing for the steps that name no pace, instead
                of a person's pace, with a 0.5 s pause after each typed field so the
                page can react. Stealth stays on, but bot-protected sites can refuse
                input this fast. Off by default.
            name: Name of a script kept with script_save keep, as script_list shows it.
                Give yaml or name.
            params: Values for the script's ${name} params, for example
                {"email":"ada@example.com","password":"..."}. Every required param needs
                a value.
            timeout_ms: Deadline for the whole replay in milliseconds. Defaults to 300000. Each
                step also keeps its own recorded timeout.
            yaml: Script YAML text, as script_save returned it, or any eoka-runner YAML.
                Give yaml or name.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptRunResult", await self._page.invoke("script.run", _params({"base_dir": base_dir, "fast": fast, "name": name, "params": params, "timeout_ms": timeout_ms, "yaml": yaml}), timeout=call_timeout))

    async def script_save(self, *, allow_unstable: bool | None = None, from_step: int | None = None, inline_values: bool | None = None, keep: bool | None = None, name: str | None = None, call_timeout: float | None = None) -> ScriptSaveResult:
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
            keep: Also keep the script in this machine's script library under name,
                replacing a kept script of the same name. script_run then runs it by
                name, and opening a page on its site lists it. Needs name.
            name: Script name written to the YAML. Defaults to "Recorded flow".
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptSaveResult", await self._page.invoke("script.save", _params({"allow_unstable": allow_unstable, "from_step": from_step, "inline_values": inline_values, "keep": keep, "name": name}), timeout=call_timeout))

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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", await self._page.invoke("select", _params({"target": target, "value": value, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    async def set_cookie(self, *, name: str, value: str, domain: str | None = None, path: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "set_cookie" on the page.

        Args:
            name: The "name" parameter.
            value: The "value" parameter.
            domain: The "domain" parameter; None leaves it to the server default.
            path: The "path" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("set_cookie", _params({"name": name, "value": value, "domain": domain, "path": path}), timeout=call_timeout))

    async def set_storage(self, *, key: str, value: str, session_storage: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "set_storage" on the page.

        Args:
            key: The "key" parameter.
            value: The "value" parameter.
            session_storage: The "session_storage" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("set_storage", _params({"key": key, "value": value, "session_storage": session_storage}), timeout=call_timeout))

    async def snapshot(self, *, all: bool | None = None, interactive: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "snapshot" on the page.

        Args:
            all: The "all" parameter; None leaves it to the server default.
            interactive: The "interactive" parameter; None leaves it to the server default.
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
            key: The "key" parameter; None leaves it to the server default.
            session_storage: The "session_storage" parameter; None leaves it to the server default.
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
            expect: The "expect" parameter; None leaves it to the server default.
            load: The "load" parameter; None leaves it to the server default.
            ms: The "ms" parameter; None leaves it to the server default.
            network_idle: Wait until no XHR or fetch request has run for this many milliseconds.
            selector: CSS selector to wait for; see `state`.
            state: What the selector must become. Defaults to visible.
            text: The "text" parameter; None leaves it to the server default.
            timeout: The "timeout" parameter; None leaves it to the server default.
            url: The "url" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("wait", _params({"expect": expect, "load": load, "ms": ms, "network_idle": network_idle, "selector": selector, "state": state, "text": text, "timeout": timeout, "url": url}), timeout=call_timeout))

    async def wasm_find(self, *, pattern: str, end: str | None = None, max: int | None = None, memory: str | None = None, start: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.find" on the page.

        Args:
            pattern: The "pattern" parameter.
            end: The "end" parameter; None leaves it to the server default.
            max: The "max" parameter; None leaves it to the server default.
            memory: The "memory" parameter; None leaves it to the server default.
            start: The "start" parameter; None leaves it to the server default.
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
            addr: The "addr" parameter.
            len: The "len" parameter.
            memory: The "memory" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("wasm.read", _params({"addr": addr, "len": len, "memory": memory}), timeout=call_timeout))

    async def wasm_write(self, *, addr: str, hex: str, memory: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.write" on the page.

        Args:
            addr: The "addr" parameter.
            hex: The "hex" parameter.
            memory: The "memory" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", await self._page.invoke("wasm.write", _params({"addr": addr, "hex": hex, "memory": memory}), timeout=call_timeout))


class SyncOperations:
    """Every catalog operation, bound to one `eoka.sync.Page`. Get it from `page.ops`."""

    def __init__(self, page: _SyncPage) -> None:
        """Binds the operations to a page; use `page.ops` instead."""
        self._page = page

    def api_call(self, *, endpoint: str, name: str, args: dict[str, Any] | None = None, call_timeout: float | None = None) -> ApiCallResult:
        """Calls the catalog operation "api.call" on the page.

        Args:
            endpoint: Endpoint name, as api_list shows it.
            name: Name of a kept API, as api_list shows it.
            args: Param values, for example {"q":"lamp","page":2}. Params left out use
                their default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ApiCallResult", self._page.invoke("api.call", _params({"endpoint": endpoint, "name": name, "args": args}), timeout=call_timeout))

    def api_compile(self, *, name: str, call_timeout: float | None = None) -> ApiCompileResult:
        """Calls the catalog operation "api.compile" on the page.

        Args:
            name: Name to keep the API under, such as the site's name. Endpoints of a
                later compile with the same name are added to it.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ApiCompileResult", self._page.invoke("api.compile", _params({"name": name}), timeout=call_timeout))

    def api_export(self, *, name: str, format: Literal["openapi", "typescript"] | None = None, call_timeout: float | None = None) -> ApiExport:
        """Calls the catalog operation "api.export" on the page.

        Args:
            name: Name of a kept API, as api_list shows it.
            format: The "format" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ApiExport", self._page.invoke("api.export", _params({"name": name, "format": format}), timeout=call_timeout))

    def api_list(self, *, url: str | None = None, call_timeout: float | None = None) -> ApiList:
        """Calls the catalog operation "api.list" on the page.

        Args:
            url: Only APIs of this URL's site.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ApiList", self._page.invoke("api.list", _params({"url": url}), timeout=call_timeout))

    def back(self, *, expect: Expectation | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "back" on the page.

        Args:
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("back", _params({"expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def captcha_datadome(self, *, max_attempts: int | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> CaptchaDatadomeResult:
        """Calls the catalog operation "captcha.datadome" on the page.

        Args:
            max_attempts: The "max_attempts" parameter; None leaves it to the server default.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            token: The "token" parameter.
            callback: The "callback" parameter; None leaves it to the server default.
            captcha_type: The "captcha_type" parameter; None leaves it to the server default.
            click_after: The "click_after" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("CaptchaInjectResult", self._page.invoke("captcha.inject", _params({"token": token, "callback": callback, "captcha_type": captcha_type, "click_after": click_after}), timeout=call_timeout))

    def captcha_turnstile(self, *, timeout_ms: int | None = None, call_timeout: float | None = None) -> CaptchaTurnstileResult:
        """Calls the catalog operation "captcha.turnstile" on the page.

        Args:
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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

    def click(self, *, target: str, expect: Expectation | None = None, human: bool | None = None, intercept_nav: Literal["block", "allow"] | None = None, operation_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "click" on the page.

        Args:
            target: Target element. Supports scoped refs from view, text:Submit,
                placeholder:Email, label:Email, role:button or role:button:Save (role
                plus accessible name), css:form button, id:my-btn, or plain text search.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            human: Move and press like a person: a curved pointer path, an aim point inside
                the target and human press timing, with wheel scrolling to an off-screen
                target. Already the default in a stealth session; asks for it without
                stealth.
            intercept_nav: The "intercept_nav" parameter; None leaves it to the server default.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("click", _params({"target": target, "expect": expect, "human": human, "intercept_nav": intercept_nav, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def click_shadow(self, *, selector: str, frame_id: str | None = None, timeout_ms: int | None = None, call_timeout: float | None = None) -> ShadowClick:
        """Calls the catalog operation "click_shadow" on the page.

        Args:
            selector: CSS selector, matched through open and closed shadow roots.
            frame_id: Frame ID from `frames`; the top frame when omitted.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ShadowClick", self._page.invoke("click_shadow", _params({"selector": selector, "frame_id": frame_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def clone_from(self, *, source: str, to: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "clone_from" on the page.

        Args:
            source: The "source" parameter.
            to: The "to" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("clone_from", _params({"source": source, "to": to}), timeout=call_timeout))

    def console(self, *, clear: bool | None = None, level: str | None = None, call_timeout: float | None = None) -> list[ConsoleEntry]:
        """Calls the catalog operation "console" on the page.

        Args:
            clear: The "clear" parameter; None leaves it to the server default.
            level: The "level" parameter; None leaves it to the server default.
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
            name: The "name" parameter.
            domain: The "domain" parameter; None leaves it to the server default.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("double_click", _params({"target": target, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def download_cancel(self, *, id: str, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.cancel" on the page.

        Args:
            id: The "id" parameter.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", self._page.invoke("download.cancel", _params({"id": id}), timeout=call_timeout))

    def download_get(self, *, id: str, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.get" on the page.

        Args:
            id: The "id" parameter.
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
            output: Absolute output filename that must not exist (its parent must), or an
                existing directory: the file then takes the browser's suggested name,
                numbered if taken.
            click: The "click" parameter; None leaves it to the server default.
            expect_bytes: The "expect_bytes" parameter; None leaves it to the server default.
            operation_id: The "operation_id" parameter; None leaves it to the server default.
            start_timeout_ms: The "start_timeout_ms" parameter; None leaves it to the server default.
            url: The "url" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("DownloadResult", self._page.invoke("download.start", _params({"output": output, "click": click, "expect_bytes": expect_bytes, "operation_id": operation_id, "start_timeout_ms": start_timeout_ms, "url": url}), timeout=call_timeout))

    def download_wait(self, *, id: str, timeout_ms: int | None = None, call_timeout: float | None = None) -> DownloadResult:
        """Calls the catalog operation "download.wait" on the page.

        Args:
            id: The "id" parameter.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            desktop: The "desktop" parameter; None leaves it to the server default.
            dpr: The "dpr" parameter; None leaves it to the server default.
            height: The "height" parameter; None leaves it to the server default.
            reset: The "reset" parameter; None leaves it to the server default.
            width: The "width" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Viewport | str", self._page.invoke("emulate", _params({"desktop": desktop, "dpr": dpr, "height": height, "reset": reset, "width": width}), timeout=call_timeout))

    def errors(self, *, clear: bool | None = None, call_timeout: float | None = None) -> list[PageError]:
        """Calls the catalog operation "errors" on the page.

        Args:
            clear: The "clear" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[PageError]", self._page.invoke("errors", _params({"clear": clear}), timeout=call_timeout))

    def eval(self, *, arguments: list[Any] | None = None, code: str | None = None, file: str | None = None, function: bool | None = None, json: bool | None = None, max_size: int | None = None, no_await: bool | None = None, raw: bool | None = None, call_timeout: float | None = None) -> Any:
        """Calls the catalog operation "eval" on the page.

        Args:
            arguments: The "arguments" parameter; None leaves it to the server default.
            code: The "code" parameter; None leaves it to the server default.
            file: The "file" parameter; None leaves it to the server default.
            function: Treat code as function source and call it with arguments as written,
                without expression or statement wrapping; conflicts with raw.
            json: With raw, return the expression's value as strict JSON, failing on
                values JSON cannot represent.
            max_size: The "max_size" parameter; None leaves it to the server default.
            no_await: The "no_await" parameter; None leaves it to the server default.
            raw: The "raw" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("Any", self._page.invoke("eval", _params({"arguments": arguments, "code": code, "file": file, "function": function, "json": json, "max_size": max_size, "no_await": no_await, "raw": raw}), timeout=call_timeout))

    def exec(self, *, arguments: list[Any] | None = None, code: str | None = None, file: str | None = None, function: bool | None = None, json: bool | None = None, max_size: int | None = None, no_await: bool | None = None, raw: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "exec" on the page.

        Args:
            arguments: The "arguments" parameter; None leaves it to the server default.
            code: The "code" parameter; None leaves it to the server default.
            file: The "file" parameter; None leaves it to the server default.
            function: Treat code as function source and call it with arguments as written,
                without expression or statement wrapping; conflicts with raw.
            json: With raw, return the expression's value as strict JSON, failing on
                values JSON cannot represent.
            max_size: The "max_size" parameter; None leaves it to the server default.
            no_await: The "no_await" parameter; None leaves it to the server default.
            raw: The "raw" parameter; None leaves it to the server default.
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

    def extract(self, *, full: bool | None = None, images: bool | None = None, max_groups: int | None = None, max_rows: int | None = None, schema: Any = None, selector: str | None = None, call_timeout: float | None = None) -> PageExtract:
        """Calls the catalog operation "extract" on the page.

        Args:
            full: Include lists and tables inside navigation, headers, footers and
                sidebars.
            images: Add image URL columns to lists.
            max_groups: Maximum tables and lists to return, largest first.
            max_rows: Maximum rows per table or list; count reports the full number.
            schema: Optional JSON Schema to fill by rules, without a model: an array of
                objects maps columns to properties by name, an object maps labelled
                fields and JSON-LD. Properties it cannot map are listed in missing; map
                those yourself from rows.
            selector: CSS selector of the element to extract from, such as a selector from an
                earlier extract. Searched in the page and its iframes.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("PageExtract", self._page.invoke("extract", _params({"full": full, "images": images, "max_groups": max_groups, "max_rows": max_rows, "schema": schema, "selector": selector}), timeout=call_timeout))

    def fake_camera(self, *, file: str, loop_video: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "fake_camera" on the page.

        Args:
            file: The "file" parameter.
            loop_video: The "loop_video" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("fake_camera", _params({"file": file, "loop_video": loop_video}), timeout=call_timeout))

    def fetch(self, *, url: str, body: str | None = None, body_only: bool | None = None, from_: str | None = None, headers: Any = None, max_body: int | None = None, method: str | None = None, redirect: str | None = None, call_timeout: float | None = None) -> str | FetchedResponse:
        """Calls the catalog operation "fetch" on the page.

        Args:
            url: The "url" parameter.
            body: The "body" parameter; None leaves it to the server default.
            body_only: The "body_only" parameter; None leaves it to the server default.
            from_: Page URL to send from: the request goes out from a hidden document at
                that origin with it as Referer, using the session's cookies. Without it
                the current page sends it, or the URL's own origin when no web page is
                open.
            headers: The "headers" parameter; None leaves it to the server default.
            max_body: Raw text byte limit: default 8192, maximum 16777216; zero inspects
                headers only.
            method: The "method" parameter; None leaves it to the server default.
            redirect: The "redirect" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | FetchedResponse", self._page.invoke("fetch", _params({"url": url, "body": body, "body_only": body_only, "from": from_, "headers": headers, "max_body": max_body, "method": method, "redirect": redirect}), timeout=call_timeout))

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
            input_mode: How text is entered. human (the default in a stealth session) clicks the
                field and types at a person's pace, about 4 characters a second,
                speeding up only when long text would miss the deadline; sequential
                enters one character at a time at machine speed (the default without
                stealth); bulk inserts the value at once. Bot checks such as Amazon's
                flag machine-speed typing.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            code: The "code" parameter; None leaves it to the server default.
            file: The "file" parameter; None leaves it to the server default.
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
            headers_json: The "headers_json" parameter.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            url_pattern: The "url_pattern" parameter.
            capture: The "capture" parameter; None leaves it to the server default.
            respond: The "respond" parameter; None leaves it to the server default.
            status: The "status" parameter; None leaves it to the server default.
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
            clear: The "clear" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("list[InterceptLogRecord]", self._page.invoke("intercept.log", _params({"clear": clear}), timeout=call_timeout))

    def intercept_remove(self, *, id: str, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "intercept.remove" on the page.

        Args:
            id: The "id" parameter.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("intercept.remove", _params({"id": id}), timeout=call_timeout))

    def js_allow(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.allow" on the page.

        Args:
            domain: The "domain" parameter.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", self._page.invoke("js.allow", _params({"domain": domain}), timeout=call_timeout))

    def js_block(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.block" on the page.

        Args:
            domain: The "domain" parameter.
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
            mode: The "mode" parameter.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptPolicy", self._page.invoke("js.mode", _params({"mode": mode}), timeout=call_timeout))

    def js_remove(self, *, domain: str, call_timeout: float | None = None) -> ScriptPolicy:
        """Calls the catalog operation "js.remove" on the page.

        Args:
            domain: The "domain" parameter.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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

    def live_handoff(self, *, reason: str, call_timeout: float | None = None) -> LiveView:
        """Calls the catalog operation "live.handoff" on the page.

        Args:
            reason: What the person should do, shown at the top of the live view, such as
                "Enter the SMS code". At most 500 characters.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("LiveView", self._page.invoke("live.handoff", _params({"reason": reason}), timeout=call_timeout))

    def live_start(self, *, control: bool | None = None, call_timeout: float | None = None) -> LiveView:
        """Calls the catalog operation "live.start" on the page.

        Args:
            control: Let viewers control the page with mouse and keyboard (true) or only
                watch (false). Omit it to keep a running view's setting; a new view
                starts watch only. A handoff gives control until the person hands back.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("LiveView", self._page.invoke("live.start", _params({"control": control}), timeout=call_timeout))

    def live_stop(self, *, call_timeout: float | None = None) -> LiveStopped:
        """Calls the catalog operation "live.stop" on the page.

        Args:
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("LiveStopped", self._page.invoke("live.stop", _params({}), timeout=call_timeout))

    def live_wait(self, *, timeout_ms: int | None = None, call_timeout: float | None = None) -> LiveView:
        """Calls the catalog operation "live.wait" on the page.

        Args:
            timeout_ms: How long to wait for the person to hand back, 1 to 600000 ms. A timeout
                is not an error: the handoff stays open and its state stays with_human.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("LiveView", self._page.invoke("live.wait", _params({"timeout_ms": timeout_ms}), timeout=call_timeout))

    def load_state(self, *, path: str, no_navigate: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "load_state" on the page.

        Args:
            path: The "path" parameter.
            no_navigate: The "no_navigate" parameter; None leaves it to the server default.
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
            path: The "path" parameter.
            format: The "format" parameter; None leaves it to the server default.
            settle_ms: The "settle_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkExport", self._page.invoke("network.export", _params({"path": path, "format": format, "settle_ms": settle_ms}), timeout=call_timeout))

    def network_log(self, *, compact: bool | None = None, limit: int | None = None, method: str | None = None, pattern: str | None = None, since: int | None = None, status: int | None = None, call_timeout: float | None = None) -> NetworkLog:
        """Calls the catalog operation "network.log" on the page.

        Args:
            compact: Only id, method, status and URL per request.
            limit: The "limit" parameter; None leaves it to the server default.
            method: The "method" parameter; None leaves it to the server default.
            pattern: Part of the URL such as /api/, or a glob such as */api/*. A word with no
                / or * matches only that host, such as crates.io.
            since: The "since" parameter; None leaves it to the server default.
            status: The "status" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkLog", self._page.invoke("network.log", _params({"compact": compact, "limit": limit, "method": method, "pattern": pattern, "since": since, "status": status}), timeout=call_timeout))

    def network_record_start(self, *, clear: bool | None = None, max_body_bytes: int | None = None, no_bodies: bool | None = None, patterns: list[str] | None = None, call_timeout: float | None = None) -> NetworkRecording:
        """Calls the catalog operation "network.record.start" on the page.

        Args:
            clear: The "clear" parameter; None leaves it to the server default.
            max_body_bytes: The "max_body_bytes" parameter; None leaves it to the server default.
            no_bodies: The "no_bodies" parameter; None leaves it to the server default.
            patterns: The "patterns" parameter; None leaves it to the server default.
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

    def network_replay(self, *, id: int, body: str | None = None, body_only: bool | None = None, headers: Any = None, max_body: int | None = None, method: str | None = None, url: str | None = None, call_timeout: float | None = None) -> str | FetchedResponse:
        """Calls the catalog operation "network.replay" on the page.

        Args:
            id: The "id" parameter.
            body: The "body" parameter; None leaves it to the server default.
            body_only: The "body_only" parameter; None leaves it to the server default.
            headers: Headers to add or replace, as an object of strings; an empty string
                removes one.
            max_body: The "max_body" parameter; None leaves it to the server default.
            method: The "method" parameter; None leaves it to the server default.
            url: The "url" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str | FetchedResponse", self._page.invoke("network.replay", _params({"id": id, "body": body, "body_only": body_only, "headers": headers, "max_body": max_body, "method": method, "url": url}), timeout=call_timeout))

    def network_show(self, *, id: int, body: bool | None = None, max_body: int | None = None, call_timeout: float | None = None) -> NetworkShow:
        """Calls the catalog operation "network.show" on the page.

        Args:
            id: The "id" parameter.
            body: The "body" parameter; None leaves it to the server default.
            max_body: The "max_body" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkShow", self._page.invoke("network.show", _params({"id": id, "body": body, "max_body": max_body}), timeout=call_timeout))

    def network_wait(self, *, include_existing: bool | None = None, method: str | None = None, pattern: str | None = None, since: int | None = None, status: int | None = None, timeout: int | None = None, call_timeout: float | None = None) -> NetworkMatch:
        """Calls the catalog operation "network.wait" on the page.

        Args:
            include_existing: The "include_existing" parameter; None leaves it to the server default.
            method: The "method" parameter; None leaves it to the server default.
            pattern: The "pattern" parameter; None leaves it to the server default.
            since: The "since" parameter; None leaves it to the server default.
            status: The "status" parameter; None leaves it to the server default.
            timeout: The "timeout" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("NetworkMatch", self._page.invoke("network.wait", _params({"include_existing": include_existing, "method": method, "pattern": pattern, "since": since, "status": status, "timeout": timeout}), timeout=call_timeout))

    def open(self, *, url: str, bypass_csp: bool | None = None, expect: Expectation | None = None, headers: Any = None, inject_js: str | None = None, load_state: str | None = None, operation_id: str | None = None, timeout_ms: int | None = None, user_agent: str | None = None, call_timeout: float | None = None) -> ActionResult:
        """Calls the catalog operation "open" on the page.

        Args:
            url: The "url" parameter.
            bypass_csp: The "bypass_csp" parameter; None leaves it to the server default.
            expect: A condition that is false now and true after the action, for example
                {"kind":"url","value":"/submit","contains":true}. A wrong guess fails
                after the action has already run.
            headers: The "headers" parameter; None leaves it to the server default.
            inject_js: The "inject_js" parameter; None leaves it to the server default.
            load_state: The "load_state" parameter; None leaves it to the server default.
            operation_id: Optional UUID. Generated when omitted and returned as id. Send your own
                to retry safely after a lost response.
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            user_agent: The "user_agent" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("open", _params({"url": url, "bypass_csp": bypass_csp, "expect": expect, "headers": headers, "inject_js": inject_js, "load_state": load_state, "operation_id": operation_id, "timeout_ms": timeout_ms, "user_agent": user_agent}), timeout=call_timeout))

    def read(self, *, full: bool | None = None, images: bool | None = None, max_chars: int | None = None, no_links: bool | None = None, offset: int | None = None, selector: str | None = None, call_timeout: float | None = None) -> PageRead:
        """Calls the catalog operation "read" on the page.

        Args:
            full: Read the whole page instead of the detected main content (navigation,
                headers, footers and sidebars included).
            images: Include images as ![alt](src).
            max_chars: Maximum characters of markdown to return. A longer page is cut and
                reports next_offset.
            no_links: Print links as plain text without their URLs.
            offset: Character offset to continue from, as next_offset reported.
            selector: CSS selector of one element to read instead of the main content,
                searched in the page and its iframes.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("PageRead", self._page.invoke("read", _params({"full": full, "images": images, "max_chars": max_chars, "no_links": no_links, "offset": offset, "selector": selector}), timeout=call_timeout))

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
            annotate: The "annotate" parameter; None leaves it to the server default.
            clip: Document-relative CSS pixel region; conflicts with full_page.
            format: Image format; PNG when omitted.
            full_page: Capture the whole scrollable page instead of the viewport.
            inline: Return the image as base64 dataBase64 instead of writing a file;
                conflicts with output.
            output: The "output" parameter; None leaves it to the server default.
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

    def script_list(self, *, url: str | None = None, call_timeout: float | None = None) -> ScriptList:
        """Calls the catalog operation "script.list" on the page.

        Args:
            url: Only scripts that start on this URL's site (same host, ignoring www. and
                the port).
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptList", self._page.invoke("script.list", _params({"url": url}), timeout=call_timeout))

    def script_run(self, *, base_dir: str | None = None, fast: bool | None = None, name: str | None = None, params: dict[str, str] | None = None, timeout_ms: int | None = None, yaml: str | None = None, call_timeout: float | None = None) -> ScriptRunResult:
        """Calls the catalog operation "script.run" on the page.

        Args:
            base_dir: Absolute directory that relative `include` paths in eoka-runner YAML
                resolve against. Defaults to the server's working directory.
            fast: Machine-speed clicks and typing for the steps that name no pace, instead
                of a person's pace, with a 0.5 s pause after each typed field so the
                page can react. Stealth stays on, but bot-protected sites can refuse
                input this fast. Off by default.
            name: Name of a script kept with script_save keep, as script_list shows it.
                Give yaml or name.
            params: Values for the script's ${name} params, for example
                {"email":"ada@example.com","password":"..."}. Every required param needs
                a value.
            timeout_ms: Deadline for the whole replay in milliseconds. Defaults to 300000. Each
                step also keeps its own recorded timeout.
            yaml: Script YAML text, as script_save returned it, or any eoka-runner YAML.
                Give yaml or name.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptRunResult", self._page.invoke("script.run", _params({"base_dir": base_dir, "fast": fast, "name": name, "params": params, "timeout_ms": timeout_ms, "yaml": yaml}), timeout=call_timeout))

    def script_save(self, *, allow_unstable: bool | None = None, from_step: int | None = None, inline_values: bool | None = None, keep: bool | None = None, name: str | None = None, call_timeout: float | None = None) -> ScriptSaveResult:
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
            keep: Also keep the script in this machine's script library under name,
                replacing a kept script of the same name. script_run then runs it by
                name, and opening a page on its site lists it. Needs name.
            name: Script name written to the YAML. Defaults to "Recorded flow".
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ScriptSaveResult", self._page.invoke("script.save", _params({"allow_unstable": allow_unstable, "from_step": from_step, "inline_values": inline_values, "keep": keep, "name": name}), timeout=call_timeout))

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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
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
            timeout_ms: The "timeout_ms" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("ActionResult", self._page.invoke("select", _params({"target": target, "value": value, "expect": expect, "operation_id": operation_id, "timeout_ms": timeout_ms}), timeout=call_timeout))

    def set_cookie(self, *, name: str, value: str, domain: str | None = None, path: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "set_cookie" on the page.

        Args:
            name: The "name" parameter.
            value: The "value" parameter.
            domain: The "domain" parameter; None leaves it to the server default.
            path: The "path" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("set_cookie", _params({"name": name, "value": value, "domain": domain, "path": path}), timeout=call_timeout))

    def set_storage(self, *, key: str, value: str, session_storage: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "set_storage" on the page.

        Args:
            key: The "key" parameter.
            value: The "value" parameter.
            session_storage: The "session_storage" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("set_storage", _params({"key": key, "value": value, "session_storage": session_storage}), timeout=call_timeout))

    def snapshot(self, *, all: bool | None = None, interactive: bool | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "snapshot" on the page.

        Args:
            all: The "all" parameter; None leaves it to the server default.
            interactive: The "interactive" parameter; None leaves it to the server default.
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
            key: The "key" parameter; None leaves it to the server default.
            session_storage: The "session_storage" parameter; None leaves it to the server default.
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
            expect: The "expect" parameter; None leaves it to the server default.
            load: The "load" parameter; None leaves it to the server default.
            ms: The "ms" parameter; None leaves it to the server default.
            network_idle: Wait until no XHR or fetch request has run for this many milliseconds.
            selector: CSS selector to wait for; see `state`.
            state: What the selector must become. Defaults to visible.
            text: The "text" parameter; None leaves it to the server default.
            timeout: The "timeout" parameter; None leaves it to the server default.
            url: The "url" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("wait", _params({"expect": expect, "load": load, "ms": ms, "network_idle": network_idle, "selector": selector, "state": state, "text": text, "timeout": timeout, "url": url}), timeout=call_timeout))

    def wasm_find(self, *, pattern: str, end: str | None = None, max: int | None = None, memory: str | None = None, start: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.find" on the page.

        Args:
            pattern: The "pattern" parameter.
            end: The "end" parameter; None leaves it to the server default.
            max: The "max" parameter; None leaves it to the server default.
            memory: The "memory" parameter; None leaves it to the server default.
            start: The "start" parameter; None leaves it to the server default.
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
            addr: The "addr" parameter.
            len: The "len" parameter.
            memory: The "memory" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("wasm.read", _params({"addr": addr, "len": len, "memory": memory}), timeout=call_timeout))

    def wasm_write(self, *, addr: str, hex: str, memory: str | None = None, call_timeout: float | None = None) -> str:
        """Calls the catalog operation "wasm.write" on the page.

        Args:
            addr: The "addr" parameter.
            hex: The "hex" parameter.
            memory: The "memory" parameter; None leaves it to the server default.
            call_timeout: Seconds to wait for the reply (default 120, extended by any wait
                the operation requests).
        """
        return cast("str", self._page.invoke("wasm.write", _params({"addr": addr, "hex": hex, "memory": memory}), timeout=call_timeout))
