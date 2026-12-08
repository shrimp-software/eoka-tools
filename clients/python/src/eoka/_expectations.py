from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass, field
from typing import Any

from ._errors import invalid
from ._locators import Locator, to_locator

_KINDS = ("url", "text", "value", "visible", "hidden", "focused", "enabled", "checked", "selected", "all", "document_ready", "download_started")


@dataclass(frozen=True, slots=True)
class Expectation:
    """A condition that proves an action worked, or that a wait waits for.

    Build one with ``expect_text``, ``expect_url`` and the other ``expect_*`` functions.
    Values are compared by the server and never copied into receipts.
    """

    kind: str
    """The condition kind, such as ``"text"`` or ``"url"``."""
    fields: Mapping[str, Any] = field(default_factory=dict[str, Any])
    """The condition's other fields, in wire form except for targets and nested conditions."""

    def __post_init__(self) -> None:
        if self.kind not in _KINDS:
            raise invalid(f"unknown expectation kind {self.kind!r}; use one of {', '.join(_KINDS)} (the expect_* functions build them)")

    def _wire(self) -> dict[str, Any]:
        wire: dict[str, Any] = {"kind": self.kind}
        for key, value in self.fields.items():
            if isinstance(value, Locator | Expectation):
                wire[key] = value._wire()
            elif key == "conditions":
                wire[key] = [condition._wire() for condition in value]
            else:
                wire[key] = value
        return wire

    def _describe(self) -> str:
        target = self.fields.get("target")
        subject = str(target) if target is not None else "the target"
        contains = self.fields.get("contains") is True
        match self.kind:
            case "url":
                return f"url {'contains' if contains else 'equals'} {self.fields.get('value')!r}"
            case "text":
                return f"text of {subject} {'contains' if contains else 'equals'} {self.fields.get('value')!r}"
            case "visible" | "hidden" | "focused":
                return f"{subject} is {self.kind}"
            case "enabled":
                return f"{subject} is {'enabled' if self.fields.get('enabled') else 'disabled'}"
            case "checked":
                return f"{subject} is {'checked' if self.fields.get('checked') else 'unchecked'}"
            case "value":
                return f"{subject} has the expected value"
            case "selected":
                return f"{subject} has the expected selection"
            case "all":
                return " and ".join(condition._describe() for condition in self.fields.get("conditions", ()))
            case "document_ready":
                return "the document is ready"
            case "download_started":
                return "a download starts"
            case _:
                pass
        return self.kind


def _targeted(kind: str, target: Locator | str, **fields: Any) -> Expectation:
    return Expectation(kind, {"target": to_locator(target), **fields})


def expect_text(target: Locator | str, value: str) -> Expectation:
    """Expects the target's text to equal ``value``."""
    return _targeted("text", target, value=value)


def expect_text_contains(target: Locator | str, value: str) -> Expectation:
    """Expects the target's text to contain ``value``."""
    return _targeted("text", target, value=value, contains=True)


def expect_url(value: str) -> Expectation:
    """Expects the page URL to equal ``value``."""
    return Expectation("url", {"value": value})


def expect_url_contains(value: str) -> Expectation:
    """Expects the page URL to contain ``value``."""
    return Expectation("url", {"value": value, "contains": True})


def expect_value(target: Locator | str, value: str) -> Expectation:
    """Expects the target's value to equal ``value``. The value is never logged."""
    return _targeted("value", target, value=value)


def expect_visible(target: Locator | str) -> Expectation:
    """Expects the target to be visible."""
    return _targeted("visible", target)


def expect_hidden(target: Locator | str) -> Expectation:
    """Expects the target to be hidden or gone."""
    return _targeted("hidden", target)


def expect_focused(target: Locator | str) -> Expectation:
    """Expects the target to have focus."""
    return _targeted("focused", target)


def expect_enabled(target: Locator | str, enabled: bool = True) -> Expectation:
    """Expects the target to be enabled, or disabled with ``enabled=False``."""
    return _targeted("enabled", target, enabled=enabled)


def expect_checked(target: Locator | str, checked: bool = True) -> Expectation:
    """Expects the target to be checked, or unchecked with ``checked=False``."""
    return _targeted("checked", target, checked=checked)


def expect_selected(target: Locator | str, *values: str) -> Expectation:
    """Expects a select to have exactly these option values selected."""
    return _targeted("selected", target, values=list(values))


def expect_document_ready() -> Expectation:
    """Expects the document to finish loading."""
    return Expectation("document_ready")


def expect_download_started() -> Expectation:
    """Expects a download to start."""
    return Expectation("download_started")


def expect_all(*conditions: Expectation) -> Expectation:
    """Expects every condition to hold at once."""
    if not conditions:
        raise invalid("expect_all needs at least one condition")
    for condition in conditions:
        if not isinstance(condition, Expectation):
            raise invalid(f"expect_all takes Expectation values, got {type(condition).__name__}")
    return Expectation("all", {"conditions": tuple(conditions)})
