from __future__ import annotations

import dataclasses
import enum
import importlib
import inspect
import sys
import types
import typing
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
SNAPSHOT = ROOT / "api.txt"
sys.path.insert(0, str(ROOT / "src"))
eoka = importlib.import_module("eoka")
ops = importlib.import_module("eoka.ops")
sync = importlib.import_module("eoka.sync")


def signature(value: Any) -> str:
    try:
        return str(inspect.signature(value))
    except (TypeError, ValueError):
        return "(...)"


def members(owner: type) -> list[str]:
    lines: list[str] = []
    if issubclass(owner, enum.Enum):
        return [f"  {member.name} = {member.value!r}" for member in owner]
    if dataclasses.is_dataclass(owner):
        hints = typing.get_type_hints(owner)
        for item in dataclasses.fields(owner):
            if not item.name.startswith("_"):
                lines.append(f"  {item.name}: {_name(hints[item.name])}")
    elif typing.is_typeddict(owner):
        hints = typing.get_type_hints(owner)
        lines.extend(f"  {key}: {_name(hint)}" for key, hint in hints.items())
        return lines
    for name, value in sorted(vars(owner).items()):
        if name.startswith("_") and name not in ("__init__", "__aenter__", "__enter__"):
            continue
        if isinstance(value, property):
            lines.append(f"  property {name}")
        elif isinstance(value, staticmethod | classmethod):
            lines.append(f"  {type(value).__name__} {name}{signature(value.__func__)}")
        elif inspect.iscoroutinefunction(value):
            lines.append(f"  async def {name}{signature(value)}")
        elif inspect.isfunction(value):
            if name == "__init__" and dataclasses.is_dataclass(owner):
                continue
            lines.append(f"  def {name}{signature(value)}")
    return lines


def _name(hint: Any) -> str:
    origin, args = typing.get_origin(hint), typing.get_args(hint)
    if hint is type(None):
        return "None"
    if hint is Ellipsis:
        return "..."
    if origin in (typing.Union, types.UnionType):
        return " | ".join(_name(arg) for arg in args)
    if origin is typing.Literal:
        return f"Literal[{', '.join(repr(arg) for arg in args)}]"
    if origin is not None:
        return f"{getattr(origin, '__name__', str(origin))}[{', '.join(_name(arg) for arg in args)}]"
    text = hint.__name__ if isinstance(hint, type) else str(hint)
    return text.replace("typing.", "").replace("eoka._", "").replace("collections.abc.", "")


def describe(module: Any, prefix: str) -> list[str]:
    lines: list[str] = []
    names = getattr(module, "__all__", None) or [name for name in vars(module) if not name.startswith("_")]
    for name in sorted(names):
        value = getattr(module, name)
        if inspect.ismodule(value):
            lines.append(f"{prefix}{name}: module")
        elif inspect.isclass(value):
            bases = ", ".join(base.__name__ for base in value.__bases__ if base is not object)
            lines.append(f"{prefix}class {name}({bases})")
            lines.extend(members(value))
        elif inspect.iscoroutinefunction(value):
            lines.append(f"{prefix}async def {name}{signature(value)}")
        elif inspect.isfunction(value):
            lines.append(f"{prefix}def {name}{signature(value)}")
        else:
            lines.append(f"{prefix}{name} = {_name(value) if not isinstance(value, str) else repr(value) if name != '__version__' else '<version>'}")
    return lines


def render() -> str:
    lines = ["# The public API of the eoka Python package. Regenerate with python scripts/api_snapshot.py.", ""]
    lines += describe(eoka, "eoka.")
    lines += [""] + describe(sync, "eoka.sync.")
    public_ops = [
        name for name in vars(ops) if not name.startswith("_") and inspect.isclass(getattr(ops, name)) and getattr(ops, name).__module__ == ops.__name__
    ]
    lines += [""]
    for name in sorted(public_ops):
        value = getattr(ops, name)
        lines.append(f"eoka.ops.class {name}")
        lines.extend(members(value))
    return "\n".join(lines).replace(str(ROOT), "<root>") + "\n"


def main() -> None:
    text = render()
    if "--check" in sys.argv:
        if not SNAPSHOT.exists() or SNAPSHOT.read_text(encoding="utf-8") != text:
            raise SystemExit("clients/python/api.txt is stale; run python scripts/api_snapshot.py and commit it")
        return
    SNAPSHOT.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
