from __future__ import annotations

from typing import Any

import pytest

from eoka import (
    Click,
    Code,
    Drag,
    EokaError,
    Expecting,
    Fill,
    History,
    InputMode,
    Navigate,
    PressKey,
    Select,
    Submit,
    Type,
    css,
    expect_all,
    expect_text,
    expect_url_contains,
    expect_visible,
)
from eoka._actions import agent_wire, is_action, requires_expectation


def test_actions_that_need_proof_only_become_actions_through_expecting() -> None:
    done = expect_url_contains("/done")
    for action in (Click("css:#go"), Type("css:#q", "hi"), PressKey("Enter"), Submit("css:form"), Drag("css:#knob", 10, 0)):
        assert requires_expectation(action)
        assert not is_action(action)
        wrapped = action.expecting(done)
        assert isinstance(wrapped, Expecting)
        assert is_action(wrapped)
        assert wrapped.expect is done


def test_wire_shapes() -> None:
    assert Navigate("https://example.com")._wire() == {"kind": "navigate", "url": "https://example.com"}
    assert Navigate("https://example.com", headers={"Referer": "x"})._wire()["kind"] == "navigate_with_headers"
    assert History(-1)._wire() == {"kind": "history", "delta": -1}
    assert Click(css("#a"), double=True)._wire() == {"kind": "click", "target": {"query": {"kind": "css", "selector": "#a"}}, "double": True}
    assert Select("css:select", ["a", "b"])._wire()["values"] == ["a", "b"]
    assert Select("css:select", "a")._wire()["values"] == ["a"]
    fill = Fill("label:Email", "a@b.c", mode=InputMode.BULK)._wire()
    assert fill["kind"] == "fill"
    assert fill["input_mode"] == "bulk"


@pytest.mark.parametrize(
    "action",
    [
        Navigate(""),
        Navigate("https://example.com", referrer="https://a", headers={"X": "1"}),
        History(True),
        Select("css:select", []),
        Click("#no-prefix"),
    ],
)
def test_invalid_actions_fail_before_sending(action: object) -> None:
    untyped: Any = action
    with pytest.raises(EokaError) as caught:
        untyped._wire()
    assert caught.value.code == Code.INVALID_PARAMS
    assert caught.value.not_sent


def test_agent_wire_uses_one_line_targets() -> None:
    wire, expect = agent_wire(Click("css:#go").expecting(expect_visible("css:#done")))
    assert wire == {"kind": "click", "target": "css:#go"}
    assert expect is not None
    assert agent_wire(Fill("@main:3", "x"))[0]["target"] == "@main:3"
    assert agent_wire(History(-1))[0] == {"kind": "back"}
    with pytest.raises(EokaError):
        agent_wire(Submit("css:form").expecting(expect_visible("css:#ok")))
    with pytest.raises(EokaError):
        agent_wire(Click(css("li").nth(2)).expecting(expect_visible("css:#ok")))


def test_expectation_wire_and_description() -> None:
    both = expect_all(expect_text("css:#status", "Saved"), expect_url_contains("/done"))
    assert both._wire() == {
        "kind": "all",
        "conditions": [
            {"kind": "text", "target": {"query": {"kind": "css", "selector": "#status"}}, "value": "Saved"},
            {"kind": "url", "value": "/done", "contains": True},
        ],
    }
    assert "text of css:#status equals 'Saved'" in both._describe()
    with pytest.raises(EokaError):
        expect_all()
