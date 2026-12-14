# Generated from the async API by clients/python/scripts/generate_sync.py. Do not edit.
"""The blocking eoka API: the same classes and methods as ``eoka``, without ``await``.

``launch`` and ``connect`` start a private event loop on a background thread that every
call on that browser runs on, so this API works in scripts, notebooks and threads alike::

    from eoka import expect_url_contains, label, role
    from eoka.sync import launch

    with launch() as browser:
        page = browser.new_page("https://example.com/login")
        page.fill(label("Email"), "ada@example.com")
        page.click(role("button", name="Sign in"), expect=expect_url_contains("/dashboard"))

Locators, expectations, actions, records and errors are the ones ``eoka`` exports.
Interrupting a call (Ctrl-C) cancels it, and an action in flight is cancelled on the server.
"""

from __future__ import annotations

import os
from collections.abc import Mapping, Sequence
from datetime import datetime
from types import TracebackType
from typing import Any, Literal, Self

from . import (
    Action,
    AgentAction,
    AgentMode,
    AgentObservation,
    AgentStepResult,
    Artifact,
    AutoSolveCloudflare,
    BoundedFetchResponse,
    BrowserSessionInfo,
    BrowserState,
    CaptchaInjection,
    Destination,
    Expectation,
    FetchResponse,
    FrameInfo,
    Handoff,
    InputMode,
    LiveView,
    Locator,
    MouseButton,
    OperationRecord,
    Receipt,
    RecordingRecord,
    ScreenshotFormat,
    ScriptRunResult,
    ScriptSaveResult,
    ScriptTrace,
    ServerInfo,
    ShadowClick,
    TabInfo,
    TurnstileResult,
    _browser,
    _page,
    _recording,
    ops,
)
from ._runner import Runner
from ._timing import DEFAULT_CALL_TIMEOUT
from .ops import PageExtract, PageRead

__all__ = ["Browser", "Page", "Recording", "connect", "launch"]


class Recording:
    """A native page recording, addressed by ID. Get one from ``page.record`` or ``browser.recording``."""

    _inner: _recording.Recording
    _runner: Runner

    def __init__(self, *args: object, **kwargs: object) -> None:
        """Not for applications: get a recording from ``page.record`` or ``browser.recording``."""
        raise TypeError("get a Recording from page.record() or browser.recording()")

    @classmethod
    def _wrap(cls, inner: _recording.Recording, runner: Runner) -> Recording:
        wrapper = cls.__new__(cls)
        wrapper._inner = inner
        wrapper._runner = runner
        return wrapper

    @property
    def id(self) -> str:
        """The recording's ID, for ``browser.recording`` after a restart of your code."""
        return self._inner.id

    @property
    def record(self) -> RecordingRecord | None:
        """The latest record this handle has seen."""
        return self._inner.record

    def __repr__(self) -> str:
        """The recording's ID."""
        return repr(self._inner)

    def status(self, *, timeout: float | None = None) -> RecordingRecord:
        """Reads the recording's current record."""
        return self._runner.run(self._inner.status(timeout=timeout))

    def stop(self, *, timeout: float | None = None) -> Artifact:
        """Stops the recording, waits for the MP4 to be published and returns it.

        A recording that failed raises an ``EokaError`` with the recording's class and code;
        its ``data`` holds the terminal record and any retained partial file.
        """
        return self._runner.run(self._inner.stop(timeout=timeout))

    def cancel(self, *, timeout: float | None = None) -> RecordingRecord:
        """Stops the recording without publishing it and returns its record."""
        return self._runner.run(self._inner.cancel(timeout=timeout))


class Page:
    """One browser tab. Actions are verified: each returns a ``Receipt`` only once its result is proven.

    A result is proven by the action's own check (``fill`` reads the value back, ``goto``
    waits for the document) or by the ``expect`` that ``click``, ``type``, ``press_key``,
    ``submit``, ``drag`` and ``double_click`` require. Get pages from ``Browser.new_page``,
    ``Browser.pages`` or ``Browser.page``; a handle does not own its tab, so ``close``
    (or ``with``) closes it explicitly.
    """

    _inner: _page.Page
    _runner: Runner
    _operations: ops.SyncOperations

    def __init__(self, *args: object, **kwargs: object) -> None:
        """Not for applications: get pages from ``browser.new_page``, ``browser.page`` or ``browser.pages``."""
        raise TypeError("get a Page from browser.new_page(), browser.page() or browser.pages()")

    @classmethod
    def _wrap(cls, inner: _page.Page, runner: Runner) -> Page:
        wrapper = cls.__new__(cls)
        wrapper._inner = inner
        wrapper._runner = runner
        wrapper._operations = ops.SyncOperations(wrapper)
        return wrapper

    @property
    def id(self) -> str:
        """The tab's target ID."""
        return self._inner.id

    @property
    def ops(self) -> ops.SyncOperations:
        """Every eoka CLI operation bound to this page, generated from the operation catalog.

        For example ``page.ops.console()`` or ``page.ops.cookies()``. Inputs and
        results are wire-shaped; catalog actions return their record without verifying it.
        """
        return self._operations

    def __repr__(self) -> str:
        """The page's ID."""
        return repr(self._inner)

    def __enter__(self) -> Self:
        """Returns the page; leaving the block closes the tab."""
        return self

    def __exit__(self, kind: type[BaseException] | None, error: BaseException | None, traceback: TracebackType | None) -> None:
        """Closes the tab."""
        self.close()

    def supports(self, method: str) -> bool:
        """Whether the connected eoka-server offers this protocol method."""
        return self._inner.supports(method)

    def has_capability(self, name: str) -> bool:
        """Whether the connected eoka-server offers this capability, such as ``nativeRecording``."""
        return self._inner.has_capability(name)

    def invoke(self, method: str, params: Mapping[str, Any] | None = None, *, timeout: float | None = None) -> Any:
        """Calls any page-scoped protocol method by name, adding this page's ID, and returns its raw JSON result.

        ``timeout`` bounds the wait for the reply in seconds (default 120, extended by any
        server-side wait the call requests). Prefer the typed methods and ``page.ops``.
        """
        return self._runner.run(self._inner.invoke(method, params, timeout=timeout))

    def do(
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
        return self._runner.run(
            self._inner.do(
                action,
                expect=expect,
                timeout=timeout,
                missing_target=missing_target,
                destination=destination,
                wait_for_target=wait_for_target,
                operation_id=operation_id,
            )
        )

    def perform(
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
        return self._runner.run(
            self._inner.perform(
                action,
                expect=expect,
                timeout=timeout,
                missing_target=missing_target,
                destination=destination,
                wait_for_target=wait_for_target,
                operation_id=operation_id,
            )
        )

    def goto(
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
        return self._runner.run(self._inner.goto(url, referrer=referrer, headers=headers, expect=expect, timeout=timeout, operation_id=operation_id))

    def click(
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
        return self._runner.run(
            self._inner.click(
                target,
                expect=expect,
                human=human,
                timeout=timeout,
                missing_target=missing_target,
                destination=destination,
                wait_for_target=wait_for_target,
                operation_id=operation_id,
            )
        )

    def double_click(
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
        return self._runner.run(
            self._inner.double_click(
                target,
                expect=expect,
                human=human,
                timeout=timeout,
                missing_target=missing_target,
                destination=destination,
                wait_for_target=wait_for_target,
                operation_id=operation_id,
            )
        )

    def hover(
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
        return self._runner.run(
            self._inner.hover(
                target, human=human, expect=expect, timeout=timeout, missing_target=missing_target, wait_for_target=wait_for_target, operation_id=operation_id
            )
        )

    def fill(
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
        return self._runner.run(
            self._inner.fill(
                target,
                value,
                mode=mode,
                human=human,
                expect=expect,
                timeout=timeout,
                missing_target=missing_target,
                wait_for_target=wait_for_target,
                operation_id=operation_id,
            )
        )

    def type(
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
        return self._runner.run(
            self._inner.type(
                target,
                text,
                expect=expect,
                mode=mode,
                human=human,
                timeout=timeout,
                missing_target=missing_target,
                wait_for_target=wait_for_target,
                operation_id=operation_id,
            )
        )

    def select(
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
        return self._runner.run(
            self._inner.select(
                target, *values, expect=expect, timeout=timeout, missing_target=missing_target, wait_for_target=wait_for_target, operation_id=operation_id
            )
        )

    def upload(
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
        return self._runner.run(
            self._inner.upload(
                target, *files, expect=expect, timeout=timeout, missing_target=missing_target, wait_for_target=wait_for_target, operation_id=operation_id
            )
        )

    def press_key(
        self, key: str, *, expect: Expectation, timeout: float | None = None, destination: Destination | None = None, operation_id: str | None = None
    ) -> Receipt:
        """Presses one key, such as ``"Enter"`` or ``"Control+A"``, on the focused element; ``expect`` is required."""
        return self._runner.run(self._inner.press_key(key, expect=expect, timeout=timeout, destination=destination, operation_id=operation_id))

    def submit(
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
        return self._runner.run(
            self._inner.submit(
                target,
                expect=expect,
                timeout=timeout,
                missing_target=missing_target,
                destination=destination,
                wait_for_target=wait_for_target,
                operation_id=operation_id,
            )
        )

    def drag(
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
        return self._runner.run(
            self._inner.drag(
                target, dx, dy, expect=expect, timeout=timeout, missing_target=missing_target, wait_for_target=wait_for_target, operation_id=operation_id
            )
        )

    def focus(self, target: Locator | str, *, timeout: float | None = None, missing_target: float | None = None, operation_id: str | None = None) -> Receipt:
        """Focuses ``target`` and checks it has focus."""
        return self._runner.run(self._inner.focus(target, timeout=timeout, missing_target=missing_target, operation_id=operation_id))

    def scroll_into_view(
        self, target: Locator | str, *, timeout: float | None = None, missing_target: float | None = None, operation_id: str | None = None
    ) -> Receipt:
        """Scrolls ``target`` into the viewport and checks it is there."""
        return self._runner.run(self._inner.scroll_into_view(target, timeout=timeout, missing_target=missing_target, operation_id=operation_id))

    def back(self, *, expect: Expectation | None = None, timeout: float | None = None, operation_id: str | None = None) -> Receipt:
        """Goes back one history entry and waits for the document."""
        return self._runner.run(self._inner.back(expect=expect, timeout=timeout, operation_id=operation_id))

    def forward(self, *, expect: Expectation | None = None, timeout: float | None = None, operation_id: str | None = None) -> Receipt:
        """Goes forward one history entry and waits for the document."""
        return self._runner.run(self._inner.forward(expect=expect, timeout=timeout, operation_id=operation_id))

    def reload(self, *, expect: Expectation | None = None, timeout: float | None = None, operation_id: str | None = None) -> Receipt:
        """Reloads the page and waits for the new document."""
        return self._runner.run(self._inner.reload(expect=expect, timeout=timeout, operation_id=operation_id))

    def text(self, *, timeout: float | None = None) -> str:
        """The visible text of the page."""
        return self._runner.run(self._inner.text(timeout=timeout))

    def read(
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
        return self._runner.run(self._inner.read(selector=selector, full=full, links=links, images=images, max_chars=max_chars, offset=offset, timeout=timeout))

    def extract(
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
        return self._runner.run(
            self._inner.extract(schema=schema, selector=selector, full=full, images=images, max_groups=max_groups, max_rows=max_rows, timeout=timeout)
        )

    def content(self, *, timeout: float | None = None) -> str:
        """The page's serialized HTML."""
        return self._runner.run(self._inner.content(timeout=timeout))

    def title(self, *, timeout: float | None = None) -> str:
        """The document title."""
        return self._runner.run(self._inner.title(timeout=timeout))

    def url(self, *, timeout: float | None = None) -> str:
        """The current URL."""
        return self._runner.run(self._inner.url(timeout=timeout))

    def get_text(self, selector: str, *, timeout: float | None = None) -> str:
        """The text of the first element matching a CSS selector."""
        return self._runner.run(self._inner.get_text(selector, timeout=timeout))

    def get_attribute(self, selector: str, name: str, *, timeout: float | None = None) -> str | None:
        """An attribute of the first element matching a CSS selector, or None when it is absent."""
        return self._runner.run(self._inner.get_attribute(selector, name, timeout=timeout))

    def exists(self, selector: str, *, timeout: float | None = None) -> bool:
        """Whether a CSS selector matches any element."""
        return self._runner.run(self._inner.exists(selector, timeout=timeout))

    def wait_until(self, expect: Expectation, *, timeout: float | None = None) -> None:
        """Waits until ``expect`` holds, such as ``expect_text(text("Total"), "42")``.

        ``timeout`` is how long the server waits, in seconds (default 30); the SDK waits
        10 s longer for its answer.
        """
        self._runner.run(self._inner.wait_until(expect, timeout=timeout))

    def wait_for_visible(self, target: Locator | str, *, timeout: float | None = None) -> None:
        """Waits until ``target`` matches a visible element; ``wait_until(expect_visible(target))``."""
        self._runner.run(self._inner.wait_for_visible(target, timeout=timeout))

    def wait_for(self, selector: str, *, timeout: float | None = None) -> None:
        """Waits until a CSS selector matches an element."""
        self._runner.run(self._inner.wait_for(selector, timeout=timeout))

    def wait_for_text(self, text: str, *, timeout: float | None = None) -> None:
        """Waits until the page shows ``text``."""
        self._runner.run(self._inner.wait_for_text(text, timeout=timeout))

    def evaluate(self, function: str, *args: Any, timeout: float | None = None) -> Any:
        """Calls a JavaScript function, given as source such as ``"(a, b) => a + b"``, with JSON ``args`` and returns its JSON result.

        Promises are awaited. Arguments and result are each at most 1 MiB of JSON.
        """
        return self._runner.run(self._inner.evaluate(function, *args, timeout=timeout))

    def evaluate_raw(self, script: str, *, timeout: float | None = None) -> Any:
        """Evaluates a script (an expression or statements, not a function) and returns its JSON result."""
        return self._runner.run(self._inner.evaluate_raw(script, timeout=timeout))

    def execute(self, function: str, *args: Any, timeout: float | None = None) -> None:
        """Calls a JavaScript function, given as source, for its side effects and discards the result."""
        self._runner.run(self._inner.execute(function, *args, timeout=timeout))

    def execute_raw(self, script: str, *, timeout: float | None = None) -> None:
        """Evaluates a script for its side effects."""
        self._runner.run(self._inner.execute_raw(script, timeout=timeout))

    def frames(self, *, timeout: float | None = None) -> list[FrameInfo]:
        """Every frame of the page, cross-origin iframes included."""
        return self._runner.run(self._inner.frames(timeout=timeout))

    def click_shadow(self, selector: str, *, frame_id: str | None = None, timeout: float | None = None) -> ShadowClick:
        """Clicks the first match of a CSS selector searched through every shadow root, closed ones included.

        It is a primitive: nothing verifies the click's effect. ``timeout`` is how long the
        server looks for the element, in seconds (default 10).
        """
        return self._runner.run(self._inner.click_shadow(selector, frame_id=frame_id, timeout=timeout))

    def solve_turnstile(self, *, timeout: float | None = None) -> TurnstileResult:
        """Clicks a Cloudflare Turnstile checkbox until the page leaves the challenge.

        A page without a challenge returns zero clicks. ``timeout`` is how long it tries, in
        seconds (default 30, at most 120). Best effort; not a general CAPTCHA solver.
        """
        return self._runner.run(self._inner.solve_turnstile(timeout=timeout))

    def solve_captcha(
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
        return self._runner.run(
            self._inner.solve_captcha(
                api_key=api_key,
                website_url=website_url,
                website_key=website_key,
                enterprise_payload=enterprise_payload,
                api_domain=api_domain,
                callback=callback,
                timeout=timeout,
            )
        )

    def capture_state(self, *, timeout: float | None = None) -> BrowserState:
        """Captures the browser session (cookies, HttpOnly too, storage, user agent and URL) for ``restore_state``.

        The state is plain JSON holding authentication material: store it owner-only.
        """
        return self._runner.run(self._inner.capture_state(timeout=timeout))

    def restore_state(self, state: BrowserState, *, timeout: float | None = None) -> None:
        """Restores a session captured by ``capture_state``."""
        self._runner.run(self._inner.restore_state(state, timeout=timeout))

    def fetch(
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
        return self._runner.run(self._inner.fetch(url, method=method, headers=headers, body=body, redirect=redirect, timeout=timeout))

    def fetch_bounded(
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
        return self._runner.run(self._inner.fetch_bounded(url, max_bytes, method=method, headers=headers, body=body, redirect=redirect, timeout=timeout))

    def screenshot(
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
        return self._runner.run(self._inner.screenshot(format=format, quality=quality, clip=clip, full_page=full_page, timeout=timeout))

    def screenshot_to_file(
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
        return self._runner.run(self._inner.screenshot_to_file(path, format=format, quality=quality, clip=clip, full_page=full_page, timeout=timeout))

    def record(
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
        return Recording._wrap(
            self._runner.run(self._inner.record(path, fps=fps, max_width=max_width, max_height=max_height, recording_id=recording_id, timeout=timeout)),
            self._runner,
        )

    def set_viewport(self, width: int, height: int, device_scale_factor: float = 1.0, *, timeout: float | None = None) -> None:
        """Sets the CSS viewport size and device pixel ratio; ``reset_viewport`` undoes it.

        A 640x360 viewport at ``device_scale_factor=2`` captures a 1280x720 PNG.
        """
        self._runner.run(self._inner.set_viewport(width, height, device_scale_factor, timeout=timeout))

    def reset_viewport(self, *, timeout: float | None = None) -> None:
        """Removes viewport emulation, restoring the window's own size and pixel ratio."""
        self._runner.run(self._inner.reset_viewport(timeout=timeout))

    def mouse_down(self, x: float, y: float, button: MouseButton = "left", *, timeout: float | None = None) -> None:
        """Presses a mouse button at viewport coordinates. Low-level and unverified; pair with ``mouse_up``."""
        self._runner.run(self._inner.mouse_down(x, y, button, timeout=timeout))

    def mouse_move(self, x: float, y: float, *, timeout: float | None = None) -> None:
        """Moves the pointer to viewport coordinates. Low-level and unverified."""
        self._runner.run(self._inner.mouse_move(x, y, timeout=timeout))

    def mouse_up(self, x: float, y: float, button: MouseButton = "left", *, timeout: float | None = None) -> None:
        """Releases a mouse button at viewport coordinates. Low-level and unverified."""
        self._runner.run(self._inner.mouse_up(x, y, button, timeout=timeout))

    def key_down(self, key: str, *, timeout: float | None = None) -> None:
        """Holds a key down. Low-level and unverified; pair with ``key_up``."""
        self._runner.run(self._inner.key_down(key, timeout=timeout))

    def key_up(self, key: str, *, timeout: float | None = None) -> None:
        """Releases a held key. Low-level and unverified."""
        self._runner.run(self._inner.key_up(key, timeout=timeout))

    def release_all_inputs(self, *, timeout: float | None = None) -> None:
        """Releases every key and button still held on this page."""
        self._runner.run(self._inner.release_all_inputs(timeout=timeout))

    def observe(
        self, *, cursor: str | None = None, role: str | None = None, name: str | None = None, max_controls: int | None = None, timeout: float | None = None
    ) -> AgentObservation:
        """An agent's view of the page: its interactive controls with targets for ``step``, its text and tabs.

        ``role`` and ``name`` filter controls, ``max_controls`` (1 to 200, default 40) caps
        them and ``cursor`` continues from an earlier observation's ``next_cursor``.
        ``timeout`` is how long the server lets the page settle, in seconds (default 3, at
        most 60).
        """
        return self._runner.run(self._inner.observe(cursor=cursor, role=role, name=name, max_controls=max_controls, timeout=timeout))

    def step(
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
        return self._runner.run(
            self._inner.step(
                action,
                expect=expect,
                mode=mode,
                destination=destination,
                action_timeout=action_timeout,
                max_controls=max_controls,
                timeout=timeout,
                operation_id=operation_id,
            )
        )

    def save_script(
        self, *, name: str | None = None, from_step: int | None = None, inline_values: bool = False, allow_unstable: bool = False, timeout: float | None = None
    ) -> ScriptSaveResult:
        """Turns the verified steps recorded in this browser session into eoka-runner YAML.

        Typed values become required params unless ``inline_values`` is set (then passwords
        are written literally). ``from_step`` is the first step to keep, numbered as
        ``show_script`` lists them; ``allow_unstable`` keeps steps without a replayable locator.
        """
        return self._runner.run(
            self._inner.save_script(name=name, from_step=from_step, inline_values=inline_values, allow_unstable=allow_unstable, timeout=timeout)
        )

    def run_script(
        self, yaml: str, *, params: Mapping[str, str] | None = None, base_dir: str | os.PathLike[str] | None = None, timeout: float | None = None
    ) -> ScriptRunResult:
        """Replays script YAML in this browser session and returns once every step verified.

        ``params`` fill the script's required values. ``timeout`` bounds the whole replay in
        seconds (default 300, at most 3600). A step that does not verify raises
        ``ScriptRunError``, whose ``result`` names the failed step, the steps left and the
        page as it stands.
        """
        return self._runner.run(self._inner.run_script(yaml, params=params, base_dir=base_dir, timeout=timeout))

    def show_script(self, *, timeout: float | None = None) -> ScriptTrace:
        """The verified steps recorded in this browser session so far."""
        return self._runner.run(self._inner.show_script(timeout=timeout))

    def clear_script(self, *, timeout: float | None = None) -> int:
        """Forgets the recorded steps and returns how many there were."""
        return self._runner.run(self._inner.clear_script(timeout=timeout))

    def start_live_view(self, *, control: bool = False, timeout: float | None = None) -> LiveView:
        """Starts a live view of this page on 127.0.0.1 and returns its URL.

        Calling it again returns the running view with ``control`` applied. Input from the
        view reaches the page as trusted native events.
        """
        return self._runner.run(self._inner.start_live_view(control=control, timeout=timeout))

    def handoff(self, reason: str, *, timeout: float | None = None) -> LiveView:
        """Asks a person to take over this page, for an MFA code, a login or a captcha.

        Returns the live view whose URL to give them; they get control until they press
        Hand back. Wait with ``wait_for_handback`` before acting on the page again.
        """
        return self._runner.run(self._inner.handoff(reason, timeout=timeout))

    def wait_for_handback(self, *, timeout: float | None = None) -> LiveView:
        """Waits up to ``timeout`` seconds (default 30, at most 600) for the person to hand back.

        Running out of time is not an error: ``handoff.state`` is still ``WITH_HUMAN``.
        """
        return self._runner.run(self._inner.wait_for_handback(timeout=timeout))

    def stop_live_view(self, *, timeout: float | None = None) -> Handoff | None:
        """Stops the live view, disconnects its viewers and cancels an open handoff.

        Returns the handoff as it ended, if there was one.
        """
        return self._runner.run(self._inner.stop_live_view(timeout=timeout))

    def close(self, *, timeout: float | None = None) -> None:
        """Closes this tab.

        When the tab closed but held input could not be released it raises
        ``Code.CLEANUP_FAILED``; treat the tab as closed then.
        """
        self._runner.run(self._inner.close(timeout=timeout))


class Browser:
    """A running eoka-server session driving one Chrome.

    Start one with ``eoka.launch`` or ``eoka.connect`` and end it with ``close`` (or
    ``with``). A session is bound to the event loop that started it. ``close`` stops
    eoka-server, and Chrome too when eoka launched it; a connected Chrome keeps running.
    """

    _inner: _browser.Browser
    _runner: Runner
    _closed_with: tuple[BaseException, ...] | None

    def __init__(self, *args: object, **kwargs: object) -> None:
        """Not for applications: start a browser with ``eoka.launch`` or ``eoka.connect``."""
        raise TypeError("start a Browser with eoka.launch() or eoka.connect()")

    @classmethod
    def _wrap(cls, inner: _browser.Browser, runner: Runner) -> Browser:
        wrapper = cls.__new__(cls)
        wrapper._inner = inner
        wrapper._runner = runner
        wrapper._closed_with = None
        return wrapper

    def close(self) -> None:
        """Ends the session: stops eoka-server, and Chrome too when eoka launched it.

        Shutdown has a 45 s grace, after which eoka-server and its process group are
        killed. It runs to completion even if this call is cancelled, and every call shares
        it, so a later ``close`` waits for the same shutdown and reports its result. A
        failed shutdown raises ``Code.CLEANUP_FAILED`` or ``Code.CLEANUP_UNCERTAIN``.
        """
        if self._closed_with is not None:
            if self._closed_with:
                raise self._closed_with[0]
            return
        try:
            self._runner.run(self._inner.close())
        except BaseException as error:
            self._closed_with = (error,)
            raise
        else:
            self._closed_with = ()
        finally:
            self._runner.stop()

    @property
    def server_info(self) -> ServerInfo:
        """What eoka-server reported at startup: versions, methods, capabilities and limits."""
        return self._inner.server_info

    @property
    def session_info(self) -> BrowserSessionInfo:
        """Who owns Chrome (``OWNED`` when eoka launched it) and Chrome's version."""
        return self._inner.session_info

    @property
    def closed(self) -> bool:
        """Whether the session has ended, by ``close`` or because eoka-server went away."""
        return self._inner.closed

    def __repr__(self) -> str:
        """The browser's ownership and version."""
        return repr(self._inner)

    def __enter__(self) -> Self:
        """Returns the browser; leaving the block closes it."""
        return self

    def __exit__(self, kind: type[BaseException] | None, error: BaseException | None, traceback: TracebackType | None) -> None:
        """Closes the browser."""
        self.close()

    def new_page(
        self,
        url: str | None = None,
        *,
        referrer: str | None = None,
        headers: Mapping[str, str] | None = None,
        expect: Expectation | None = None,
        timeout: float | None = None,
    ) -> Page:
        """Opens a tab and, with ``url``, navigates it like ``Page.goto``.

        When the navigation fails the tab is closed and the navigation error raised. If the
        call is cancelled while the tab is being created, the late tab is closed in the
        background and ``close`` reports any failure to close it.
        """
        return Page._wrap(self._runner.run(self._inner.new_page(url, referrer=referrer, headers=headers, expect=expect, timeout=timeout)), self._runner)

    def page(self, page_id: str) -> Page:
        """A handle on an existing tab by ID, such as one from ``tabs``. Nothing is sent until you use it."""
        return Page._wrap(self._inner.page(page_id), self._runner)

    def tabs(self, *, timeout: float | None = None) -> list[TabInfo]:
        """The open tabs."""
        return self._runner.run(self._inner.tabs(timeout=timeout))

    def pages(self, *, timeout: float | None = None) -> list[Page]:
        """A ``Page`` for every open tab."""
        return [Page._wrap(item, self._runner) for item in self._runner.run(self._inner.pages(timeout=timeout))]

    def close_tab(self, page_id: str, *, timeout: float | None = None) -> None:
        """Closes a tab by ID; ``Page.close`` does the same for a handle."""
        self._runner.run(self._inner.close_tab(page_id, timeout=timeout))

    def recording(self, recording_id: str) -> Recording:
        """A handle on a recording by ID, to read, stop or cancel it."""
        return Recording._wrap(self._inner.recording(recording_id), self._runner)

    def operation(self, operation_id: str, *, timeout: float | None = None) -> OperationRecord:
        """The current record of an operation, to recover an action after a lost reply."""
        return self._runner.run(self._inner.operation(operation_id, timeout=timeout))

    def wait_operation(self, operation_id: str, *, timeout: float | None = None) -> OperationRecord:
        """Waits until an operation is no longer running and returns its record.

        ``timeout`` is how long the server waits, in seconds (default 30, at most a day);
        a record that is still running comes back with ``state`` ``RUNNING``.
        """
        return self._runner.run(self._inner.wait_operation(operation_id, timeout=timeout))

    def cancel_operation(self, operation_id: str, *, timeout: float | None = None) -> OperationRecord:
        """Asks the server to stop a running operation and returns its record, which may still be running."""
        return self._runner.run(self._inner.cancel_operation(operation_id, timeout=timeout))

    def operations(self, *, limit: int | None = None, before: datetime | None = None, timeout: float | None = None) -> list[OperationRecord]:
        """The operations the server remembers, newest first.

        ``limit`` caps the list; ``before`` lists only operations started earlier, so pass
        the last record's ``started_at`` to page back.
        """
        return self._runner.run(self._inner.operations(limit=limit, before=before, timeout=timeout))


def launch(
    *,
    headless: bool = True,
    executable_path: str | os.PathLike[str] | None = None,
    user_data_dir: str | os.PathLike[str] | None = None,
    runtime_dir: str | os.PathLike[str] | None = None,
    sandbox: bool = True,
    proxy: str | None = None,
    user_agent: str | None = None,
    timezone: str | None = None,
    viewport: tuple[int, int] | None = None,
    device_scale_factor: float | None = None,
    extra_args: Sequence[str] = (),
    auto_solve_cloudflare: bool | AutoSolveCloudflare = False,
    server_path: str | os.PathLike[str] | None = None,
    auto_download: bool = True,
    default_timeout: float | None = DEFAULT_CALL_TIMEOUT,
) -> Browser:
    """Starts eoka-server and a new Chrome; use it with ``with`` or call ``close``.

    ``executable_path`` picks Chrome (default ``EOKA_CHROME_PATH``, else eoka-server finds
    an installed Chrome). ``user_data_dir`` keeps a durable, caller-owned profile and
    ``runtime_dir`` holds temporary files; paths must be absolute. ``sandbox=False`` only
    where the container cannot provide one. ``proxy`` is ``socks5://`` or ``http://``,
    credentials included; they never appear in errors. ``viewport`` is ``(width, height)``
    in CSS pixels. eoka-server comes from ``server_path``, ``EOKA_SERVER_BIN``, ``PATH``
    (version-checked), or a SHA-256-verified download of the pinned release unless
    ``auto_download=False``. ``default_timeout`` bounds calls that take no ``timeout``, in
    seconds (None turns it off). Invalid options raise ``Code.INVALID_PARAMS`` before
    anything starts.
    """
    runner = Runner()
    try:
        return Browser._wrap(
            runner.run(
                _browser.launch(
                    headless=headless,
                    executable_path=executable_path,
                    user_data_dir=user_data_dir,
                    runtime_dir=runtime_dir,
                    sandbox=sandbox,
                    proxy=proxy,
                    user_agent=user_agent,
                    timezone=timezone,
                    viewport=viewport,
                    device_scale_factor=device_scale_factor,
                    extra_args=extra_args,
                    auto_solve_cloudflare=auto_solve_cloudflare,
                    server_path=server_path,
                    auto_download=auto_download,
                    default_timeout=default_timeout,
                )._start()
            ),
            runner,
        )
    except BaseException:
        runner.stop()
        raise


def connect(
    ws_endpoint: str,
    *,
    auto_solve_cloudflare: bool | AutoSolveCloudflare = False,
    server_path: str | os.PathLike[str] | None = None,
    auto_download: bool = True,
    default_timeout: float | None = DEFAULT_CALL_TIMEOUT,
) -> Browser:
    """Starts eoka-server attached to a running Chrome; use it with ``with`` or call ``close``.

    ``ws_endpoint`` is the browser's ``ws://host:port/devtools/browser/<id>`` DevTools
    endpoint. ``close`` disconnects and leaves that Chrome and its tabs running; existing
    tabs are reachable through ``tabs`` and ``page``.
    """
    runner = Runner()
    try:
        return Browser._wrap(
            runner.run(
                _browser.connect(
                    ws_endpoint,
                    auto_solve_cloudflare=auto_solve_cloudflare,
                    server_path=server_path,
                    auto_download=auto_download,
                    default_timeout=default_timeout,
                )._start()
            ),
            runner,
        )
    except BaseException:
        runner.stop()
        raise
