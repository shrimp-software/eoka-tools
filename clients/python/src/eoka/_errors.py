from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass
from enum import StrEnum
from typing import TYPE_CHECKING, Any, cast

from ._codes import Code, ErrorClass

if TYPE_CHECKING:
    from ._records import ErrorDetail, OperationRecord, Receipt, ScriptRunResult


class RequestState(StrEnum):
    """Whether a request may have reached eoka-server."""

    NOT_SENT = "not_sent"
    """The request never left the SDK, so repeating it is safe."""
    MAY_HAVE_BEEN_SENT = "may_have_been_sent"
    """The request may have reached the server; its effect is unknown."""
    ACKNOWLEDGED = "acknowledged"
    """The server answered the request."""


@dataclass(frozen=True, slots=True)
class PageBlocker:
    """What kept a page from answering: an open JavaScript dialog or a navigation that has not committed."""

    kind: str
    """``"dialog"`` or ``"navigation"``."""
    dialog_type: str | None
    """``alert``, ``confirm``, ``prompt`` or ``beforeunload``, for a dialog."""
    message: str | None
    """The dialog's text."""
    url: str | None
    """The pending navigation's address, or the page's for a dialog."""
    elapsed: float
    """How long the page has been blocked, in seconds."""


def _code_of(value: str | None) -> Code | str | None:
    if value is None or value == "":
        return None
    try:
        return Code(value)
    except ValueError:
        return value


def _class_of(value: str) -> ErrorClass | str:
    try:
        return ErrorClass(value)
    except ValueError:
        return value


class EokaError(Exception):
    """A failure reported by eoka-server or raised by the SDK.

    ``error_class`` is the coarse kind of failure (an ``ErrorClass``) and ``code`` the
    precise reason (a ``Code``) when there is one. ``request_state`` says whether the
    request may have had an effect; ``not_sent`` is true only when it provably did not.
    Match with ``err.matches(Code.DIALOG_OPEN)`` or ``eoka.is_eoka_error(err, ...)``,
    which also look through ``__cause__`` chains and exception groups.
    """

    error_class: ErrorClass | str
    """The coarse class, such as ``ErrorClass.DIALOG_OPEN``."""
    code: Code | str | None
    """The precise reason, such as ``Code.DIALOG_OPEN``, or None when the error has none."""
    message: str
    """The server's or the SDK's explanation, without the next step."""
    data: Any
    """The server's error data as sent: detail, receipt, operation ID, blocker or CDP error."""
    request_state: RequestState
    """Whether the request may have reached the server."""

    def __init__(
        self,
        error_class: ErrorClass | str,
        message: str,
        *,
        code: Code | str | None = None,
        data: Any = None,
        request_state: RequestState = RequestState.ACKNOWLEDGED,
    ) -> None:
        """Builds an error. The SDK raises these; build one only to fake a failure in tests."""
        self.error_class = _class_of(error_class)
        self.code = _code_of(code if code is not None else _detail_code(data))
        self.message = message
        self.data = data
        self.request_state = request_state
        super().__init__(self._render())

    def _render(self) -> str:
        name = str(self.code) if self.code is not None else str(self.error_class)
        text = f"eoka: {name}: {self.message}"
        step = self._next_step()
        if step:
            text = f"{text.rstrip(' .')}. {step}"
        return text

    def _next_step(self) -> str:
        if self.error_class == ErrorClass.DIALOG_OPEN or self.code == Code.DIALOG_OPEN:
            blocker = self.blocker
            if blocker is not None and blocker.dialog_type == "prompt":
                return "Answer it with page.ops.dialog_accept(prompt_text=...) or cancel it with page.ops.dialog_dismiss()."
            return "Close it with page.ops.dialog_accept() or page.ops.dialog_dismiss()."
        if self.error_class == ErrorClass.NAVIGATION_PENDING or self.code == Code.NAVIGATION_PENDING:
            return "Keep waiting (page.wait_until(expect_url(...))), or abandon the load with page.goto."
        if self.error_class == ErrorClass.PAGE_UNRESPONSIVE or self.code == Code.PAGE_UNRESPONSIVE:
            return "Give the page time to settle; if it stays frozen, continue in browser.new_page."
        return ""

    @property
    def not_sent(self) -> bool:
        """True when the request provably never left the SDK, so repeating it is safe."""
        return self.request_state == RequestState.NOT_SENT

    @property
    def hint(self) -> str | None:
        """The recovery advice for ``code``: the server's when it sent one, else the protocol's."""
        detail = self.detail
        if detail is not None and detail.hint:
            return detail.hint
        return self.code.hint if isinstance(self.code, Code) else None

    @property
    def detail(self) -> ErrorDetail | None:
        """The structured reason the server sent in ``data.detail``, when it sent one."""
        from ._records import ErrorDetail, decode

        detail = as_mapping(fields_of(self.data).get("detail"))
        return decode(ErrorDetail, detail) if detail is not None else None

    @property
    def blocker(self) -> PageBlocker | None:
        """The dialog or pending navigation behind a ``DIALOG_OPEN`` or ``NAVIGATION_PENDING`` error."""
        raw = as_mapping(fields_of(self.data).get("blocker"))
        if raw is None or not raw.get("kind"):
            return None
        return PageBlocker(
            kind=str(raw["kind"]),
            dialog_type=_text(raw.get("dialogType")),
            message=_text(raw.get("message")),
            url=_text(raw.get("url")),
            elapsed=float(raw.get("elapsedMs") or 0) / 1000,
        )

    def matches(self, *targets: Code | ErrorClass | str) -> bool:
        """Whether this error, or one in its ``__cause__`` chain or exception group, has one of these codes or classes."""
        return is_eoka_error(self, *targets)


class OperationError(EokaError):
    """An action that did not verify.

    ``record`` is the operation's record when known. When ``uncertain`` is true the input
    may have reached the page: recover the outcome with ``browser.wait_operation`` before
    repeating anything. Actions are never replayed automatically.
    """

    operation_id: str
    """The operation's ID, for ``browser.operation`` and ``browser.wait_operation``."""
    record: OperationRecord | None
    """The operation's record at the time of the failure."""

    def __init__(
        self,
        error_class: ErrorClass | str,
        message: str,
        *,
        operation_id: str,
        record: OperationRecord | None = None,
        code: Code | str | None = None,
        data: Any = None,
        request_state: RequestState = RequestState.ACKNOWLEDGED,
        receipt: Receipt | None = None,
    ) -> None:
        """Builds an error. The SDK raises these; build one only to fake a failure in tests."""
        self.operation_id = operation_id
        self.record = record
        self._receipt = receipt
        super().__init__(error_class, message, code=code, data=data, request_state=request_state)

    @property
    def receipt(self) -> Receipt | None:
        """The action's receipt, when it got one."""
        if self._receipt is not None:
            return self._receipt
        return self.record.receipt if self.record is not None else None

    @property
    def uncertain(self) -> bool:
        """True when input may have reached the page and the outcome is unknown.

        It is conservative: true does not mean the action ran. False means nothing was
        dispatched or the outcome was verified.
        """
        if self.not_sent:
            return False
        receipt = self.receipt
        outcome = receipt.outcome if receipt is not None else (self.record.outcome if self.record is not None else None)
        return outcome not in ("not_dispatched", "verified_complete")


class ScriptRunError(EokaError):
    """A script replay that stopped early; ``result`` names the failed step, the steps left and a fresh observation."""

    result: ScriptRunResult
    """The run's result."""

    def __init__(self, result: ScriptRunResult) -> None:
        """Builds an error. The SDK raises these; build one only to fake a failure in tests."""
        self.result = result
        failed = result.failed_step
        reason = failed.error.message if failed is not None and failed.error is not None else f"the run ended {result.status}"
        step = "" if failed is None else f" at step {failed.index} ({failed.action})"
        follow = "" if result.next is None else f" {result.next}"
        code = failed.error.code if failed is not None and failed.error is not None else Code.SCRIPT_STEP_FAILED
        super().__init__(
            ErrorClass.OPERATION,
            f"script {result.name!r} stopped{step} after {result.completed} of {result.total} steps: {reason}.{follow}",
            code=code,
        )

    @property
    def operation_id(self) -> str | None:
        """The failed step's operation ID, for ``browser.operation``."""
        failed = self.result.failed_step
        return failed.operation_id if failed is not None else None


def is_eoka_error(error: BaseException | None, *targets: Code | ErrorClass | str) -> bool:
    """Whether ``error`` is an ``EokaError`` and, with targets, whether it or anything in its
    ``__cause__`` chain or exception group has one of those codes or classes."""
    seen: set[int] = set()
    pending: list[BaseException] = [] if error is None else [error]
    found = False
    while pending:
        current = pending.pop()
        if id(current) in seen:
            continue
        seen.add(id(current))
        if isinstance(current, EokaError):
            found = True
            if not targets or current.code in targets or current.error_class in targets:
                return True
        if isinstance(current, BaseExceptionGroup):
            group = cast("BaseExceptionGroup[BaseException]", current)
            pending.extend(group.exceptions)
        if current.__cause__ is not None:
            pending.append(current.__cause__)
    return found and not targets


def _detail_code(data: Any) -> str | None:
    code = fields_of(fields_of(data).get("detail")).get("code")
    return code if isinstance(code, str) else None


def _text(value: Any) -> str | None:
    return value if isinstance(value, str) else None


def as_mapping(value: Any) -> Mapping[str, Any] | None:
    return cast("Mapping[str, Any]", value) if isinstance(value, Mapping) else None


def fields_of(value: Any) -> Mapping[str, Any]:
    return as_mapping(value) or {}


def coded(code: Code, message: str, *, request_state: RequestState = RequestState.NOT_SENT, data: Any = None) -> EokaError:
    return EokaError(code.error_class, message, code=code, request_state=request_state, data=data)


def invalid(message: str) -> EokaError:
    return coded(Code.INVALID_PARAMS, message)
