from __future__ import annotations

import dataclasses
import enum
import inspect
import subprocess
import sys
import typing
from pathlib import Path
from typing import Any

import pytest

import eoka
from eoka import ops, sync

ROOT = Path(__file__).resolve().parents[1]


def _public(module: Any) -> list[tuple[str, Any]]:
    names = getattr(module, "__all__", None) or [name for name in vars(module) if not name.startswith("_")]
    return [(name, getattr(module, name)) for name in names]


def _undocumented(owner: type) -> list[str]:
    missing: list[str] = []
    for name, value in vars(owner).items():
        if name.startswith("_") and name not in ("__init__", "__enter__", "__aenter__"):
            continue
        if isinstance(value, property | staticmethod | classmethod) or inspect.isfunction(value):
            function = value.fget if isinstance(value, property) else getattr(value, "__func__", value)
            if name == "__init__" and dataclasses.is_dataclass(owner):
                continue
            if not inspect.getdoc(function):
                missing.append(f"{owner.__name__}.{name}")
    return missing


def test_all_is_sorted_and_complete() -> None:
    assert eoka.__all__ == sorted(eoka.__all__)
    for name in eoka.__all__:
        assert hasattr(eoka, name), name


@pytest.mark.parametrize("module", [eoka, sync, ops], ids=["eoka", "eoka.sync", "eoka.ops"])
def test_every_export_and_member_is_documented(module: Any) -> None:
    missing: list[str] = []
    for name, value in _public(module):
        if inspect.ismodule(value) or name == "__version__":
            continue
        if inspect.isclass(value) or inspect.isfunction(value):
            if value.__module__.startswith("eoka") and not inspect.getdoc(value):
                missing.append(name)
            if inspect.isclass(value) and value.__module__.startswith("eoka"):
                missing.extend(_undocumented(value))
    assert missing == []


def test_dataclass_fields_and_enum_members_are_documented() -> None:
    sources: dict[str, str] = {}
    missing: list[str] = []
    for name, value in _public(eoka):
        if not inspect.isclass(value) or not value.__module__.startswith("eoka."):
            continue
        module = value.__module__
        source = sources.setdefault(module, inspect.getsource(sys.modules[module]))
        fields = [item.name for item in dataclasses.fields(value)] if dataclasses.is_dataclass(value) else []
        if issubclass(value, enum.Enum):
            fields = [member.name for member in value]
        for field_name in fields:
            body = inspect.getsource(value)
            marker = f"    {field_name}"
            index = body.find(marker)
            after = body[index:].split("\n", 2)
            if index < 0 or len(after) < 2 or not after[1].strip().startswith('"""'):
                missing.append(f"{name}.{field_name}")
        del source
    assert missing == []


def test_api_snapshot_is_current() -> None:
    result = subprocess.run([sys.executable, str(ROOT / "scripts" / "api_snapshot.py"), "--check"], capture_output=True, text=True, check=False)
    assert result.returncode == 0, result.stderr


def test_sync_module_is_generated() -> None:
    result = subprocess.run([sys.executable, str(ROOT / "scripts" / "generate_sync.py"), "--check"], capture_output=True, text=True, check=False)
    assert result.returncode == 0, result.stdout + result.stderr


def test_version_is_the_package_version() -> None:
    pyproject = (ROOT / "pyproject.toml").read_text(encoding="utf-8")
    assert f'version = "{eoka.__version__}"' in pyproject


def test_generated_ops_fields_and_arguments_are_documented() -> None:
    missing: list[str] = []
    for name, value in vars(ops).items():
        if not inspect.isclass(value) or value.__module__ != ops.__name__ or name.startswith("_"):
            continue
        try:
            body = inspect.getsource(value)
        except (OSError, TypeError):
            continue
        if typing.is_typeddict(value):
            lines = body.splitlines()
            for field_name in value.__annotations__:
                index = next((number for number, line in enumerate(lines) if line.startswith(f"    {field_name}: ")), None)
                if index is None or index + 1 >= len(lines) or not lines[index + 1].strip().startswith('"""'):
                    missing.append(f"{name}.{field_name}")
        for member_name, member in vars(value).items():
            if inspect.isfunction(member) and not member_name.startswith("_"):
                doc = inspect.getdoc(member) or ""
                for parameter in list(inspect.signature(member).parameters)[1:]:
                    if f"{parameter}:" not in doc:
                        missing.append(f"{name}.{member_name}({parameter})")
    assert missing == []
