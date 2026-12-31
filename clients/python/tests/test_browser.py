from __future__ import annotations

import asyncio
import os
import signal
import subprocess
import sys
import time
from pathlib import Path
from typing import Any

import pytest

import eoka
from eoka import BrowserOwnership, Code, EokaError, ErrorClass, RequestState, connect, launch

from .conftest import Fake


def _alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
    except ProcessLookupError:
        return False
    try:
        with open(f"/proc/{pid}/stat", encoding="utf-8") as handle:
            return handle.read().split(") ", 1)[1][0] != "Z"
    except FileNotFoundError:
        return True


async def _gone(pid: int, within: float = 5.0) -> bool:
    deadline = time.monotonic() + within
    while time.monotonic() < deadline:
        if not _alive(pid):
            return True
        await asyncio.sleep(0.02)
    return False


async def test_launch_handshakes_before_the_browser_and_close_uses_shutdown(fake: Fake) -> None:
    async with launch(server_path=fake.path) as browser:
        assert browser.server_info.server_version == "fake-server"
        assert browser.session_info.ownership == BrowserOwnership.OWNED
        assert browser.session_info.browser_version == "Chrome/156.0.0.0"
        pid = fake.pid()
    assert fake.methods() == ["server.hello", "browser.launch", "server.shutdown", "exit"]
    assert fake.requests("server.hello")[0]["params"] == {"protocol": {"major": 4, "minor": 0}}
    assert fake.requests("browser.launch")[0]["params"] == {"headless": True, "sandbox": True}
    assert browser.closed
    assert await _gone(pid)


async def test_launch_sends_options_in_wire_form(fake: Fake, tmp_path: Path) -> None:
    chrome = tmp_path / "chrome"
    browser = await launch(
        server_path=fake.path,
        executable_path=chrome,
        headless=False,
        sandbox=False,
        viewport=(640, 360),
        device_scale_factor=2,
        proxy="http://user:secret@127.0.0.1:8080",
        extra_args=["--lang=en-US"],
    )
    await browser.close()
    params = fake.requests("browser.launch")[0]["params"]
    assert params["executablePath"] == str(chrome)
    assert params["headless"] is False
    assert params["sandbox"] is False
    assert params["viewportWidth"] == 640
    assert params["viewportHeight"] == 360
    assert params["deviceScaleFactor"] == 2
    assert params["extraArgs"] == ["--lang=en-US"]
    assert "secret" in str(params["proxy"])


@pytest.mark.parametrize(
    "options",
    [
        {"executable_path": "relative/chrome"},
        {"viewport": (0, 100)},
        {"proxy": "ftp://example.com"},
        {"default_timeout": 0},
        {"device_scale_factor": -1},
    ],
)
async def test_invalid_launch_options_fail_before_anything_starts(fake: Fake, options: dict[str, object]) -> None:
    untyped: Any = launch
    with pytest.raises(EokaError) as caught:
        await untyped(server_path=fake.path, **options)
    assert caught.value.code == Code.INVALID_PARAMS
    assert caught.value.not_sent
    assert fake.methods() == []


@pytest.mark.parametrize(
    ("hello", "needle"),
    [
        ({"error": {"code": "UnknownMethod", "message": "server.hello"}}, "does not speak sidecar protocol 4.0"),
        ({"result": {"protocol": {"major": 5, "minor": 0}}}, "invalid server.hello reply"),
    ],
)
async def test_incompatible_servers_are_refused_and_stopped(fake: Fake, hello: dict[str, object], needle: str) -> None:
    fake.on("server.hello", hello)
    with pytest.raises(EokaError) as caught:
        await launch(server_path=fake.path)
    assert caught.value.code == Code.PROTOCOL_MISMATCH
    assert needle in str(caught.value)
    assert "browser.launch" not in fake.methods()
    assert await _gone(fake.pid())


async def test_failed_launch_keeps_the_error_and_cleans_up(fake: Fake) -> None:
    fake.on("browser.launch", {"error": {"code": "InvalidParams", "message": "no chrome", "data": {"detail": {"code": "chrome_not_found"}}}})
    with pytest.raises(EokaError) as caught:
        await launch(server_path=fake.path)
    assert caught.value.code == Code.CHROME_NOT_FOUND
    assert caught.value.error_class == ErrorClass.INVALID_PARAMS
    assert fake.methods()[-2:] == ["server.shutdown", "exit"]


async def test_connect_is_borrowed_and_refuses_owned_metadata(fake: Fake) -> None:
    endpoint = "ws://127.0.0.1:9222/devtools/browser/fixture"
    async with connect(endpoint, server_path=fake.path) as browser:
        assert browser.session_info.ownership == BrowserOwnership.BORROWED
        tabs = await browser.tabs()
        assert [tab.id for tab in tabs] == ["P1"]
        assert await browser.page("P1").text() == "fixture text"
    assert fake.requests("browser.connect")[0]["params"] == {"wsEndpoint": endpoint}
    fake.on("browser.connect", {"result": {"ownership": "owned", "browserVersion": "Chrome/156"}})
    with pytest.raises(EokaError) as caught:
        await connect(endpoint, server_path=fake.path)
    assert caught.value.code == Code.PROTOCOL_MISMATCH
    with pytest.raises(EokaError):
        await connect("http://127.0.0.1:9222", server_path=fake.path)


async def test_close_is_shared_and_idempotent(fake: Fake) -> None:
    browser = await launch(server_path=fake.path)
    await asyncio.gather(browser.close(), browser.close())
    await browser.close()
    assert fake.methods().count("server.shutdown") == 1
    with pytest.raises(EokaError) as caught:
        await browser.tabs()
    assert caught.value.code == Code.SESSION_CLOSED
    assert caught.value.not_sent


async def test_stuck_shutdown_is_killed_after_the_grace(fake: Fake, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(eoka._browser, "CLOSE_GRACE", 0.5)
    fake.on("server.shutdown", {"hang": True})
    browser = await launch(server_path=fake.path)
    pid = fake.pid()
    with pytest.raises(EokaError) as caught:
        await browser.close()
    assert caught.value.code == Code.CLEANUP_UNCERTAIN
    assert await _gone(pid)


async def test_a_crashed_server_fails_pending_and_later_calls(fake: Fake) -> None:
    fake.on("text", {"exit": 3})
    browser = await launch(server_path=fake.path)
    page = browser.page("P1")
    with pytest.raises(EokaError) as caught:
        await page.text()
    assert caught.value.code == Code.SESSION_CLOSED
    assert caught.value.request_state == RequestState.MAY_HAVE_BEEN_SENT
    with pytest.raises(EokaError) as later:
        await page.text()
    assert later.value.code == Code.SESSION_CLOSED
    assert later.value.not_sent
    with pytest.raises(EokaError):
        await browser.close()


async def test_a_malformed_reply_ends_the_session(fake: Fake) -> None:
    fake.on("text", {"raw": "this is not json\n"})
    browser = await launch(server_path=fake.path)
    with pytest.raises(EokaError) as caught:
        await browser.page("P1").text()
    assert caught.value.error_class == ErrorClass.TRANSPORT
    assert "malformed" in str(caught.value)
    await browser.close()
    assert "eof" in fake.methods()


async def test_call_deadline_is_local_and_may_have_been_sent(fake: Fake) -> None:
    fake.on("text", {"hang": True})
    async with launch(server_path=fake.path) as browser:
        started = time.monotonic()
        with pytest.raises(EokaError) as caught:
            await browser.page("P1").text(timeout=0.2)
        assert time.monotonic() - started < 2
        assert caught.value.code == Code.DEADLINE_EXCEEDED
        assert caught.value.request_state == RequestState.MAY_HAVE_BEEN_SENT
        assert await browser.page("P1").content() == "fixture text"
    hung = fake.requests("text")[0]
    cancels = fake.requests("requests.cancel")
    assert [entry["params"] for entry in cancels] == [{"requestId": hung["id"]}]


async def test_new_page_and_missing_capability(fake: Fake) -> None:
    async with launch(server_path=fake.path) as browser:
        page = await browser.new_page()
        assert page.id == "P1"
        assert page.supports("eval")
        assert not page.supports("no.such.method")


async def test_new_page_on_a_lost_server_raises_an_eoka_error(fake: Fake) -> None:
    fake.on("actions.perform", {"exit": 3})
    browser = await launch(server_path=fake.path)
    with pytest.raises(EokaError) as caught:
        await browser.new_page("https://example.com/")
    assert caught.value.code == Code.SESSION_CLOSED
    assert caught.value.request_state == RequestState.MAY_HAVE_BEEN_SENT
    with pytest.raises(EokaError):
        await browser.close()


async def test_new_page_keeps_a_cleanup_failure_of_a_live_session(fake: Fake) -> None:
    fake.on("actions.perform", {"error": {"code": "Internal", "message": "no"}})
    fake.on("browser.close_tab", {"error": {"code": "Internal", "message": "stuck"}})
    async with launch(server_path=fake.path) as browser:
        with pytest.raises(BaseExceptionGroup):
            await browser.new_page("https://example.com/")


async def test_half_an_emoji_is_refused_as_invalid_params(fake: Fake) -> None:
    async with launch(server_path=fake.path) as browser:
        page = await browser.new_page()
        with pytest.raises(EokaError) as caught:
            await page.evaluate("x => x", "\ud83d")
        assert caught.value.code == Code.INVALID_PARAMS
        assert caught.value.not_sent
        assert await page.evaluate("x => x", "é") == 2


SCRIPT = """
import asyncio, os, signal, sys
sys.path.insert(0, {src!r})
import eoka

async def main():
    browser = await eoka.launch(server_path={path!r})
    print("ready", flush=True)
    os.kill(os.getpid(), signal.SIGKILL)

asyncio.run(main())
"""


@pytest.mark.skipif(sys.platform == "win32", reason="SIGKILL")
def test_the_server_exits_when_its_owner_is_killed(fake: Fake, tmp_path: Path) -> None:
    src = str(Path(__file__).resolve().parents[1] / "src")
    script = tmp_path / "owner.py"
    script.write_text(SCRIPT.format(src=src, path=str(fake.path)), encoding="utf-8")
    owner = subprocess.run([sys.executable, str(script)], capture_output=True, text=True, timeout=30, check=False)
    assert owner.returncode == -signal.SIGKILL
    assert "ready" in owner.stdout
    pid = fake.pid()
    assert asyncio.run(_gone(pid))
    assert "eof" in fake.methods()


async def test_a_server_on_path_must_match_the_pinned_version(fake: Fake, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setenv("PATH", str(fake.directory) + os.pathsep + os.environ.get("PATH", ""))
    with pytest.raises(EokaError) as caught:
        await launch(auto_download=False)
    assert caught.value.code == Code.PROTOCOL_MISMATCH
    assert f"not the pinned {eoka.__version__}" in str(caught.value)
    monkeypatch.setenv("EOKA_FAKE_VERSION", eoka.__version__)
    async with launch(auto_download=False) as browser:
        assert browser.server_info.server_version == eoka.__version__
