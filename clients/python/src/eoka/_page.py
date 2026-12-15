from __future__ import annotations

import asyncio
import base64
import math
import os
from collections.abc import Mapping
from types import TracebackType
from typing import Any, Literal, Self, cast
from urllib.parse import urlsplit

from . import ops as _ops
from ._actions import (
    Action,
    AgentAction,
    Click,
    Destination,
    Drag,
    Expecting,
    Fill,
    Focus,
    History,
    Hover,
    InputMode,
    Navigate,
    PressKey,
    ScrollIntoView,
    Select,
    Submit,
    Type,
    Upload,
    agent_wire,
    is_action,
    requires_expectation,
)
from ._codes import Code, ErrorClass
from ._errors import EokaError, OperationError, RequestState, ScriptRunError, as_mapping, coded, fields_of, invalid
from ._expectations import Expectation, expect_visible
from ._locators import Locator
from ._recording import Recording, recording_failure
from ._records import (
    AgentObservation,
    AgentStepResult,
    Artifact,
    BoundedFetchResponse,
    BrowserState,
    CaptchaInjection,
    FetchResponse,
    FrameInfo,
    Handoff,
    LiveView,
    OperationRecord,
    OperationState,
    Outcome,
    Receipt,
    RecordingRecord,
    RecordingState,
    ScriptRunResult,
    ScriptSaveResult,
    ScriptTrace,
    ShadowClick,
    StepStatus,
    TurnstileResult,
    decode,
)
from ._session import UUID_PATTERN, Session, checked_operation_id, new_operation_id, operation_failure, unsent_operation
from ._timing import (
    DEFAULT_ACTION_TIMEOUT,
    DEFAULT_WAIT_TIMEOUT,
    MAX_ACTION_TIMEOUT,
    MAX_WAIT,
    SERVER_GRACE,
    millis,
    scale_factor,
    seconds,
)
from .ops import PageExtract, PageRead

AgentMode = Literal["verify", "explore"]
"""How ``page.step`` treats its action: ``"verify"`` requires proof, ``"explore"`` reports what it saw."""
MouseButton = Literal["left", "right", "middle"]
"""A mouse button for ``mouse_down`` and ``mouse_up``."""
ScreenshotFormat = Literal["png", "jpeg", "webp"]
"""An image format for screenshots."""

MAX_FETCH_BYTES = 16 * 1024 * 1024
MAX_TURNSTILE = 120.0
MAX_CAPTCHA = 600.0
MAX_SCRIPT = 3600.0
MAX_OBSERVE = 60.0
MAX_STEP_ACTION = 300.0
DEFAULT_OBSERVE = 3.0
DEFAULT_STEP = 10.0
DEFAULT_SCRIPT = 300.0
DEFAULT_TURNSTILE = 30.0
DEFAULT_HANDBACK = 30.0
MAX_HANDBACK = 600.0
_RECORDING_ID = UUID_PATTERN
_PREPARATION = (
    "target not found",
    "target disconnected",
    "target disabled",
    "target hidden",
    "target readonly or not editable",
    "target moving",
    "target covered",
)
_BLOCKED = {
    "dialog_open": ("a dialog blocked the page before the result could be verified", "could not start because a dialog is open on the page"),
    "navigation_pending": (
        "a pending navigation blocked the page before the result could be verified",
        "could not start because the page is waiting on a navigation",
    ),
    "page_unresponsive": ("the page stopped answering before the result could be verified", "could not start because the page is not answering"),
}
_NOT_ROLLED_BACK = "The action was not rolled back; inspect the page before continuing."


def _subject(wire: Mapping[str, Any]) -> str:
    kind = str(wire.get("kind"))
    target = as_mapping(wire.get("target"))
    if target is not None:
        query = fields_of(target.get("query"))
        if query.get("kind") == "role":
            line = f"role:{query.get('role')}" + (f":{query['name']}" if query.get("name") is not None else "")
        else:
            line = f"{query.get('kind')}:{query.get('selector', query.get('text'))}"
        return f"{kind} {line!r}"
    if isinstance(wire.get("key"), str):
        return f"{kind} {wire['key']!r}"
    url = wire.get("url")
    if isinstance(url, str):
        parts = urlsplit(url)
        origin = f"{parts.scheme}://{parts.netloc}" if parts.netloc else f"{parts.scheme}:" if parts.scheme else ""
        return f"{kind} {(origin + parts.path)[:200]!r}"
    return kind


def _failure_message(wire: Mapping[str, Any], expect: Expectation | None, timeout: float, record: OperationRecord) -> str:
    detail = record.error
    if record.state == OperationState.RUNNING or detail is None:
        return f"operation {record.id} is {record.state} with outcome {record.outcome}; verified completion was not established"
    what = _subject(wire)
    dispatch = record.receipt.dispatch if record.receipt is not None else ("may_have_been_sent" if record.dispatch_intent else "not_sent")
    dispatched = "was dispatched" if dispatch == "acknowledged" else "may have been dispatched"
    blocked = _BLOCKED.get(str(record.error_code or detail.code))
    if blocked is not None:
        interrupted, refused = blocked
        report = detail.message.rstrip(". ")
        if dispatch == "not_sent":
            return f"{what} {refused}: {report}. The page received no input."
        return f"{what} {dispatched}, then {interrupted}: {report}. {_NOT_ROLLED_BACK}"
    reason = detail.message.rstrip(". \n")
    if record.error_code != Code.ACTION_TIMEOUT:
        if dispatch == "not_sent":
            return f"{what} failed: {reason}. The page received no input."
        return f"{what} {dispatched} and failed: {reason}. {_NOT_ROLLED_BACK}"
    limit = f"{timeout:g}s"
    if dispatch != "not_sent":
        unmet = "its result was not verified" if expect is None else f"its expectation ({expect._describe()}) was not met"
        return f"{what} {dispatched}, but {unmet} within {limit}. {_NOT_ROLLED_BACK}"
    because = next((f": {item}" for item in _PREPARATION if item in detail.message), "")
    if not because and "queue admission" in detail.message:
        because = " while waiting for earlier actions on this page"
    return f"{what} timed out after {limit}{because}. The page received no input."


def _params(fields: Mapping[str, Any]) -> dict[str, Any]:
    return {key: value for key, value in fields.items() if value is not None}


_STATE_WIRE = {"user_agent": "userAgent", "local_storage": "localStorage", "session_storage": "sessionStorage"}
_STATE_KEYS = {wire: sdk for sdk, wire in _STATE_WIRE.items()}


def _destination(value: Destination | str) -> str:
    try:
        return str(Destination(value))
    except ValueError:
        raise invalid(f"destination must be one of {', '.join(item.value for item in Destination)}, got {value!r}") from None


_BUTTONS = ("left", "right", "middle")


def _choice(value: str | None, name: str, allowed: tuple[str, ...]) -> str | None:
    if value is not None and value not in allowed:
        raise invalid(f"{name} must be one of {', '.join(allowed)}, got {value!r}")
    return value


def _bounded_int(value: Any, name: str, low: int, high: int) -> int:
    if isinstance(value, bool) or not isinstance(value, int) or not low <= value <= high:
        raise invalid(f"{name} must be an int from {low} to {high}, got {value!r}")
    return value


class Page:
    """One browser tab. Actions are verified: each returns a ``Receipt`` only once its result is proven.

    A result is proven by the action's own check (``fill`` reads the value back, ``goto``
    waits for the document) or by the ``expect`` that ``click``, ``type``, ``press_key``,
    ``submit``, ``drag`` and ``double_click`` require. Get pages from ``Browser.new_page``,
    ``Browser.pages`` or ``Browser.page``; a handle does not own its tab, so ``close``
    (or ``async with``) closes it explicitly.
    """

    _session: Session
    _id: str
    _operations: _ops.Operations

    def __init__(self, *args: object, **kwargs: object) -> None:
        """Not for applications: get pages from ``browser.new_page``, ``browser.page`` or ``browser.pages``."""
        raise TypeError("get a Page from browser.new_page(), browser.page() or browser.pages()")

    @classmethod
    def _create(cls, session: Session, page_id: str) -> Page:
        page = cls.__new__(cls)
        page._session = session
        page._id = page_id
        page._operations = _ops.Operations(page)
        return page

    @property
    def id(self) -> str:
        """The tab's target ID."""
        return self._id

    @property
    def ops(self) -> _ops.Operations:
        """Every eoka CLI operation bound to this page, generated from the operation catalog.

        For example ``await page.ops.console()`` or ``await page.ops.cookies()``. Inputs and
        results are wire-shaped; catalog actions return their record without verifying it.
        """
        return self._operations

    def __repr__(self) -> str:
        """The page's ID."""
        return f"Page(id={self._id!r})"

    async def __aenter__(self) -> Self:
        """Returns the page; leaving the block closes the tab."""
        return self

    async def __aexit__(self, kind: type[BaseException] | None, error: BaseException | None, traceback: TracebackType | None) -> None:
        """Closes the tab."""
        await self.close()

    def supports(self, method: str) -> bool:
        """Whether the connected eoka-server offers this protocol method."""
        return self._session.supports(method)

    def has_capability(self, name: str) -> bool:
        """Whether the connected eoka-server offers this capability, such as ``nativeRecording``."""
        return self._session.has_capability(name)

    async def invoke(self, method: str, params: Mapping[str, Any] | None = None, *, timeout: float | None = None) -> Any:
        """Calls any page-scoped protocol method by name, adding this page's ID, and returns its raw JSON result.

        ``timeout`` bounds the wait for the reply in seconds (default 120, extended by any
        server-side wait the call requests). Prefer the typed methods and ``page.ops``.
        """
        local = None if timeout is None else seconds(timeout, "timeout")
        return await self._session.call(method, {**(params or {}), "pageId": self._id}, timeout=local)

    async def do(
        self,
        action: Action,
        *,
        expect: Expectation | None = None,
        timeout: float | None = None,
        missing_target: float | None = None,
        destination: Destination | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Runs ``action`` and returns its receipt once completion is verified.

        A click, typing, key press, submit or drag must come through its ``expecting``
        method (``Click(target).expecting(expect_url_contains("/done"))``); other actions
        prove themselves and take an optional ``expect``. ``timeout`` is the action's whole
        budget in seconds (default 30), and the SDK waits 10 s longer for the server's
        answer. ``missing_target`` is how long a target that matches nothing may stay
        missing (default 5 s). Cancelling the call asks the server to cancel the action.
        A failure raises ``OperationError``: check ``uncertain`` before repeating anything.
        """
        identifier = checked_operation_id(operation_id)
        try:
            budget = DEFAULT_ACTION_TIMEOUT if timeout is None else seconds(timeout, "timeout", maximum=MAX_ACTION_TIMEOUT)
        except EokaError as error:
            raise operation_failure(error, identifier) from error
        loop = asyncio.get_running_loop()
        deadline = loop.time() + budget + SERVER_GRACE
        wire, expectation, options = self._prepare(action, identifier, expect, budget, missing_target, destination, wait_for_target)
        record: OperationRecord | None = None
        try:
            record = await self._admit(identifier, wire, options, deadline - loop.time())
            while record.state == OperationState.RUNNING:
                remaining = deadline - loop.time()
                if remaining <= 0:
                    break
                wait_ms = max(0, min(int(MAX_WAIT * 1000), int((remaining - SERVER_GRACE / 2) * 1000)))
                record = await self._session.operation_call("durableActions", "operations.wait", {"id": identifier, "timeout_ms": wait_ms}, timeout=remaining)
                if wait_ms == 0:
                    break
        except asyncio.CancelledError:
            self._session.cancel_abandoned(identifier)
            raise
        except EokaError as error:
            failure = operation_failure(error, identifier, record)
            if record is not None and failure.request_state == RequestState.NOT_SENT:
                failure.request_state = RequestState.ACKNOWLEDGED
            raise failure from error
        return self._verified(identifier, wire, expectation, budget, record)

    async def perform(
        self,
        action: Action,
        *,
        expect: Expectation | None = None,
        timeout: float | None = None,
        missing_target: float | None = None,
        destination: Destination | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> OperationRecord:
        """Starts ``action`` and returns its record once the server admits it, without waiting for verification.

        Most callers want ``do``. Follow the record with ``browser.wait_operation``.
        Cancelling the call asks the server to cancel the action.
        """
        identifier = checked_operation_id(operation_id)
        try:
            budget = DEFAULT_ACTION_TIMEOUT if timeout is None else seconds(timeout, "timeout", maximum=MAX_ACTION_TIMEOUT)
        except EokaError as error:
            raise operation_failure(error, identifier) from error
        wire, _, options = self._prepare(action, identifier, expect, budget if timeout is not None else None, missing_target, destination, wait_for_target)
        try:
            return await self._admit(identifier, wire, options, None)
        except asyncio.CancelledError:
            self._session.cancel_abandoned(identifier)
            raise
        except EokaError as error:
            raise operation_failure(error, identifier) from error

    def _prepare(
        self,
        action: Any,
        identifier: str,
        expect: Expectation | None,
        budget: float | None,
        missing_target: float | None,
        destination: Destination | None,
        wait_for_target: bool | None,
    ) -> tuple[dict[str, Any], Expectation | None, dict[str, Any]]:
        if isinstance(action, Expecting):
            if expect is not None:
                raise unsent_operation(
                    Code.INVALID_PARAMS, f"{type(action.action).__name__} carries its expectation from expecting(); pass it once", identifier
                )
            expect = action.expect
        elif requires_expectation(action):
            raise unsent_operation(
                Code.EXPECTATION_REQUIRED,
                f"{type(action).__name__} requires an expectation before dispatch; use {type(action).__name__}(...).expecting(expect)",
                identifier,
            )
        elif not is_action(action):
            raise unsent_operation(Code.INVALID_PARAMS, f"do and perform take an Action such as Fill or Navigate, got {type(action).__name__}", identifier)
        if expect is not None and not isinstance(expect, Expectation):
            raise unsent_operation(
                Code.INVALID_PARAMS,
                f"expect must be an Expectation from expect_text, expect_url or another expect_* function, got {type(expect).__name__}",
                identifier,
            )
        if isinstance(action, Expecting) and expect is None:
            raise unsent_operation(Code.EXPECTATION_REQUIRED, f"{type(action.action).__name__} requires an expectation before dispatch", identifier)
        try:
            wire = action._wire()
            options: dict[str, Any] = {}
            if expect is not None:
                options["expect"] = expect._wire()
            if budget is not None:
                options["timeout_ms"] = millis(budget)
            if missing_target is not None:
                options["missing_target_ms"] = millis(seconds(missing_target, "missing_target", maximum=MAX_ACTION_TIMEOUT))
            if destination is not None:
                options["destination"] = _destination(destination)
            if wait_for_target is not None:
                options["wait_for_target"] = bool(wait_for_target)
        except EokaError as error:
            raise operation_failure(error, identifier) from error
        except ValueError as error:
            raise unsent_operation(Code.INVALID_PARAMS, str(error), identifier) from error
        return wire, expect, options

    async def _admit(self, identifier: str, wire: dict[str, Any], options: dict[str, Any], timeout: float | None) -> OperationRecord:
        self._session.require_capability("durableActions")
        params: dict[str, Any] = {"pageId": self._id, "operation_id": identifier, "action": wire}
        if options:
            params["options"] = options
        return decode(OperationRecord, await self._session.call("actions.perform", params, timeout=timeout))

    def _verified(self, identifier: str, wire: dict[str, Any], expect: Expectation | None, budget: float, record: OperationRecord) -> Receipt:
        receipt = record.receipt
        if (
            record.state == OperationState.FINISHED
            and record.outcome == Outcome.VERIFIED_COMPLETE
            and receipt is not None
            and receipt.outcome == Outcome.VERIFIED_COMPLETE
            and record.error_code is None
        ):
            return receipt
        if record.state == OperationState.RUNNING:
            raise OperationError(
                ErrorClass.OPERATION,
                f"operation {identifier} was still running when its {budget:g}s budget ended; recover it with browser.wait_operation",
                operation_id=identifier,
                record=record,
                code=Code.OPERATION_RUNNING,
            )
        code = record.error_code or (record.error.code if record.error is not None else str(record.outcome))
        error_class = _class_for(code)
        raise OperationError(
            error_class,
            _failure_message(wire, expect, budget, record),
            operation_id=identifier,
            record=record,
            code=code,
            data=None if record.error is None else {"detail": {"code": record.error.code, "message": record.error.message, "hint": record.error.hint}},
        )

    async def goto(
        self,
        url: str,
        *,
        referrer: str | None = None,
        headers: Mapping[str, str] | None = None,
        expect: Expectation | None = None,
        timeout: float | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Navigates to ``url`` and returns once the new document loads.

        ``referrer`` or ``headers`` (not both) shape the request. ``expect`` adds a condition
        beyond the load; ``timeout`` is the budget in seconds (default 30).
        """
        return await self.do(Navigate(url, referrer, headers), expect=expect, timeout=timeout, operation_id=operation_id)

    async def click(
        self,
        target: Locator | str,
        *,
        expect: Expectation,
        human: bool = False,
        timeout: float | None = None,
        missing_target: float | None = None,
        destination: Destination | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Clicks ``target``; ``expect`` is required: the condition that proves the click worked.

        ``human=True`` moves the pointer along a human path with human timing.
        """
        return await self.do(
            Click(target, human=human).expecting(expect),
            timeout=timeout,
            missing_target=missing_target,
            destination=destination,
            wait_for_target=wait_for_target,
            operation_id=operation_id,
        )

    async def double_click(
        self,
        target: Locator | str,
        *,
        expect: Expectation,
        human: bool = False,
        timeout: float | None = None,
        missing_target: float | None = None,
        destination: Destination | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Double-clicks ``target``; ``expect`` is required."""
        return await self.do(
            Click(target, human=human, double=True).expecting(expect),
            timeout=timeout,
            missing_target=missing_target,
            destination=destination,
            wait_for_target=wait_for_target,
            operation_id=operation_id,
        )

    async def hover(
        self,
        target: Locator | str,
        *,
        human: bool = False,
        expect: Expectation | None = None,
        timeout: float | None = None,
        missing_target: float | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Moves the pointer over ``target`` and checks it is hovered."""
        return await self.do(
            Hover(target, human=human),
            expect=expect,
            timeout=timeout,
            missing_target=missing_target,
            wait_for_target=wait_for_target,
            operation_id=operation_id,
        )

    async def fill(
        self,
        target: Locator | str,
        value: str,
        *,
        mode: InputMode | None = None,
        human: bool = False,
        expect: Expectation | None = None,
        timeout: float | None = None,
        missing_target: float | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Replaces the value of an input, textarea or editable element and checks the value took.

        ``mode`` picks how text is entered (default: ``InputMode.HUMAN`` with stealth,
        ``InputMode.SEQUENTIAL`` without); ``human=True`` is ``mode=InputMode.HUMAN``.
        Human typing averages about 240 ms a character, so raise ``timeout`` for long text.
        """
        return await self.do(
            Fill(target, value, _mode(mode, human)),
            expect=expect,
            timeout=timeout,
            missing_target=missing_target,
            wait_for_target=wait_for_target,
            operation_id=operation_id,
        )

    async def type(
        self,
        target: Locator | str,
        text: str,
        *,
        expect: Expectation,
        mode: InputMode | None = None,
        human: bool = False,
        timeout: float | None = None,
        missing_target: float | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Types ``text`` into ``target`` after its current value; ``expect`` is required."""
        return await self.do(
            Type(target, text, _mode(mode, human)).expecting(expect),
            timeout=timeout,
            missing_target=missing_target,
            wait_for_target=wait_for_target,
            operation_id=operation_id,
        )

    async def select(
        self,
        target: Locator | str,
        *values: str,
        expect: Expectation | None = None,
        timeout: float | None = None,
        missing_target: float | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Selects the options whose ``value`` attributes are ``values`` (several for a multiple select) and checks them.

        A single value that is no option's ``value`` selects the option with that visible text.
        """
        return await self.do(
            Select(target, values), expect=expect, timeout=timeout, missing_target=missing_target, wait_for_target=wait_for_target, operation_id=operation_id
        )

    async def upload(
        self,
        target: Locator | str,
        *files: str | os.PathLike[str],
        expect: Expectation | None = None,
        timeout: float | None = None,
        missing_target: float | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Sets the files of a file input and checks them. Relative paths resolve against the current directory."""
        return await self.do(
            Upload(target, [os.path.abspath(os.fspath(file)) for file in files]),
            expect=expect,
            timeout=timeout,
            missing_target=missing_target,
            wait_for_target=wait_for_target,
            operation_id=operation_id,
        )

    async def press_key(
        self, key: str, *, expect: Expectation, timeout: float | None = None, destination: Destination | None = None, operation_id: str | None = None
    ) -> Receipt:
        """Presses one key, such as ``"Enter"`` or ``"Control+A"``, on the focused element; ``expect`` is required."""
        return await self.do(PressKey(key).expecting(expect), timeout=timeout, destination=destination, operation_id=operation_id)

    async def submit(
        self,
        target: Locator | str,
        *,
        expect: Expectation,
        timeout: float | None = None,
        missing_target: float | None = None,
        destination: Destination | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Submits the form ``target`` belongs to; ``expect`` is required."""
        return await self.do(
            Submit(target).expecting(expect),
            timeout=timeout,
            missing_target=missing_target,
            destination=destination,
            wait_for_target=wait_for_target,
            operation_id=operation_id,
        )

    async def drag(
        self,
        target: Locator | str,
        dx: float,
        dy: float,
        *,
        expect: Expectation,
        timeout: float | None = None,
        missing_target: float | None = None,
        wait_for_target: bool | None = None,
        operation_id: str | None = None,
    ) -> Receipt:
        """Presses on ``target`` and drags it by ``dx``, ``dy`` CSS pixels; ``expect`` is required."""
        return await self.do(
            Drag(target, dx, dy).expecting(expect), timeout=timeout, missing_target=missing_target, wait_for_target=wait_for_target, operation_id=operation_id
        )

    async def focus(
        self, target: Locator | str, *, timeout: float | None = None, missing_target: float | None = None, operation_id: str | None = None
    ) -> Receipt:
        """Focuses ``target`` and checks it has focus."""
        return await self.do(Focus(target), timeout=timeout, missing_target=missing_target, operation_id=operation_id)

    async def scroll_into_view(
        self, target: Locator | str, *, timeout: float | None = None, missing_target: float | None = None, operation_id: str | None = None
    ) -> Receipt:
        """Scrolls ``target`` into the viewport and checks it is there."""
        return await self.do(ScrollIntoView(target), timeout=timeout, missing_target=missing_target, operation_id=operation_id)

    async def back(self, *, expect: Expectation | None = None, timeout: float | None = None, operation_id: str | None = None) -> Receipt:
        """Goes back one history entry and waits for the document."""
        return await self.do(History(-1), expect=expect, timeout=timeout, operation_id=operation_id)

    async def forward(self, *, expect: Expectation | None = None, timeout: float | None = None, operation_id: str | None = None) -> Receipt:
        """Goes forward one history entry and waits for the document."""
        return await self.do(History(1), expect=expect, timeout=timeout, operation_id=operation_id)

    async def reload(self, *, expect: Expectation | None = None, timeout: float | None = None, operation_id: str | None = None) -> Receipt:
        """Reloads the page and waits for the new document."""
        return await self.do(History(0), expect=expect, timeout=timeout, operation_id=operation_id)

    async def text(self, *, timeout: float | None = None) -> str:
        """The visible text of the page."""
        return str(await self.invoke("text", timeout=timeout))

    async def read(
        self,
        *,
        selector: str | None = None,
        full: bool = False,
        links: bool = True,
        images: bool = False,
        max_chars: int | None = None,
        offset: int | None = None,
        timeout: float | None = None,
    ) -> PageRead:
        """The page's main content as markdown, iframes and shadow DOM included.

        No model runs: boilerplate is dropped by rules. When ``truncated`` is true,
        call again with ``offset=next_offset``.
        """
        return await self._operations.read(
            selector=selector,
            full=full or None,
            no_links=None if links else True,
            images=images or None,
            max_chars=max_chars,
            offset=offset,
            call_timeout=timeout,
        )

    async def extract(
        self,
        *,
        schema: Any = None,
        selector: str | None = None,
        full: bool = False,
        images: bool = False,
        max_groups: int | None = None,
        max_rows: int | None = None,
        timeout: float | None = None,
    ) -> PageExtract:
        """The page's embedded data, tables and repeated lists as rows, without a model.

        Records the page embeds (Next.js, Nuxt, Apollo or Redux state) and shows come first.

        With ``schema`` (a JSON Schema), columns and labelled fields are mapped to its
        properties by name into ``data``; properties it cannot map are listed in ``missing``.
        """
        return await self._operations.extract(
            schema=schema,
            selector=selector,
            full=full or None,
            images=images or None,
            max_groups=max_groups,
            max_rows=max_rows,
            call_timeout=timeout,
        )

    async def content(self, *, timeout: float | None = None) -> str:
        """The page's serialized HTML."""
        return str(await self.invoke("content", timeout=timeout))

    async def title(self, *, timeout: float | None = None) -> str:
        """The document title."""
        return str((await self.invoke("info", timeout=timeout))["title"])

    async def url(self, *, timeout: float | None = None) -> str:
        """The current URL."""
        return str((await self.invoke("info", timeout=timeout))["url"])

    async def get_text(self, selector: str, *, timeout: float | None = None) -> str:
        """The text of the first element matching a CSS selector."""
        return str(await self.invoke("get_text", {"selector": selector}, timeout=timeout))

    async def get_attribute(self, selector: str, name: str, *, timeout: float | None = None) -> str | None:
        """An attribute of the first element matching a CSS selector, or None when it is absent."""
        value = (await self.invoke("get_attribute", {"selector": selector, "name": name}, timeout=timeout)).get("value")
        return None if value is None else str(value)

    async def exists(self, selector: str, *, timeout: float | None = None) -> bool:
        """Whether a CSS selector matches any element."""
        return bool((await self.invoke("exists", {"selector": selector}, timeout=timeout))["exists"])

    async def wait_until(self, expect: Expectation, *, timeout: float | None = None) -> None:
        """Waits until ``expect`` holds, such as ``expect_text(text("Total"), "42")``.

        ``timeout`` is how long the server waits, in seconds (default 30); the SDK waits
        10 s longer for its answer.
        """
        if not isinstance(expect, Expectation):
            raise invalid(f"wait_until needs an Expectation, got {type(expect).__name__}")
        await self._wait({"expect": expect._wire()}, timeout)

    async def wait_for_visible(self, target: Locator | str, *, timeout: float | None = None) -> None:
        """Waits until ``target`` matches a visible element; ``wait_until(expect_visible(target))``."""
        await self.wait_until(expect_visible(target), timeout=timeout)

    async def wait_for(self, selector: str, *, timeout: float | None = None) -> None:
        """Waits until a CSS selector matches an element."""
        await self._wait({"selector": selector, "state": "attached"}, timeout)

    async def wait_for_text(self, text: str, *, timeout: float | None = None) -> None:
        """Waits until the page shows ``text``."""
        await self._wait({"text": text}, timeout)

    async def _wait(self, condition: dict[str, Any], timeout: float | None) -> None:
        budget = DEFAULT_WAIT_TIMEOUT if timeout is None else seconds(timeout, "timeout")
        await self._session.call("wait", {**condition, "pageId": self._id, "timeout": millis(budget)}, timeout=budget + SERVER_GRACE)

    async def evaluate(self, function: str, *args: Any, timeout: float | None = None) -> Any:
        """Calls a JavaScript function, given as source such as ``"(a, b) => a + b"``, with JSON ``args`` and returns its JSON result.

        Promises are awaited. Arguments and result are each at most 1 MiB of JSON.
        """
        return await self.invoke("eval", {"code": function, "function": True, "arguments": list(args)}, timeout=timeout)

    async def evaluate_raw(self, script: str, *, timeout: float | None = None) -> Any:
        """Evaluates a script (an expression or statements, not a function) and returns its JSON result."""
        return await self.invoke("eval", {"code": script, "raw": True, "json": True}, timeout=timeout)

    async def execute(self, function: str, *args: Any, timeout: float | None = None) -> None:
        """Calls a JavaScript function, given as source, for its side effects and discards the result."""
        await self.invoke("exec", {"code": function, "function": True, "arguments": list(args)}, timeout=timeout)

    async def execute_raw(self, script: str, *, timeout: float | None = None) -> None:
        """Evaluates a script for its side effects."""
        await self.invoke("exec", {"code": script, "raw": True}, timeout=timeout)

    async def frames(self, *, timeout: float | None = None) -> list[FrameInfo]:
        """Every frame of the page, cross-origin iframes included."""
        return [decode(FrameInfo, frame) for frame in await self.invoke("frames", timeout=timeout)]

    async def click_shadow(self, selector: str, *, frame_id: str | None = None, timeout: float | None = None) -> ShadowClick:
        """Clicks the first match of a CSS selector searched through every shadow root, closed ones included.

        It is a primitive: nothing verifies the click's effect. ``timeout`` is how long the
        server looks for the element, in seconds (default 10).
        """
        budget = None if timeout is None else seconds(timeout, "timeout", maximum=MAX_WAIT - SERVER_GRACE)
        params = _params({"selector": selector, "frame_id": frame_id, "timeout_ms": None if budget is None else millis(budget)})
        return decode(ShadowClick, await self.invoke("click_shadow", params, timeout=None if budget is None else budget + SERVER_GRACE))

    async def solve_turnstile(self, *, timeout: float | None = None) -> TurnstileResult:
        """Clicks a Cloudflare Turnstile checkbox until the page leaves the challenge.

        A page without a challenge returns zero clicks. ``timeout`` is how long it tries, in
        seconds (default 30, at most 120). Best effort; not a general CAPTCHA solver.
        """
        budget = DEFAULT_TURNSTILE if timeout is None else seconds(timeout, "timeout", maximum=MAX_TURNSTILE)
        result = await self.invoke("captcha.turnstile", {"timeout_ms": millis(budget)}, timeout=budget + SERVER_GRACE)
        return decode(TurnstileResult, result)

    async def solve_captcha(
        self,
        *,
        api_key: str,
        website_url: str,
        website_key: str,
        enterprise_payload: Any = None,
        api_domain: str | None = None,
        callback: str | None = None,
        timeout: float | None = None,
    ) -> CaptchaInjection:
        """Solves a reCAPTCHA v2 Enterprise challenge through Anti-Captcha and injects the token.

        Needs an eoka-server built with ``anti-captcha``. ``timeout`` bounds the solve in
        seconds (default 600, the maximum).
        """
        budget = MAX_CAPTCHA if timeout is None else seconds(timeout, "timeout", maximum=MAX_CAPTCHA)
        params = _params(
            {
                "apiKey": api_key,
                "websiteURL": website_url,
                "websiteKey": website_key,
                "captchaMode": "anti_captcha_proxyless",
                "captchaType": "recaptcha_v2_enterprise",
                "enterprisePayload": enterprise_payload,
                "apiDomain": api_domain,
                "callback": callback,
                "timeoutMs": millis(budget),
            }
        )
        result = await self.invoke("page.solve_captcha", params, timeout=budget + SERVER_GRACE)
        return decode(CaptchaInjection, result["injection"])

    async def capture_state(self, *, timeout: float | None = None) -> BrowserState:
        """Captures the browser session (cookies, HttpOnly too, storage, user agent and URL) for ``restore_state``.

        The state is plain JSON holding authentication material: store it owner-only.
        """
        wire = fields_of(fields_of(await self.invoke("page.capture_state", timeout=timeout)).get("state"))
        state: dict[str, Any] = {_STATE_KEYS.get(key, key): value for key, value in wire.items()}
        return cast("BrowserState", state)

    async def restore_state(self, state: BrowserState, *, timeout: float | None = None) -> None:
        """Restores a session captured by ``capture_state``."""
        if not isinstance(state, Mapping):
            raise invalid(f"restore_state takes the BrowserState from capture_state, got {type(state).__name__}")
        wire_keys = {wire: sdk for sdk, wire in _STATE_WIRE.items()}
        camel = sorted(key for key in state if key in wire_keys)
        if camel:
            raise invalid(f"BrowserState keys are snake_case; rename {', '.join(f'{key} to {wire_keys[key]}' for key in camel)}")
        wire = {_STATE_WIRE.get(key, key): value for key, value in state.items()}
        await self.invoke("page.restore_state", {"state": wire}, timeout=timeout)

    async def fetch(
        self,
        url: str,
        *,
        method: str | None = None,
        headers: Mapping[str, str] | None = None,
        body: str | None = None,
        redirect: Literal["follow", "manual", "error"] | None = None,
        timeout: float | None = None,
    ) -> FetchResponse:
        """Runs ``fetch`` in the page, with its cookies and origin, and returns the whole response.

        A body over 16 MiB raises ``Code.FETCH_BODY_TRUNCATED`` and a binary one
        ``Code.FETCH_BINARY_BODY``; use ``fetch_bounded`` to inspect those.
        """
        response = await self.fetch_bounded(url, MAX_FETCH_BYTES, method=method, headers=headers, body=body, redirect=redirect, timeout=timeout)
        if response.truncated or response.body_omitted == "binary":
            code = Code.FETCH_BODY_TRUNCATED if response.truncated else Code.FETCH_BINARY_BODY
            reason = f"exceeds {MAX_FETCH_BYTES} bytes" if response.truncated else "is binary"
            raise coded(code, f"the response body {reason}; use fetch_bounded to inspect it", request_state=RequestState.ACKNOWLEDGED)
        return FetchResponse(url=response.url, status=response.status, headers=response.headers, body=response.body)

    async def fetch_bounded(
        self,
        url: str,
        max_bytes: int,
        *,
        method: str | None = None,
        headers: Mapping[str, str] | None = None,
        body: str | None = None,
        redirect: Literal["follow", "manual", "error"] | None = None,
        timeout: float | None = None,
    ) -> BoundedFetchResponse:
        """Runs ``fetch`` in the page and keeps at most ``max_bytes`` of the body (0 reads status and headers only)."""
        limit = _bounded_int(max_bytes, "max_bytes", 0, MAX_FETCH_BYTES)
        _choice(redirect, "redirect", ("follow", "manual", "error"))
        params = _params(
            {"url": url, "method": method, "headers": None if headers is None else dict(headers), "body": body, "redirect": redirect, "max_body": limit}
        )
        result = await self.invoke("fetch", params, timeout=timeout)
        if not isinstance(result, Mapping):
            raise EokaError(ErrorClass.PROTOCOL, "fetch returned a bare body instead of a response", code=Code.DECODE_FAILED)
        return decode(BoundedFetchResponse, result)

    async def screenshot(
        self,
        *,
        format: ScreenshotFormat | None = None,
        quality: int | None = None,
        clip: Mapping[str, float] | None = None,
        full_page: bool = False,
        timeout: float | None = None,
    ) -> bytes:
        """A screenshot of the viewport (or ``clip`` region, or the ``full_page``) as image bytes, PNG by default.

        ``quality`` is 0 to 100 for JPEG and WebP; ``clip`` is ``{"x", "y", "width", "height"}``
        in CSS pixels. Images over 16 MiB raise ``ErrorClass.SCREENSHOT_TOO_LARGE``: use
        ``screenshot_to_file``.
        """
        self._session.require_capability("screenshotOptions")
        params = self._capture(format, quality, clip, full_page)
        result = await self.invoke("screenshot", {**params, "inline": True}, timeout=timeout)
        return base64.b64decode(result["dataBase64"])

    async def screenshot_to_file(
        self,
        path: str | os.PathLike[str],
        *,
        format: ScreenshotFormat | None = None,
        quality: int | None = None,
        clip: Mapping[str, float] | None = None,
        full_page: bool = False,
        timeout: float | None = None,
    ) -> Artifact:
        """Writes a screenshot to ``path`` without overwriting an existing file and returns the file."""
        self._session.require_capability("screenshotFile")
        params = self._capture(format, quality, clip, full_page)
        result = await self.invoke("screenshot", {**params, "output": os.path.abspath(os.fspath(path))}, timeout=timeout)
        return decode(Artifact, result)

    def _capture(self, format: str | None, quality: int | None, clip: Mapping[str, float] | None, full_page: bool) -> dict[str, Any]:
        if format is not None and format not in ("png", "jpeg", "webp"):
            raise invalid(f"format must be png, jpeg or webp, got {format!r}")
        if quality is not None:
            _bounded_int(quality, "quality", 0, 100)
        if clip is not None and full_page:
            raise invalid("clip and full_page cannot be combined")
        if clip is not None:
            missing = [key for key in ("x", "y", "width", "height") if key not in clip]
            extra = sorted(set(clip) - {"x", "y", "width", "height"})
            if missing or extra:
                raise invalid(f"clip takes exactly x, y, width and height in CSS pixels; missing {missing}, unknown {extra}")
            for key in ("x", "y", "width", "height"):
                value = clip[key]
                if isinstance(value, bool) or not isinstance(value, int | float) or not math.isfinite(value) or (key in ("width", "height") and value <= 0):
                    raise invalid(f"clip {key} must be a number{' above 0' if key in ('width', 'height') else ''}, got {value!r}")
        return _params({"format": format, "quality": quality, "clip": None if clip is None else dict(clip), "full_page": full_page or None})

    async def record(
        self,
        path: str | os.PathLike[str],
        *,
        fps: int | None = None,
        max_width: int | None = None,
        max_height: int | None = None,
        recording_id: str | None = None,
        timeout: float | None = None,
    ) -> Recording:
        """Starts a silent native MP4 recording of this page into ``path``; ``Recording.stop`` ends it.

        ``fps`` (1 to 120) is a frame-rate ceiling. Pass your own UUID ``recording_id`` to
        hold the ID before the recording starts.
        """
        identifier = recording_id or new_operation_id()
        output: str = os.path.abspath(os.fspath(path))
        if not _RECORDING_ID.match(identifier):
            raise invalid(f"recording_id must be a UUID, got {identifier!r}")
        if fps is not None:
            _bounded_int(fps, "fps", 1, 120)
        for name, value in (("max_width", max_width), ("max_height", max_height)):
            if value is not None:
                _bounded_int(value, name, 1, 2_147_483_647)
        self._session.require_capability("nativeRecording")
        params = _params({"recordingId": identifier, "path": output, "fps": fps, "maxWidth": max_width, "maxHeight": max_height})
        try:
            record = decode(RecordingRecord, await self.invoke("recording.start", params, timeout=timeout))
        except EokaError as error:
            raise recording_failure(error, identifier, output) from error
        if record.state in (RecordingState.FAILED, RecordingState.CANCELLED):
            raise recording_failure(None, identifier, output, record)
        return Recording._create(self._session, identifier, record)

    async def set_viewport(self, width: int, height: int, device_scale_factor: float = 1.0, *, timeout: float | None = None) -> None:
        """Sets the CSS viewport size and device pixel ratio; ``reset_viewport`` undoes it.

        A 640x360 viewport at ``device_scale_factor=2`` captures a 1280x720 PNG.
        """
        _bounded_int(width, "width", 1, 10_000_000)
        _bounded_int(height, "height", 1, 10_000_000)
        scale = scale_factor(device_scale_factor)
        self._session.require_capability("viewportEmulation")
        await self.invoke("emulate", {"width": width, "height": height, "dpr": scale, "desktop": True}, timeout=timeout)

    async def reset_viewport(self, *, timeout: float | None = None) -> None:
        """Removes viewport emulation, restoring the window's own size and pixel ratio."""
        self._session.require_capability("viewportEmulation")
        await self.invoke("emulate", {"reset": True}, timeout=timeout)

    async def mouse_down(self, x: float, y: float, button: MouseButton = "left", *, timeout: float | None = None) -> None:
        """Presses a mouse button at viewport coordinates. Low-level and unverified; pair with ``mouse_up``."""
        await self.invoke("mouse.down", {"x": x, "y": y, "button": _choice(button, "button", _BUTTONS)}, timeout=timeout)

    async def mouse_move(self, x: float, y: float, *, timeout: float | None = None) -> None:
        """Moves the pointer to viewport coordinates. Low-level and unverified."""
        await self.invoke("mouse.move", {"x": x, "y": y}, timeout=timeout)

    async def mouse_up(self, x: float, y: float, button: MouseButton = "left", *, timeout: float | None = None) -> None:
        """Releases a mouse button at viewport coordinates. Low-level and unverified."""
        await self.invoke("mouse.up", {"x": x, "y": y, "button": _choice(button, "button", _BUTTONS)}, timeout=timeout)

    async def key_down(self, key: str, *, timeout: float | None = None) -> None:
        """Holds a key down. Low-level and unverified; pair with ``key_up``."""
        await self.invoke("key.down", {"key": key}, timeout=timeout)

    async def key_up(self, key: str, *, timeout: float | None = None) -> None:
        """Releases a held key. Low-level and unverified."""
        await self.invoke("key.up", {"key": key}, timeout=timeout)

    async def release_all_inputs(self, *, timeout: float | None = None) -> None:
        """Releases every key and button still held on this page."""
        await self.invoke("release_all_inputs", timeout=timeout)

    async def observe(
        self,
        *,
        cursor: str | None = None,
        role: str | None = None,
        name: str | None = None,
        max_controls: int | None = None,
        timeout: float | None = None,
    ) -> AgentObservation:
        """An agent's view of the page: its interactive controls with targets for ``step``, its text and tabs.

        ``role`` and ``name`` filter controls, ``max_controls`` (1 to 200, default 40) caps
        them and ``cursor`` continues from an earlier observation's ``next_cursor``.
        ``timeout`` is how long the server lets the page settle, in seconds (default 3, at
        most 60).
        """
        budget = DEFAULT_OBSERVE if timeout is None else seconds(timeout, "timeout", maximum=MAX_OBSERVE, minimum=0.05)
        if max_controls is not None:
            _bounded_int(max_controls, "max_controls", 1, 200)
        params = _params({"cursor": cursor, "role": role, "name": name, "max_controls": max_controls, "timeout_ms": millis(budget)})
        return decode(AgentObservation, await self.invoke("agent.observe", params, timeout=budget + SERVER_GRACE))

    async def step(
        self,
        action: AgentAction,
        *,
        expect: Expectation | None = None,
        mode: AgentMode | None = None,
        destination: Destination | None = None,
        action_timeout: float | None = None,
        max_controls: int | None = None,
        timeout: float | None = None,
        operation_id: str | None = None,
    ) -> AgentStepResult:
        """Runs one agent action and returns its result with a fresh observation.

        Targets are a control's ``target`` from ``observe``, a one-line locator or a
        ``Locator``. In ``"verify"`` mode (the default) clicks, typing and key presses need
        ``expect``; ``"explore"`` runs them and reports what it saw. ``timeout`` is when the
        server must answer, in seconds (default 10, at most 60); ``action_timeout`` bounds
        the action itself (at most 300). Cancelling the call asks the server to cancel the
        step. A failed action is reported in the result, not raised.
        """
        identifier = checked_operation_id(operation_id)
        try:
            wire, carried = agent_wire(action)
            if carried is not None and expect is not None:
                raise invalid("the step's expectation came both from expecting() and expect; pass it once")
            expectation = carried or expect
            if expectation is not None and not isinstance(expectation, Expectation):
                raise invalid(f"expect must be an Expectation, got {type(expectation).__name__}")
            budget = DEFAULT_STEP if timeout is None else seconds(timeout, "timeout", maximum=MAX_OBSERVE, minimum=0.05)
            if max_controls is not None:
                _bounded_int(max_controls, "max_controls", 1, 200)
            if mode is not None and mode not in ("verify", "explore"):
                raise invalid(f"mode must be 'verify' or 'explore', got {mode!r}")
            params = _params(
                {
                    "action": wire,
                    "operation_id": identifier,
                    "expect": None if expectation is None else expectation._wire(),
                    "mode": mode,
                    "destination": None if destination is None else _destination(destination),
                    "action_timeout_ms": None if action_timeout is None else millis(seconds(action_timeout, "action_timeout", maximum=MAX_STEP_ACTION)),
                    "max_controls": max_controls,
                    "timeout_ms": millis(budget),
                }
            )
            self._session.require_capability("durableActions")
            result = await self.invoke("agent.step", params, timeout=budget + SERVER_GRACE)
        except asyncio.CancelledError:
            self._session.cancel_abandoned(identifier)
            raise
        except (EokaError, ValueError) as error:
            raise operation_failure(error if isinstance(error, EokaError) else invalid(str(error)), identifier) from error
        return decode(AgentStepResult, result)

    async def save_script(
        self,
        *,
        name: str | None = None,
        from_step: int | None = None,
        inline_values: bool = False,
        allow_unstable: bool = False,
        timeout: float | None = None,
    ) -> ScriptSaveResult:
        """Turns the verified steps recorded in this browser session into eoka-runner YAML.

        Typed values become required params unless ``inline_values`` is set (then passwords
        are written literally). ``from_step`` is the first step to keep, numbered as
        ``show_script`` lists them; ``allow_unstable`` keeps steps without a replayable locator.
        """
        if from_step is not None:
            _bounded_int(from_step, "from_step", 1, 2**53 - 1)
        params = _params({"name": name, "from_step": from_step, "inline_values": inline_values or None, "allow_unstable": allow_unstable or None})
        return decode(ScriptSaveResult, await self.invoke("script.save", params, timeout=timeout))

    async def run_script(
        self, yaml: str, *, params: Mapping[str, str] | None = None, base_dir: str | os.PathLike[str] | None = None, timeout: float | None = None
    ) -> ScriptRunResult:
        """Replays script YAML in this browser session and returns once every step verified.

        ``params`` fill the script's required values. ``timeout`` bounds the whole replay in
        seconds (default 300, at most 3600). A step that does not verify raises
        ``ScriptRunError``, whose ``result`` names the failed step, the steps left and the
        page as it stands.
        """
        budget = DEFAULT_SCRIPT if timeout is None else seconds(timeout, "timeout", maximum=MAX_SCRIPT)
        request = _params(
            {
                "yaml": yaml,
                "params": None if params is None else dict(params),
                "base_dir": None if base_dir is None else os.path.abspath(os.fspath(base_dir)),
                "timeout_ms": millis(budget),
            }
        )
        result = decode(ScriptRunResult, await self.invoke("script.run", request, timeout=budget + SERVER_GRACE))
        if result.status != StepStatus.VERIFIED_COMPLETE:
            raise ScriptRunError(result)
        return result

    async def show_script(self, *, timeout: float | None = None) -> ScriptTrace:
        """The verified steps recorded in this browser session so far."""
        return decode(ScriptTrace, await self.invoke("script.show", timeout=timeout))

    async def clear_script(self, *, timeout: float | None = None) -> int:
        """Forgets the recorded steps and returns how many there were."""
        return int((await self.invoke("script.clear", timeout=timeout))["cleared"])

    async def start_live_view(self, *, control: bool = False, timeout: float | None = None) -> LiveView:
        """Starts a live view of this page on 127.0.0.1 and returns its URL.

        Calling it again returns the running view with ``control`` applied. Input from the
        view reaches the page as trusted native events.
        """
        return decode(LiveView, await self.invoke("live.start", {"control": control}, timeout=timeout))

    async def handoff(self, reason: str, *, timeout: float | None = None) -> LiveView:
        """Asks a person to take over this page, for an MFA code, a login or a captcha.

        Returns the live view whose URL to give them; they get control until they press
        Hand back. Wait with ``wait_for_handback`` before acting on the page again.
        """
        return decode(LiveView, await self.invoke("live.handoff", {"reason": reason}, timeout=timeout))

    async def wait_for_handback(self, *, timeout: float | None = None) -> LiveView:
        """Waits up to ``timeout`` seconds (default 30, at most 600) for the person to hand back.

        Running out of time is not an error: ``handoff.state`` is still ``WITH_HUMAN``.
        """
        budget = DEFAULT_HANDBACK if timeout is None else seconds(timeout, "timeout", maximum=MAX_HANDBACK)
        result = await self.invoke("live.wait", {"timeout_ms": max(1, millis(budget))}, timeout=budget + SERVER_GRACE)
        return decode(LiveView, result)

    async def stop_live_view(self, *, timeout: float | None = None) -> Handoff | None:
        """Stops the live view, disconnects its viewers and cancels an open handoff.

        Returns the handoff as it ended, if there was one.
        """
        result = await self.invoke("live.stop", timeout=timeout)
        handoff = result.get("handoff")
        return None if handoff is None else decode(Handoff, handoff)

    async def close(self, *, timeout: float | None = None) -> None:
        """Closes this tab.

        When the tab closed but held input could not be released it raises
        ``Code.CLEANUP_FAILED``; treat the tab as closed then.
        """
        result = await self._session.call("browser.close_tab", {"pageId": self._id}, timeout=None if timeout is None else seconds(timeout, "timeout"))
        problem = fields_of(result).get("cleanupError")
        if problem:
            raise coded(Code.CLEANUP_FAILED, f"the tab closed but input cleanup failed: {problem}", request_state=RequestState.ACKNOWLEDGED)


def _class_for(code: str) -> ErrorClass:
    try:
        return Code(code).error_class
    except ValueError:
        return ErrorClass.OPERATION


def _mode(mode: InputMode | None, human: bool) -> InputMode | None:
    if mode is not None:
        try:
            return InputMode(mode)
        except ValueError as error:
            raise invalid(f"mode must be one of {', '.join(item.value for item in InputMode)}, got {mode!r}") from error
    return InputMode.HUMAN if human else None
