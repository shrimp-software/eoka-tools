from __future__ import annotations

import pytest

from eoka import Code, EokaError, Locator, by_id, css, label, parse_locator, placeholder, role, text


@pytest.mark.parametrize(
    ("line", "expected"),
    [
        ("css:#submit", css("#submit")),
        ("text:Sign in", text("Sign in")),
        ("text=Sign in", text("Sign in", exact=True)),
        ("role:button", role("button")),
        ("role:button:Save", role("button", name="Save")),
        ("label:Email", label("Email")),
        ("placeholder:Search", placeholder("Search")),
        ("id:main", by_id("main")),
    ],
)
def test_parse_locator_round_trips(line: str, expected: Locator) -> None:
    parsed = parse_locator(line)
    assert parsed == expected
    assert parse_locator(parsed.format()) == parsed


@pytest.mark.parametrize("line", ["#submit", "button", "", "nope:value", "css:"])
def test_parse_locator_is_strict(line: str) -> None:
    with pytest.raises(EokaError) as caught:
        parse_locator(line)
    assert caught.value.code == Code.INVALID_PARAMS
    assert caught.value.not_sent


def test_parse_locator_points_a_control_target_at_step() -> None:
    with pytest.raises(EokaError, match=r"control target from observe\(\); pass it to step\(\)"):
        parse_locator("@e3")


def test_locator_refinements_are_immutable() -> None:
    base = css(".row")
    third = base.nth(2).in_frame("F1")
    assert base.index is None
    assert third.index == 2
    assert third.frame_id == "F1"
    assert str(third) == "css:.row [nth=2, frame=F1]"
    with pytest.raises(EokaError):
        base.nth(-1)


def test_locator_wire_shapes() -> None:
    assert css("#a")._wire() == {"query": {"kind": "css", "selector": "#a"}}
    assert by_id('we"ird')._wire()["query"] == {"kind": "css", "selector": '[id="we\\"ird"]'}
    assert role("link", name="Docs", exact=True)._wire()["query"]["kind"] == "role"
    wire = css("li").nth(1).in_frame("F")._wire()
    assert wire["index"] == 1
    assert wire["frame_id"] == "F"
