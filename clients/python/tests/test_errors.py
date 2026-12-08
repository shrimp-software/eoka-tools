from __future__ import annotations

import pytest

from eoka import Code, EokaError, ErrorClass, OperationError, RequestState, is_eoka_error


def test_class_and_code_are_separate() -> None:
    error = EokaError("Action", "no match", data={"detail": {"code": "target_unavailable", "message": "no match", "hint": "check the locator"}})
    assert error.error_class == ErrorClass.ACTION
    assert error.code == Code.TARGET_UNAVAILABLE
    assert error.hint == "check the locator"
    assert error.detail is not None
    assert error.detail.code == Code.TARGET_UNAVAILABLE
    assert str(error) == "eoka: target_unavailable: no match"


def test_unknown_codes_and_classes_survive_as_strings() -> None:
    error = EokaError("FutureClass", "new", code="future_code")
    assert error.error_class == "FutureClass"
    assert error.code == "future_code"
    assert error.hint is None


def test_protocol_hint_is_the_fallback() -> None:
    error = EokaError(ErrorClass.ACTION, "gone", code=Code.TARGET_STALE)
    assert error.hint == Code.TARGET_STALE.hint
    assert Code.TARGET_STALE.error_class == ErrorClass.OPERATION


def test_dialog_blocker_and_next_step() -> None:
    error = EokaError(
        "DialogOpen",
        "a prompt is open",
        data={"blocker": {"kind": "dialog", "dialogType": "prompt", "message": "Name?", "url": "https://x", "elapsedMs": 1500}},
    )
    assert error.blocker is not None
    assert error.blocker.dialog_type == "prompt"
    assert error.blocker.elapsed == 1.5
    assert "dialog_accept(prompt_text=" in str(error)


def test_matching_walks_causes_and_groups() -> None:
    inner = EokaError(ErrorClass.TIMEOUT, "slow", code=Code.ACTION_TIMEOUT)
    wrapped = RuntimeError("wrapped")
    wrapped.__cause__ = inner
    assert is_eoka_error(wrapped, Code.ACTION_TIMEOUT)
    assert is_eoka_error(wrapped, ErrorClass.TIMEOUT)
    assert not is_eoka_error(wrapped, Code.DIALOG_OPEN)
    assert is_eoka_error(wrapped)
    group = BaseExceptionGroup("both", [ValueError("x"), inner])
    assert is_eoka_error(group, Code.ACTION_TIMEOUT)
    assert inner.matches("action_timeout")
    assert not is_eoka_error(ValueError("plain"))


@pytest.mark.parametrize(
    ("state", "uncertain"),
    [
        (RequestState.NOT_SENT, False),
        (RequestState.MAY_HAVE_BEEN_SENT, True),
        (RequestState.ACKNOWLEDGED, True),
    ],
)
def test_operation_error_uncertainty(state: RequestState, uncertain: bool) -> None:
    error = OperationError(ErrorClass.OPERATION, "x", operation_id="op", request_state=state)
    assert error.uncertain is uncertain
    assert error.operation_id == "op"
