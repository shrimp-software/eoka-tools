from __future__ import annotations

import asyncio
import inspect
import json
import os
import stat
import sys
from pathlib import Path
from typing import Any

import pytest

HERE = Path(__file__).resolve().parent
TEST_TIMEOUT = 60


@pytest.hookimpl(tryfirst=True)
def pytest_pyfunc_call(pyfuncitem: pytest.Function) -> bool | None:
    if not inspect.iscoroutinefunction(pyfuncitem.obj):
        return None
    arguments = {name: pyfuncitem.funcargs[name] for name in pyfuncitem._fixtureinfo.argnames}

    async def bounded() -> None:
        async with asyncio.timeout(TEST_TIMEOUT):
            await pyfuncitem.obj(**arguments)

    asyncio.run(bounded())
    return True


class Fake:
    def __init__(self, directory: Path, monkeypatch: pytest.MonkeyPatch) -> None:
        self.directory = directory
        self.log = directory / "requests.jsonl"
        self.pid_file = directory / "server.pid"
        self.path = directory / "eoka-server"
        self.path.write_text(f'#!/bin/sh\nexec "{sys.executable}" -I "{HERE / "fake_server.py"}" "$@"\n', encoding="utf-8")
        self.path.chmod(self.path.stat().st_mode | stat.S_IXUSR)
        self._monkeypatch = monkeypatch
        self._script: dict[str, list[dict[str, Any]]] = {}
        monkeypatch.setenv("EOKA_FAKE_LOG", str(self.log))
        monkeypatch.setenv("EOKA_FAKE_PID_FILE", str(self.pid_file))
        monkeypatch.delenv("EOKA_CHROME_PATH", raising=False)
        monkeypatch.delenv("EOKA_SERVER_BIN", raising=False)
        self._apply()

    def on(self, method: str, *steps: dict[str, Any]) -> Fake:
        self._script[method] = list(steps)
        self._apply()
        return self

    def env(self, name: str, value: str) -> None:
        self._monkeypatch.setenv(name, value)

    def _apply(self) -> None:
        self._monkeypatch.setenv("EOKA_FAKE_SCRIPT", json.dumps(self._script))

    def requests(self, method: str | None = None) -> list[dict[str, Any]]:
        if not self.log.exists():
            return []
        entries = [json.loads(line) for line in self.log.read_text(encoding="utf-8").splitlines()]
        return [entry for entry in entries if method is None or entry["method"] == method]

    def methods(self) -> list[str]:
        return [entry["method"] for entry in self.requests()]

    def pid(self) -> int:
        return int(self.pid_file.read_text(encoding="utf-8"))


@pytest.fixture
def fake(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Fake:
    if os.name == "nt":
        pytest.skip("the fake server wrapper is a POSIX shell script")
    return Fake(tmp_path, monkeypatch)
