from __future__ import annotations

import dataclasses
from dataclasses import dataclass
from typing import Any, Literal, cast

from ._errors import invalid

LocatorKind = Literal["css", "text", "label", "placeholder", "role", "id"]
"""The kinds of locator: what ``Locator.value`` holds."""

_EXACT_KINDS = ("text", "label", "role")
_PREFIXES = ("css", "text", "label", "placeholder", "role", "id")


@dataclass(frozen=True, slots=True)
class Locator:
    """The element an action, wait or expectation targets.

    Build one with ``css``, ``text``, ``label``, ``placeholder``, ``role``, ``by_id`` or
    ``parse_locator``; refine it with ``nth`` and ``in_frame``. Methods that take a target
    also accept the one-line string form (``"css:#save"``, ``"role:button:Save"``), parsed
    by ``parse_locator``. Locators are immutable and hashable.
    """

    kind: LocatorKind
    """What ``value`` is: a CSS selector, text, label, placeholder, ARIA role or element id."""
    value: str
    """The selector, text, role or id to match."""
    name: str | None = None
    """The accessible name a ``role`` locator must have."""
    exact: bool = False
    """Match the whole text or name instead of a case-insensitive substring (text, label, role)."""
    index: int | None = None
    """Which match to use when several match, 0 first in document order."""
    frame_id: str | None = None
    """The frame to search, as ``page.frames()`` reports it; the page and then its frames when None."""

    def __post_init__(self) -> None:
        if self.kind not in _PREFIXES:
            raise invalid(f"unknown locator kind {self.kind!r}; use one of {', '.join(_PREFIXES)}")
        if not isinstance(self.value, str):
            raise invalid(f"a {self.kind} locator needs a string value, got {type(self.value).__name__}")
        if not self.value.strip():
            raise invalid(f"a {self.kind} locator needs a non-empty value")
        if self.name is not None and self.kind != "role":
            raise invalid(f"name applies only to role locators, not {self.kind}")
        if self.exact and self.kind not in _EXACT_KINDS:
            raise invalid(f"exact applies only to text, label and role locators, not {self.kind}")
        if self.index is not None and (isinstance(self.index, bool) or not isinstance(self.index, int) or self.index < 0):
            raise invalid(f"a locator index must be a non-negative int, got {self.index!r}")

    def nth(self, index: int) -> Locator:
        """This locator narrowed to its match at ``index`` (0 is the first, in document order)."""
        return dataclasses.replace(self, index=index)

    def in_frame(self, frame_id: str) -> Locator:
        """This locator searched only in the frame with this ID, as ``page.frames()`` reports it."""
        return dataclasses.replace(self, frame_id=frame_id)

    def format(self) -> str:
        """The one-line form, such as ``"css:#save"``, ``"text=Sign in"`` or ``"role:button:Save"``.

        ``parse_locator`` reads it back. The line has no place for ``nth`` or ``in_frame``,
        so a locator with an index or frame raises an ``EokaError`` (``Code.INVALID_PARAMS``)
        rather than losing them.
        """
        if self.index is not None or self.frame_id is not None:
            raise invalid(f"the one-line locator form has no place for nth or in_frame: {self}")
        return self._line()

    def _line(self) -> str:
        if self.kind == "role":
            line = f"role:{self.value}" if self.name is None else f"role:{self.value}:{self.name}"
        else:
            line = f"{self.kind}:{self.value}"
        return line.replace(":", "=", 1) if self.exact else line

    def __str__(self) -> str:
        """The one-line form for display, with any index or frame appended in brackets."""
        extra: list[str] = []
        if self.index is not None:
            extra.append(f"nth={self.index}")
        if self.frame_id is not None:
            extra.append(f"frame={self.frame_id}")
        return self._line() + (f" [{', '.join(extra)}]" if extra else "")

    def _wire(self) -> Any:
        if self.kind == "id":
            escaped = self.value.replace("\\", "\\\\").replace('"', '\\"')
            query: dict[str, Any] = {"kind": "css", "selector": f'[id="{escaped}"]'}
        elif self.kind == "css":
            query = {"kind": "css", "selector": self.value}
        elif self.kind == "role":
            query = {"kind": "role", "role": self.value}
            if self.name is not None:
                query["name"] = self.name
        else:
            query = {"kind": self.kind, "text": self.value}
        if self.exact:
            query["exact"] = True
        wire: dict[str, Any] = {"query": query}
        if self.index is not None:
            wire["index"] = self.index
        if self.frame_id is not None:
            wire["frame_id"] = self.frame_id
        return wire


def css(selector: str) -> Locator:
    """A locator for the first element matching a CSS selector."""
    return Locator("css", selector)


def text(value: str, *, exact: bool = False) -> Locator:
    """A locator for the element whose visible text contains ``value``, ignoring case and preferring buttons and links."""
    return Locator("text", value, exact=exact)


def label(value: str, *, exact: bool = False) -> Locator:
    """A locator for the form control whose label contains ``value``, ignoring case."""
    return Locator("label", value, exact=exact)


def placeholder(value: str) -> Locator:
    """A locator for the input whose placeholder matches ``value``."""
    return Locator("placeholder", value)


def role(role: str, *, name: str | None = None, exact: bool = False) -> Locator:
    """A locator for an element by ARIA role, such as ``"button"``, and optionally its accessible name."""
    return Locator("role", role, name=name, exact=exact)


def by_id(element_id: str) -> Locator:
    """A locator for the element with this ``id`` attribute."""
    return Locator("id", element_id)


def parse_locator(line: str) -> Locator:
    """Reads the one-line form the CLI, scripts and agent observations use.

    ``css:``, ``text:``, ``label:``, ``placeholder:``, ``role:`` or ``id:`` comes before the
    value, ``role:button:Save`` names a role and accessible name, and ``text=``, ``label=``
    and ``role=`` are the exact forms, so it reads back what ``Locator.format`` writes. A
    line without a known prefix raises an ``EokaError`` (``Code.INVALID_PARAMS``), as in the
    eoka CLI: ``"#save"`` could be CSS or text, so write ``"css:#save"``.
    """
    if not isinstance(line, str):
        raise invalid(f"parse_locator needs a string, got {type(line).__name__}")
    for kind in _EXACT_KINDS:
        if line.startswith(f"{kind}="):
            return dataclasses.replace(parse_locator(f"{kind}:{line[len(kind) + 1 :]}"), exact=True)
    kind, colon, value = line.partition(":")
    if colon and kind == "role":
        role_name, named, accessible = value.partition(":")
        return role(role_name, name=accessible if named else None)
    if colon and kind in _PREFIXES:
        return Locator(cast("LocatorKind", kind), value)
    if line.startswith("@"):
        raise invalid(f"{line!r} is a control target from observe(); pass it to step(), or write a locator such as role:button:Save here")
    raise invalid(f"locator {line!r} has no known prefix; write css:, text:, role:, label:, placeholder: or id: before the value")


def to_locator(target: Locator | str, what: str = "target") -> Locator:
    if isinstance(target, Locator):
        return target
    if isinstance(target, str):
        return parse_locator(target)
    raise invalid(f"{what} must be a Locator or a one-line locator string such as 'css:#save', got {type(target).__name__}")
