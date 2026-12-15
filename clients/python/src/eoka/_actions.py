from __future__ import annotations

from collections.abc import Mapping, Sequence
from dataclasses import dataclass
from enum import StrEnum
from typing import Any

from ._errors import invalid
from ._expectations import Expectation
from ._locators import Locator, to_locator


class InputMode(StrEnum):
    """How ``fill`` and ``type`` enter text."""

    SEQUENTIAL = "sequential"
    """One native input event per character at machine speed, checking the field between characters. The default without stealth."""
    BULK = "bulk"
    """The whole value in one native input event."""
    HUMAN = "human"
    """Clicks the field, then trusted key events at a person's irregular pace (about 240 ms a character). The default with stealth."""


class Destination(StrEnum):
    """Which tab may satisfy an action's expectation."""

    CURRENT = "current"
    """Only the tab the action ran in."""
    NEW_TAB = "new_tab"
    """A new tab the action opened."""
    CURRENT_OR_NEW = "current_or_new"
    """This tab or one new tab the action opened. The server's default."""


def _mode(value: InputMode | None) -> str | None:
    if value is None:
        return None
    try:
        return str(InputMode(value))
    except ValueError:
        raise invalid(f"mode must be one of {', '.join(mode.value for mode in InputMode)}, got {value!r}") from None


def _target(value: Locator | str) -> dict[str, Any]:
    wire: dict[str, Any] = to_locator(value)._wire()
    return wire


@dataclass(frozen=True, slots=True)
class Navigate:
    """Loads ``url``, optionally with a referrer or extra request headers (not both)."""

    url: str
    """The address to load."""
    referrer: str | None = None
    """Sent as the navigation's Referer."""
    headers: Mapping[str, str] | None = None
    """Extra request headers for this navigation only; put a referrer here as ``Referer``."""

    def _wire(self) -> dict[str, Any]:
        if not self.url:
            raise invalid("Navigate needs a URL")
        if self.headers:
            if self.referrer:
                raise invalid("Navigate takes headers or referrer, not both; put the referrer in headers as 'Referer'")
            return {"kind": "navigate_with_headers", "url": self.url, "headers": dict(self.headers)}
        wire: dict[str, Any] = {"kind": "navigate", "url": self.url}
        if self.referrer:
            wire["referrer"] = self.referrer
        return wire

    def _agent(self) -> dict[str, Any]:
        if self.referrer or self.headers:
            raise invalid("agent steps navigate without referrer or headers; use page.do for those")
        return {"kind": "navigate", "url": self.url}


@dataclass(frozen=True, slots=True)
class History:
    """Moves through session history: -1 is back, 1 is forward, 0 reloads."""

    delta: int
    """The history offset."""

    def _wire(self) -> dict[str, Any]:
        if isinstance(self.delta, bool) or not isinstance(self.delta, int):
            raise invalid(f"History.delta must be an int, got {self.delta!r}")
        return {"kind": "history", "delta": self.delta}

    def _agent(self) -> dict[str, Any]:
        if self.delta == -1:
            return {"kind": "back"}
        if self.delta == 1:
            return {"kind": "forward"}
        raise invalid(f"agent steps go back (-1) or forward (1), not History({self.delta})")


@dataclass(frozen=True, slots=True)
class Expecting:
    """An action that needs an expectation (click, type, key press, submit, drag) together with it.

    Build one with the action's ``expecting`` method; ``page.do`` and ``page.perform`` take
    those actions only in this form.
    """

    action: Click | Type | PressKey | Submit | Drag
    """The action."""
    expect: Expectation
    """The condition that proves it worked."""

    def _wire(self) -> dict[str, Any]:
        return self.action._wire()


@dataclass(frozen=True, slots=True)
class Click:
    """Clicks ``target``. ``human`` moves the pointer along a human path first; ``double`` double-clicks."""

    target: Locator | str
    """The element to click."""
    human: bool = False
    """Move the pointer along a human path and click with human timing."""
    double: bool = False
    """Send a double click."""

    def expecting(self, expect: Expectation) -> Expecting:
        """This click as an action for ``page.do`` and ``page.perform``, verified by ``expect``."""
        return Expecting(self, expect)

    def _wire(self) -> dict[str, Any]:
        wire: dict[str, Any] = {"kind": "click", "target": _target(self.target)}
        if self.human:
            wire["human"] = True
        if self.double:
            wire["double"] = True
        return wire

    def _agent(self) -> dict[str, Any]:
        if self.human or self.double:
            raise invalid("agent steps click once without human movement; use page.do for human or double clicks")
        return {"kind": "click", "target": _agent_target(self.target)}


@dataclass(frozen=True, slots=True)
class Hover:
    """Moves the pointer over ``target``."""

    target: Locator | str
    """The element to hover."""
    human: bool = False
    """Move the pointer along a human path."""

    def _wire(self) -> dict[str, Any]:
        wire: dict[str, Any] = {"kind": "hover", "target": _target(self.target)}
        if self.human:
            wire["human"] = True
        return wire

    def _agent(self) -> dict[str, Any]:
        if self.human:
            raise invalid("agent steps hover without human movement; use page.do for a human hover")
        return {"kind": "hover", "target": _agent_target(self.target)}


@dataclass(frozen=True, slots=True)
class Fill:
    """Replaces the value of an input, textarea or editable element and checks it took."""

    target: Locator | str
    """The element to fill."""
    value: str
    """The new value."""
    mode: InputMode | None = None
    """How the text is entered; ``None`` is the session's default (``InputMode.HUMAN`` with stealth, ``InputMode.SEQUENTIAL`` without)."""

    def _wire(self) -> dict[str, Any]:
        wire: dict[str, Any] = {"kind": "fill", "target": _target(self.target), "value": self.value}
        if self.mode is not None:
            wire["input_mode"] = _mode(self.mode)
        return wire

    def _agent(self) -> dict[str, Any]:
        wire: dict[str, Any] = {"kind": "fill", "target": _agent_target(self.target), "value": self.value}
        if self.mode is not None:
            wire["input_mode"] = _mode(self.mode)
        return wire


@dataclass(frozen=True, slots=True)
class Type:
    """Types ``text`` into ``target`` after its current value, without clearing it."""

    target: Locator | str
    """The element to type into."""
    text: str
    """The text to type."""
    mode: InputMode | None = None
    """How the text is entered; ``None`` is the session's default (``InputMode.HUMAN`` with stealth, ``InputMode.SEQUENTIAL`` without)."""

    def expecting(self, expect: Expectation) -> Expecting:
        """This typing as an action for ``page.do`` and ``page.perform``, verified by ``expect``."""
        return Expecting(self, expect)

    def _wire(self) -> dict[str, Any]:
        wire: dict[str, Any] = {"kind": "type", "target": _target(self.target), "text": self.text}
        if self.mode is not None:
            wire["input_mode"] = _mode(self.mode)
        return wire

    def _agent(self) -> dict[str, Any]:
        wire: dict[str, Any] = {"kind": "type", "target": _agent_target(self.target), "text": self.text}
        if self.mode is not None:
            wire["input_mode"] = _mode(self.mode)
        return wire


@dataclass(frozen=True, slots=True)
class Select:
    """Selects the options of a select element whose ``value`` attributes are ``values``."""

    target: Locator | str
    """The select element."""
    values: Sequence[str]
    """The option values to select (several for a multiple select)."""

    def _wire(self) -> dict[str, Any]:
        values = [self.values] if isinstance(self.values, str) else list(self.values)
        if not values:
            raise invalid("Select needs at least one value")
        return {"kind": "select", "target": _target(self.target), "values": values}

    def _agent(self) -> dict[str, Any]:
        values = [self.values] if isinstance(self.values, str) else list(self.values)
        if len(values) != 1:
            raise invalid(f"agent steps select exactly one value, got {len(values)}")
        return {"kind": "select", "target": _agent_target(self.target), "value": values[0]}


@dataclass(frozen=True, slots=True)
class Upload:
    """Sets the files of a file input. eoka-server reads the paths."""

    target: Locator | str
    """The file input."""
    files: Sequence[str]
    """Absolute paths of the files to attach."""

    def _wire(self) -> dict[str, Any]:
        files = [self.files] if isinstance(self.files, str) else list(self.files)
        if not files:
            raise invalid("Upload needs at least one file")
        return {"kind": "upload", "target": _target(self.target), "files": files}


@dataclass(frozen=True, slots=True)
class PressKey:
    """Presses one key, such as ``"Enter"`` or ``"Control+A"``, on the focused element."""

    key: str
    """The key to press."""

    def expecting(self, expect: Expectation) -> Expecting:
        """This key press as an action for ``page.do`` and ``page.perform``, verified by ``expect``."""
        return Expecting(self, expect)

    def _wire(self) -> dict[str, Any]:
        return {"kind": "press_key", "key": self.key}

    def _agent(self) -> dict[str, Any]:
        return self._wire()


@dataclass(frozen=True, slots=True)
class Submit:
    """Submits the form ``target`` belongs to."""

    target: Locator | str
    """The form, or an element inside it."""

    def expecting(self, expect: Expectation) -> Expecting:
        """This submit as an action for ``page.do`` and ``page.perform``, verified by ``expect``."""
        return Expecting(self, expect)

    def _wire(self) -> dict[str, Any]:
        return {"kind": "submit", "target": _target(self.target)}


@dataclass(frozen=True, slots=True)
class Focus:
    """Focuses ``target`` and checks it has focus."""

    target: Locator | str
    """The element to focus."""

    def _wire(self) -> dict[str, Any]:
        return {"kind": "focus", "target": _target(self.target)}

    def _agent(self) -> dict[str, Any]:
        return {"kind": "focus", "target": _agent_target(self.target)}


@dataclass(frozen=True, slots=True)
class ScrollIntoView:
    """Scrolls ``target`` into the viewport."""

    target: Locator | str
    """The element to scroll into view."""

    def _wire(self) -> dict[str, Any]:
        return {"kind": "scroll_into_view", "target": _target(self.target)}

    def _agent(self) -> dict[str, Any]:
        return {"kind": "scroll_into_view", "target": _agent_target(self.target)}


@dataclass(frozen=True, slots=True)
class Drag:
    """Presses on ``target`` and moves the pointer by ``dx``, ``dy`` CSS pixels before releasing."""

    target: Locator | str
    """The element to press and drag."""
    dx: float
    """Horizontal distance in CSS pixels."""
    dy: float
    """Vertical distance in CSS pixels."""

    def expecting(self, expect: Expectation) -> Expecting:
        """This drag as an action for ``page.do`` and ``page.perform``, verified by ``expect``."""
        return Expecting(self, expect)

    def _wire(self) -> dict[str, Any]:
        return {"kind": "drag", "target": _target(self.target), "dx": float(self.dx), "dy": float(self.dy)}


Action = Navigate | History | Hover | Fill | Select | Upload | Focus | ScrollIntoView | Expecting
"""An action for ``page.do`` and ``page.perform``. Click, type, key press, submit and drag
take part only through their ``expecting`` method, so they cannot be sent without the
expectation that proves them."""

AgentAction = Click | Fill | Type | Select | Focus | Hover | ScrollIntoView | PressKey | Navigate | History | Expecting
"""An action for ``page.step``. Targets are an observation's control ``target`` strings,
one-line locators, or ``Locator`` values without ``exact``, ``nth`` or ``in_frame``."""

_EXPECTING = (Click, Type, PressKey, Submit, Drag)
_ACTIONS = (Navigate, History, Hover, Fill, Select, Upload, Focus, ScrollIntoView, Expecting)
_AGENT = (Navigate, History, Click, Hover, Fill, Type, Select, PressKey, Focus, ScrollIntoView)


def _agent_target(value: Locator | str) -> str:
    if isinstance(value, str):
        if value.startswith("@"):
            return value
        value = to_locator(value)
    if not isinstance(value, Locator):
        raise invalid(f"an agent step target is a control target from page.observe(), a one-line locator or a Locator, got {type(value).__name__}")
    if value.exact or value.index is not None or value.frame_id is not None:
        raise invalid(f"agent step targets are one-line locators, so exact, nth and in_frame do not apply to {value}; use page.do")
    return value.format()


def requires_expectation(action: Any) -> bool:
    return isinstance(action, _EXPECTING)


def is_action(action: Any) -> bool:
    return isinstance(action, _ACTIONS)


def agent_wire(action: Any) -> tuple[dict[str, Any], Expectation | None]:
    inner, expect = (action.action, action.expect) if isinstance(action, Expecting) else (action, None)
    if not isinstance(inner, _AGENT):
        raise invalid(f"agent steps do not accept {type(inner).__name__} actions; use page.do")
    return inner._agent(), expect
