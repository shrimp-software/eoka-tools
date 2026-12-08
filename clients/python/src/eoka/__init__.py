"""Drive a real Chrome through eoka-server, the eoka sidecar, with verified actions.

``launch`` starts eoka-server and Chrome; ``connect`` attaches to a Chrome that is already
running. Pages run verified actions: each returns a ``Receipt`` only once its result is
proven, by the action's own check (``fill``, ``goto``, ``focus``) or by the expectation
that ``click``, ``type``, ``press_key``, ``submit`` and ``drag`` require::

    import asyncio
    import eoka
    from eoka import expect_url_contains, label, role

    async def main() -> None:
        async with eoka.launch() as browser:
            page = await browser.new_page("https://example.com/login")
            await page.fill(label("Email"), "ada@example.com")
            await page.click(role("button", name="Sign in"), expect=expect_url_contains("/dashboard"))

    asyncio.run(main())

This module is the asyncio API; ``eoka.sync`` has the same API without ``await``.
Failures raise ``EokaError`` (``OperationError`` for actions): match ``err.code`` against
``Code`` members, and when ``OperationError.uncertain`` is true recover the outcome with
``browser.wait_operation`` before repeating anything.
"""

from . import ops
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
)
from ._browser import AutoSolveCloudflare, Browser, BrowserStart, connect, launch
from ._codes import Code, ErrorClass
from ._errors import EokaError, OperationError, PageBlocker, RequestState, ScriptRunError, is_eoka_error
from ._expectations import (
    Expectation,
    expect_all,
    expect_checked,
    expect_document_ready,
    expect_download_started,
    expect_enabled,
    expect_focused,
    expect_hidden,
    expect_selected,
    expect_text,
    expect_text_contains,
    expect_url,
    expect_url_contains,
    expect_value,
    expect_visible,
)
from ._locators import Locator, LocatorKind, by_id, css, label, parse_locator, placeholder, role, text
from ._page import AgentMode, MouseButton, Page, ScreenshotFormat
from ._recording import Recording
from ._records import (
    AgentControl,
    AgentFrame,
    AgentObservation,
    AgentPage,
    AgentStepResult,
    AgentTab,
    Artifact,
    BoundedFetchResponse,
    BrowserOwnership,
    BrowserSessionInfo,
    BrowserState,
    CaptchaInjection,
    CookiePartitionKey,
    DispatchState,
    ErrorDetail,
    FetchResponse,
    FrameInfo,
    Handoff,
    HandoffState,
    LiveView,
    OperationRecord,
    OperationState,
    Outcome,
    ProtocolVersion,
    Receipt,
    RecordingFailure,
    RecordingRecord,
    RecordingState,
    ScriptFailedStep,
    ScriptRunResult,
    ScriptSaveResult,
    ScriptStepSummary,
    ScriptTrace,
    ServerInfo,
    SessionCookie,
    ShadowClick,
    StepStatus,
    TabInfo,
    TransportLimits,
    TurnstileResult,
)
from ._session import new_operation_id
from ._version import __version__

__all__ = [
    "Action",
    "AgentAction",
    "AgentControl",
    "AgentFrame",
    "AgentMode",
    "AgentObservation",
    "AgentPage",
    "AgentStepResult",
    "AgentTab",
    "Artifact",
    "AutoSolveCloudflare",
    "BoundedFetchResponse",
    "Browser",
    "BrowserOwnership",
    "BrowserSessionInfo",
    "BrowserStart",
    "BrowserState",
    "CaptchaInjection",
    "Click",
    "Code",
    "CookiePartitionKey",
    "Destination",
    "DispatchState",
    "Drag",
    "EokaError",
    "ErrorClass",
    "ErrorDetail",
    "Expectation",
    "Expecting",
    "FetchResponse",
    "Fill",
    "Focus",
    "FrameInfo",
    "Handoff",
    "HandoffState",
    "History",
    "Hover",
    "InputMode",
    "LiveView",
    "Locator",
    "LocatorKind",
    "MouseButton",
    "Navigate",
    "OperationError",
    "OperationRecord",
    "OperationState",
    "Outcome",
    "Page",
    "PageBlocker",
    "PressKey",
    "ProtocolVersion",
    "Receipt",
    "Recording",
    "RecordingFailure",
    "RecordingRecord",
    "RecordingState",
    "RequestState",
    "ScreenshotFormat",
    "ScriptFailedStep",
    "ScriptRunError",
    "ScriptRunResult",
    "ScriptSaveResult",
    "ScriptStepSummary",
    "ScriptTrace",
    "ScrollIntoView",
    "Select",
    "ServerInfo",
    "SessionCookie",
    "ShadowClick",
    "StepStatus",
    "Submit",
    "TabInfo",
    "TransportLimits",
    "TurnstileResult",
    "Type",
    "Upload",
    "__version__",
    "by_id",
    "connect",
    "css",
    "expect_all",
    "expect_checked",
    "expect_document_ready",
    "expect_download_started",
    "expect_enabled",
    "expect_focused",
    "expect_hidden",
    "expect_selected",
    "expect_text",
    "expect_text_contains",
    "expect_url",
    "expect_url_contains",
    "expect_value",
    "expect_visible",
    "is_eoka_error",
    "label",
    "launch",
    "new_operation_id",
    "ops",
    "parse_locator",
    "placeholder",
    "role",
    "text",
]
