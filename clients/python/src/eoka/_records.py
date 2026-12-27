from __future__ import annotations

import dataclasses
import types
import typing
from collections.abc import Mapping
from dataclasses import dataclass
from datetime import UTC, datetime
from enum import StrEnum
from functools import cache
from typing import Any, NotRequired, TypedDict, TypeVar, cast

from ._codes import Code, ErrorClass
from ._errors import EokaError, RequestState


class Outcome(StrEnum):
    """Whether an action's completion was proven."""

    NOT_DISPATCHED = "not_dispatched"
    """No input reached the page; the action can be repeated."""
    OUTCOME_UNKNOWN = "outcome_unknown"
    """Input may have reached the page but completion was not proven."""
    VERIFIED_COMPLETE = "verified_complete"
    """The expectation, or the action's own check, held."""


class DispatchState(StrEnum):
    """Whether an action's input was sent to Chrome."""

    NOT_SENT = "not_sent"
    """Nothing was sent."""
    MAY_HAVE_BEEN_SENT = "may_have_been_sent"
    """The send was interrupted and may have landed."""
    ACKNOWLEDGED = "acknowledged"
    """Chrome acknowledged the input."""


class OperationState(StrEnum):
    """The lifecycle state of a durable operation record."""

    RUNNING = "running"
    """The action is still running."""
    FINISHED = "finished"
    """The action ended; see ``outcome`` and ``error_code``."""
    INTERRUPTED = "interrupted"
    """The server stopped before the action ended."""
    EXPIRED = "expired"
    """The record outlived its retention and its result is gone."""


class StepStatus(StrEnum):
    """How an agent step or script run ended."""

    RUNNING = "running"
    """The action is still running on the server."""
    VERIFIED_COMPLETE = "verified_complete"
    """Every action verified."""
    NOT_DISPATCHED = "not_dispatched"
    """The action failed before any input reached the page."""
    OUTCOME_UNKNOWN = "outcome_unknown"
    """Input may have reached the page but did not verify."""


class BrowserOwnership(StrEnum):
    """Whether closing the session also ends Chrome."""

    OWNED = "owned"
    """eoka launched Chrome and ``close`` stops it."""
    BORROWED = "borrowed"
    """Chrome was attached to and outlives ``close``."""


class RecordingState(StrEnum):
    """The state of a native recording."""

    RUNNING = "running"
    """Frames are being recorded."""
    FINALIZING = "finalizing"
    """The recording stopped and its file is being written."""
    COMPLETED = "completed"
    """The file was published; ``artifact`` describes it."""
    CANCELLED = "cancelled"
    """The recording was cancelled and nothing was published."""
    FAILED = "failed"
    """The recording failed; ``failure`` says where."""


@dataclass(frozen=True, slots=True)
class ProtocolVersion:
    """A sidecar protocol version."""

    major: int
    """Changes on breaking protocol changes."""
    minor: int
    """Changes on compatible additions."""


@dataclass(frozen=True, slots=True)
class TransportLimits:
    """The server's message size and concurrency limits."""

    max_message_bytes: int
    """The largest message the server accepts."""
    max_in_flight: int
    """How many requests may be outstanding at once."""


@dataclass(frozen=True, slots=True)
class ServerInfo:
    """What eoka-server reported when the session started."""

    protocol: ProtocolVersion
    """The server's sidecar protocol version."""
    server_version: str
    """The eoka-server release."""
    core_version: str
    """The eoka library version inside it."""
    methods: tuple[str, ...]
    """The protocol methods the server offers."""
    capabilities: tuple[str, ...]
    """The optional features the server offers."""
    limits: TransportLimits
    """Bounds on messages and requests in flight."""


@dataclass(frozen=True, slots=True)
class BrowserSessionInfo:
    """Who owns the Chrome behind a ``Browser``, and its version."""

    ownership: BrowserOwnership
    """``OWNED`` when eoka started Chrome, ``BORROWED`` when it attached."""
    browser_version: str
    """Chrome's actual product version, not a spoofed user agent."""


@dataclass(frozen=True, slots=True)
class TabInfo:
    """One open tab."""

    id: str
    """The tab's ID, for ``browser.page``."""
    title: str
    """The document title."""
    url: str
    """The tab's address."""
    unresponsive: bool = False
    """Whether the tab has not answered since this connection found it: a busy script, an open
    dialog or a crash. Using it waits for it, then fails with code ``unresponsive``. A tab that
    freezes later is not marked."""


@dataclass(frozen=True, slots=True)
class FrameInfo:
    """One frame of a page, cross-origin iframes included."""

    id: str
    """The frame ID, for ``Locator.in_frame`` and ``click_shadow``."""
    url: str
    """The frame's address."""
    name: str | None = None
    """The frame's name attribute, when it has one."""


@dataclass(frozen=True, slots=True)
class ErrorDetail:
    """The precise reason for a failure, with recovery advice."""

    code: Code | str
    """The precise snake_case reason, such as ``Code.TARGET_STALE``."""
    message: str
    """What went wrong."""
    hint: str | None = None
    """The next step to take."""
    retryable: bool | None = None
    """Whether repeating the call can succeed, when known."""
    context: Mapping[str, Any] | None = None
    """Where it happened: the page, the action status, the operation ID."""


@dataclass(frozen=True, slots=True)
class Receipt:
    """The evidence for one action. It never contains input values or page text."""

    action: str
    """The action kind, such as ``"click"``."""
    outcome: Outcome
    """Whether completion was proven."""
    dispatch: DispatchState
    """Whether the input may have reached the page."""
    target_id: str
    """The tab the action ran in."""
    started_at_ms: int
    """When the action started, in Unix milliseconds."""
    finished_at_ms: int
    """When the action finished, in Unix milliseconds."""
    elapsed_ms: int
    """How long the action took, in milliseconds."""
    already_satisfied: bool = False
    """True when the result held before any input."""
    preparation_may_have_executed: bool = False
    """True when scrolling or focusing may have run."""
    cleanup_pending: bool = False
    """True when held keys or buttons were not yet released."""
    verification: str | None = None
    """The check that proved completion, when one did."""
    effect: str | None = None
    """What a click without an expectation was seen to do: navigation, new_tab, download, ..."""
    destination_target_id: str | None = None
    """The tab that satisfied the expectation, when it was another tab."""
    download_guid: str | None = None
    """The download the action started."""

    @property
    def elapsed(self) -> float:
        """How long the action took, in seconds."""
        return self.elapsed_ms / 1000

    @property
    def started_at(self) -> datetime:
        """When the action started, in UTC."""
        return datetime.fromtimestamp(self.started_at_ms / 1000, tz=UTC)


@dataclass(frozen=True, slots=True)
class OperationRecord:
    """The durable record of an action, recoverable by ID after a lost reply."""

    id: str
    """The operation ID."""
    runtime_id: str
    """The server run that admitted it."""
    target_id: str
    """The tab it runs in."""
    action: str
    """The action kind."""
    state: OperationState
    """Whether it is still running."""
    outcome: Outcome
    """Whether completion was proven."""
    dispatch_intent: bool
    """Whether the server started sending input."""
    preparation_intent: bool
    """Whether the server started preparing the target."""
    started_at_ms: int
    """When it was admitted, in Unix milliseconds."""
    finished_at_ms: int | None = None
    """When it ended, in Unix milliseconds."""
    error_code: Code | str | None = None
    """The precise failure reason, when it failed."""
    error: ErrorDetail | None = None
    """The failure, with its hint."""
    receipt: Receipt | None = None
    """The action's receipt, once it has one."""

    @property
    def started_at(self) -> datetime:
        """When the operation was admitted, in UTC."""
        return datetime.fromtimestamp(self.started_at_ms / 1000, tz=UTC)

    @property
    def finished_at(self) -> datetime | None:
        """When the operation ended, in UTC, or None while it runs."""
        return None if self.finished_at_ms is None else datetime.fromtimestamp(self.finished_at_ms / 1000, tz=UTC)


@dataclass(frozen=True, slots=True)
class AgentControl:
    """One interactive control in an observation. ``target`` addresses it in ``page.step``."""

    target: str
    """The control's ref (``@eN``) for ``page.step`` or as the target of any page action, until the page navigates."""
    role: str
    """The ARIA role."""
    name: str
    """The accessible name."""
    disabled: bool = False
    """Whether the control is disabled."""
    focused: bool = False
    """Whether the control has focus."""
    editable: bool = False
    """Whether the control takes text."""
    readonly: bool = False
    """Whether the control is read-only."""
    required: bool = False
    """Whether the control must be filled."""
    invalid: bool = False
    """Whether the control fails validation."""
    checked: bool | None = None
    """The checked state of a checkbox, radio or switch."""
    expanded: bool | None = None
    """The expanded state of a disclosure control."""
    frame: str | None = None
    """The frame the control is in, when not the main frame."""
    validation_message: str | None = None
    """The browser's validation message, when invalid."""
    value: str | None = None
    """The current value of a text field, select or slider, when it has one. A password shows one bullet per character."""
    options: tuple[str, ...] = ()
    """The option labels of a native select, in order."""


@dataclass(frozen=True, slots=True)
class AgentFrame:
    """A frame's text summary inside an observation."""

    url: str
    """The frame's address."""
    title: str
    """The document title."""
    headings: tuple[str, ...]
    """The visible headings, in order."""
    messages: tuple[str, ...]
    """Visible alerts and status messages."""
    text_excerpt: str
    """The start of the visible text."""
    truncated: bool
    """Whether the excerpt was cut."""


@dataclass(frozen=True, slots=True)
class AgentPage:
    """The observed page: its text summary, tab, ``document.readyState`` and child frames."""

    tab_id: str
    """The tab's ID."""
    url: str
    """The page's address."""
    title: str
    """The document title."""
    ready_state: str
    """The document's readyState."""
    headings: tuple[str, ...]
    """The visible headings, in order."""
    messages: tuple[str, ...]
    """Visible alerts and status messages."""
    text_excerpt: str
    """The start of the visible text."""
    truncated: bool
    """Whether the excerpt was cut."""
    frames: tuple[AgentFrame, ...] = ()
    """The page's child frames."""


@dataclass(frozen=True, slots=True)
class AgentTab:
    """An open tab in an observation; ``selected`` marks the observed one."""

    id: str
    """The tab's ID."""
    url: str
    """The tab's address."""
    title: str
    """The document title."""
    selected: bool
    """Whether this is the observed tab."""


@dataclass(frozen=True, slots=True)
class AgentObservation:
    """A compact, paged snapshot of a page's controls and tabs, for agents choosing the next step."""

    observation_id: str
    """Identifies this observation."""
    tab_id: str
    """The observed tab."""
    tabs: tuple[AgentTab, ...]
    """Every open tab."""
    controls: tuple[AgentControl, ...]
    """The interactive controls, at most ``max_controls`` of them."""
    total_controls: int
    """Every matching control, including those not returned."""
    truncated: bool = False
    """Whether controls were left out."""
    warnings: tuple[str, ...] = ()
    """Anything that limited the observation."""
    page: AgentPage | None = None
    """The observed page and its frames."""
    next_cursor: str | None = None
    """Pass to ``observe(cursor=...)`` for the next controls, when more remain."""


@dataclass(frozen=True, slots=True)
class AgentChanges:
    """What a step changed on the same document, compared with the tab's previous observation."""

    url: str | None = None
    """The new address, when it changed."""
    title: str | None = None
    """The new document title, when it changed."""
    headings: tuple[str, ...] = ()
    """Headings that appeared."""
    messages: tuple[str, ...] = ()
    """Alerts and status messages that appeared."""
    text: str | None = None
    """Page text that appeared or changed, without the unchanged text around it."""
    added: tuple[AgentControl, ...] = ()
    """Controls that appeared."""
    changed: tuple[AgentControl, ...] = ()
    """Controls whose state or name changed, as they are now."""
    removed: tuple[str, ...] = ()
    """Targets of controls that are gone."""
    total_controls: int | None = None
    """The new control count, when it changed."""
    tabs: tuple[AgentTab, ...] | None = None
    """The open tabs, when they changed."""


@dataclass(frozen=True, slots=True)
class AgentStepResult:
    """An agent step's action record or error, and the observation after it."""

    status: StepStatus
    """How the step ended."""
    operation_id: str
    """The step's operation ID, for ``browser.operation``."""
    operation: OperationRecord | None = None
    """The action's record, when it ran."""
    operation_error: ErrorDetail | None = None
    """Why the action failed, when it did."""
    observation: AgentObservation | None = None
    """The page after the action."""
    changes: AgentChanges | None = None
    """What changed on the same document since the tab's previous observation; None after a navigation, so read ``observation``."""
    observation_error: str | None = None
    """Why the page could not be observed."""


@dataclass(frozen=True, slots=True)
class ScriptSaveResult:
    """eoka-runner YAML for the steps recorded in this browser session."""

    yaml: str
    """The script; pass it to ``run_script`` or store it. It holds no typed values unless inlined."""
    name: str
    """The script name."""
    url: str
    """The URL the script starts at."""
    steps: int
    """Steps in the script, the starting navigation included."""
    params: tuple[str, ...]
    """Params ``run_script`` needs values for."""
    warnings: tuple[str, ...]
    """Unstable or unverified steps that were saved anyway."""


@dataclass(frozen=True, slots=True)
class ScriptStepSummary:
    """One step of a script run."""

    index: int
    """The step number."""
    action: str
    """The step's action."""
    detail: str | None = None
    """A short description of the step."""
    locator: str | None = None
    """The step's target, as a one-line locator."""
    url: str | None = None
    """The step's URL, for navigations."""
    frame: Mapping[str, Any] | None = None
    """The iframe the step acts in."""


@dataclass(frozen=True, slots=True)
class ScriptFailedStep:
    """The step a script run stopped at."""

    index: int
    """The step number."""
    action: str
    """The step's action."""
    status: StepStatus
    """How the step ended."""
    error: ErrorDetail | None = None
    """Why it failed."""
    operation_id: str | None = None
    """The step's operation ID, for ``browser.operation``."""
    detail: str | None = None
    """A short description of the step."""
    locator: str | None = None
    """The step's target, as a one-line locator."""
    url: str | None = None
    """The step's URL, for navigations."""
    frame: Mapping[str, Any] | None = None
    """The iframe the step acts in."""
    result: Any = None
    """The step's own reply data, such as its operation record."""


@dataclass(frozen=True, slots=True)
class ScriptRetarget:
    """A step that ran on one of its recorded fallback targets because the page changed."""

    step: int
    """Its step number, counting the starting navigation as 1."""
    recorded: str
    """The recorded target, which matched nothing."""
    used: str
    """The fallback target it ran on."""


@dataclass(frozen=True, slots=True)
class ScriptRunResult:
    """How a script replay went."""

    status: StepStatus
    """``VERIFIED_COMPLETE`` when every step verified."""
    name: str
    """The script name."""
    total: int
    """Steps in the script."""
    completed: int
    """Steps replayed and verified before the run stopped."""
    steps: tuple[ScriptStepSummary, ...]
    """Every step."""
    remaining: tuple[ScriptStepSummary, ...]
    """Steps after the failed one, not run."""
    failed_step: ScriptFailedStep | None = None
    """The step the run stopped at."""
    next: str | None = None
    """What to do next after a failure."""
    observation: AgentObservation | None = None
    """The page after a failure."""
    observation_error: str | None = None
    """Why the page could not be observed."""
    retargeted: tuple[ScriptRetarget, ...] = ()
    """Steps whose recorded target matched nothing and that ran on a fallback target: update the script."""


@dataclass(frozen=True, slots=True)
class ScriptTrace:
    """The verified steps recorded in this browser session so far."""

    steps: tuple[Mapping[str, Any], ...]
    """Recorded steps, oldest first; typed text is shown as a character count."""
    dropped: int
    """Older steps dropped because the session keeps at most 500."""


class HandoffState(StrEnum):
    """Who has the browser during a handoff."""

    WITH_HUMAN = "with_human"
    """The person has control and has not handed back yet."""
    RETURNED = "returned"
    """The person pressed Hand back."""
    CANCELLED = "cancelled"
    """The live view stopped before the person handed back."""


@dataclass(frozen=True, slots=True)
class Handoff:
    """A request for a person to take over the browser."""

    reason: str
    """What the person was asked to do."""
    state: HandoffState
    """Who has the browser."""
    requested_at_ms: int
    """When the handoff started, in Unix milliseconds."""
    note: str | None = None
    """What the person typed when handing back. Untrusted text."""
    ended_at_ms: int | None = None
    """When the handoff ended, in Unix milliseconds."""


@dataclass(frozen=True, slots=True)
class LiveView:
    """A local page that streams the browser to a person."""

    url: str
    """Opens the live view. It carries a secret token after ``#``: share it only with the person who should control this browser."""
    control: bool
    """Whether viewers can use the mouse and keyboard now."""
    viewers: int
    """How many live views are open."""
    tab_id: str | None = None
    """The tab being shown."""
    handoff: Handoff | None = None
    """The latest handoff, if one was requested."""


@dataclass(frozen=True, slots=True)
class Artifact:
    """A file eoka-server wrote: a screenshot or a recording."""

    path: str
    """The absolute path of the file."""
    bytes: int
    """The file's size."""
    mime_type: str
    """The file's MIME type."""
    container: str | None = None
    """The recording container, for recordings."""


@dataclass(frozen=True, slots=True)
class RecordingFailure:
    """Where and why a recording failed."""

    stage: str
    """The stage that failed."""
    code: ErrorClass | str
    """The failure's error class."""
    message: str
    """What went wrong."""
    cleanup_uncertain: bool | None = None
    """True when the destination may still appear."""
    partial_path: str | None = None
    """A retained partial file, when one was kept."""


@dataclass(frozen=True, slots=True)
class RecordingRecord:
    """The state of a native recording."""

    recording_id: str
    """The recording's ID, for ``browser.recording``."""
    page_id: str
    """The tab being recorded."""
    state: RecordingState
    """Whether it runs, completed, failed or was cancelled."""
    path: str
    """Where the file is published."""
    artifact: Artifact | None = None
    """The published file, once completed."""
    duration_ms: int | None = None
    """The recording's duration in milliseconds, once completed."""
    frames: int | None = None
    """How many frames it holds, once completed."""
    failure: RecordingFailure | None = None
    """Why it failed."""


@dataclass(frozen=True, slots=True)
class TurnstileResult:
    """How a Cloudflare Turnstile challenge was passed."""

    clicks: int
    """Checkbox clicks it took; 0 when the page had no challenge."""
    elapsed_ms: int
    """How long solving took, in milliseconds."""

    @property
    def elapsed(self) -> float:
        """How long solving took, in seconds."""
        return self.elapsed_ms / 1000


@dataclass(frozen=True, slots=True)
class ShadowClick:
    """Where ``click_shadow`` clicked."""

    frame_id: str
    """The frame the element was in."""
    selector: str
    """The selector that matched."""
    x: float
    """Viewport x of the click, in CSS pixels."""
    y: float
    """Viewport y of the click, in CSS pixels."""


@dataclass(frozen=True, slots=True)
class FetchResponse:
    """A whole response read by ``page.fetch``."""

    url: str
    """The final URL, after redirects."""
    status: int
    """The HTTP status."""
    headers: Mapping[str, str]
    """Response headers, names lowercased."""
    body: str
    """The response body as text."""

    @property
    def ok(self) -> bool:
        """Whether the status is 200 to 299."""
        return 200 <= self.status < 300


@dataclass(frozen=True, slots=True)
class BoundedFetchResponse:
    """A response read by ``page.fetch_bounded``; ``truncated`` says whether the body was cut."""

    url: str
    """The final URL, after redirects."""
    status: int
    """The HTTP status."""
    status_text: str
    """The HTTP status text."""
    type: str
    """The Fetch API response type, such as ``basic``, ``cors`` or ``opaque``."""
    redirected: bool
    """Whether the request was redirected."""
    headers: Mapping[str, str]
    """Response headers, names lowercased."""
    body: str
    """The kept part of the body as text."""
    truncated: bool
    """Whether the body was cut at ``max_bytes``."""
    bytes_read: int
    """How many body bytes were kept."""
    body_omitted: str | None = None
    """Why the body was left out, such as ``"binary"``."""


@dataclass(frozen=True, slots=True)
class CaptchaInjection:
    """What ``solve_captcha`` injected into the page."""

    kind: str
    """How the token was delivered."""
    updated_count: int
    """Existing response fields that got the token."""
    created: tuple[str, ...]
    """Response fields created for the token."""
    callbacks: tuple[str, ...]
    """Callbacks called with the token."""
    errors: tuple[str, ...]
    """Problems met while injecting."""
    solver_user_agent: str | None = None
    """The user agent the solver used; use it for the rest of the session."""


class CookiePartitionKey(TypedDict):
    """A CHIPS partition key."""

    top_level_site: str
    """The top-level site the cookie is partitioned under."""
    has_cross_site_ancestor: NotRequired[bool]
    """Whether the cookie was set in a cross-site context."""


class SessionCookie(TypedDict):
    """One cookie of a captured browser session, HttpOnly cookies included."""

    name: str
    """The cookie name."""
    value: str
    """The cookie value."""
    domain: str
    """The cookie domain."""
    path: str
    """The cookie path."""
    secure: bool
    """Whether the cookie is Secure."""
    http_only: bool
    """Whether the cookie is HttpOnly."""
    expires: NotRequired[float | None]
    """Expiry in Unix seconds; a session cookie has none."""
    same_site: NotRequired[str | None]
    """The SameSite policy."""
    partition_key: NotRequired[CookiePartitionKey | None]
    """The CHIPS partition, for partitioned cookies."""


class BrowserState(TypedDict):
    """A complete authenticated browser session from ``page.capture_state``.

    It is plain JSON (``json.dumps(state)`` works), so persist it as is, with owner-only
    permissions: it holds authentication material.
    """

    cookies: list[SessionCookie]
    """Every cookie, HttpOnly included."""
    user_agent: str
    """The user agent."""
    url: str
    """The page's URL."""
    local_storage: NotRequired[dict[str, str]]
    """The origin's local storage."""
    session_storage: NotRequired[dict[str, str]]
    """The tab's session storage."""


T = TypeVar("T")


def _camel(name: str) -> str:
    head, *rest = name.split("_")
    return head + "".join(part[:1].upper() + part[1:] for part in rest)


@cache
def _hints(cls: type) -> dict[str, Any]:
    return typing.get_type_hints(cls)


def _convert(hint: Any, value: Any, where: str) -> Any:
    if value is None:
        return None
    origin = typing.get_origin(hint)
    if origin in (types.UnionType, typing.Union):
        for option in typing.get_args(hint):
            if option is type(None):
                continue
            try:
                return _convert(option, value, where)
            except (TypeError, ValueError):
                continue
        return value
    if origin is tuple:
        item = typing.get_args(hint)[0]
        if not isinstance(value, list):
            raise TypeError(f"{where} must be a list")
        entries = cast("list[Any]", value)
        return tuple(_convert(item, entry, where) for entry in entries)
    if origin in (Mapping, dict) or hint is Any:
        return value
    if isinstance(hint, type) and dataclasses.is_dataclass(hint):
        return decode(hint, value, where)
    if isinstance(hint, type) and issubclass(hint, StrEnum):
        try:
            return hint(value)
        except ValueError:
            return str(value)
    if hint is float and isinstance(value, int | float) and not isinstance(value, bool):
        return float(value)
    if hint in (int, str, bool) and not isinstance(value, hint):
        raise TypeError(f"{where} must be {hint.__name__}")
    if hint is int and isinstance(value, bool):
        raise TypeError(f"{where} must be int")
    return value


def decode(cls: type[T], data: Any, where: str | None = None) -> T:
    label = where or cls.__name__
    if not isinstance(data, Mapping):
        raise EokaError(ErrorClass.PROTOCOL, f"{label} must be an object", code=Code.DECODE_FAILED)
    values: dict[str, Any] = {}
    hints = _hints(cast(type, cls))
    for item in dataclasses.fields(cast(Any, cls)):
        key = item.name if item.name in data else _camel(item.name)
        if key not in data:
            if item.default is dataclasses.MISSING and item.default_factory is dataclasses.MISSING:
                raise EokaError(ErrorClass.PROTOCOL, f"{label} has no {item.name}", code=Code.DECODE_FAILED, request_state=RequestState.ACKNOWLEDGED)
            continue
        try:
            values[item.name] = _convert(hints[item.name], data[key], f"{label}.{item.name}")
        except TypeError as error:
            raise EokaError(ErrorClass.PROTOCOL, str(error), code=Code.DECODE_FAILED) from error
    return cls(**values)
