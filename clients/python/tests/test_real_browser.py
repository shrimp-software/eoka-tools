from __future__ import annotations

import asyncio
import os
import signal
import subprocess
import sys
import threading
import time
from collections.abc import Iterator
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest

import eoka
from eoka import Code, ErrorClass, InputMode, OperationError, css, expect_text, expect_text_contains, expect_url_contains, expect_value, label, role, sync

SERVER = os.environ.get("EOKA_RELIABILITY_SERVER")
CHROME = os.environ.get("EOKA_RELIABILITY_CHROME") or None
SANDBOX = os.environ.get("EOKA_TEST_NO_SANDBOX") != "1"

pytestmark = pytest.mark.skipif(not SERVER, reason="set EOKA_RELIABILITY_SERVER (and EOKA_RELIABILITY_CHROME) for real-browser tests")

PAGE = b"""<!doctype html><title>Fixture</title>
<label>Name<input id=name oninput="events++"></label>
<select id=size><option value=s>Small</option><option value=l>Large</option></select>
<button onclick="document.querySelector('#status').textContent='Saved '+document.querySelector('#name').value">Save</button>
<a href="/done">Finish</a>
<button id=ask onclick="window.answer = prompt('Name?')">Ask</button>
<p id=status></p><script>window.events=0</script>"""


class Handler(BaseHTTPRequestHandler):
    def do_GET(self) -> None:
        body = PAGE if self.path == "/" else b"<title>Done</title><p id=done>done</p>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, format: str, *args: object) -> None:
        return


@pytest.fixture(scope="module")
def site() -> Iterator[str]:
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    yield f"http://127.0.0.1:{server.server_address[1]}"
    server.shutdown()
    server.server_close()


async def test_actions_reads_and_errors_against_chrome(site: str) -> None:
    async with eoka.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = await browser.new_page(site + "/")
        assert await page.title() == "Fixture"
        await page.fill(css("#name"), "aé😀")
        assert await page.evaluate("() => window.events") == 3
        await page.fill(css("#name"), "bulk", mode=InputMode.BULK)
        assert await page.evaluate("() => window.events") == 4
        await page.fill(label("Name"), "Ada")
        receipt = await page.click(role("button", name="Save"), expect=expect_text(css("#status"), "Saved Ada"))
        assert receipt.outcome == eoka.Outcome.VERIFIED_COMPLETE
        await page.select("css:#size", "l")
        assert await page.evaluate("() => document.querySelector('#size').value") == "l"
        observation = await page.observe()
        assert any(control.role == "textbox" for control in observation.controls)
        result = await page.step(eoka.Fill(observation.controls[0].target, "Bob"))
        assert result.status == eoka.StepStatus.VERIFIED_COMPLETE
        with pytest.raises(OperationError) as caught:
            await page.click("css:#missing", expect=expect_text("css:#status", "never"), timeout=3, missing_target=0.5)
        assert caught.value.code == Code.TARGET_UNAVAILABLE
        assert not caught.value.uncertain
        await page.click("text:Finish", expect=expect_url_contains("/done"))
        assert (await page.url()).endswith("/done")
        assert (await page.screenshot())[:8] == b"\x89PNG\r\n\x1a\n"


def test_sync_client_against_chrome(site: str) -> None:
    with sync.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = browser.new_page(site + "/")
        page.fill("label:Name", "Sync")
        page.click("role:button:Save", expect=expect_text("css:#status", "Saved Sync"))
        assert page.get_text("css:#status") == "Saved Sync"
        assert [tab.title for tab in browser.tabs()] == ["Fixture"]


async def test_a_dialog_blocks_the_tab_until_it_is_answered(site: str) -> None:
    async with eoka.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = await browser.new_page(site + "/")
        with pytest.raises(OperationError) as opened:
            await page.click("css:#ask", expect=expect_text("css:#status", "never"), timeout=5)
        assert opened.value.code == Code.DIALOG_OPEN
        assert opened.value.uncertain
        with pytest.raises(eoka.EokaError) as blocked:
            await page.title()
        assert blocked.value.error_class == ErrorClass.DIALOG_OPEN
        blocker = blocked.value.blocker
        assert blocker is not None
        assert blocker.dialog_type == "prompt"
        assert blocker.message == "Name?"
        assert "dialog_accept(prompt_text=" in str(blocked.value)
        await page.ops.dialog_accept(prompt_text="Ada")
        assert await page.evaluate("() => window.answer") == "Ada"


async def test_a_lost_reply_is_uncertain_and_recovered(site: str, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr("eoka._page.SERVER_GRACE", 0.5)
    async with eoka.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = await browser.new_page(site + "/")
        operation_id = eoka.new_operation_id()
        with monkeypatch.context() as replies:
            replies.setattr(browser._session.transport, "_handle", lambda line: None)
            with pytest.raises(OperationError) as lost:
                await page.fill("css:#name", "Lin", timeout=5, operation_id=operation_id)
        assert lost.value.uncertain
        assert not lost.value.not_sent
        assert lost.value.operation_id == operation_id
        recovered = await browser.wait_operation(operation_id)
        assert recovered.outcome == eoka.Outcome.VERIFIED_COMPLETE
        await page.wait_until(expect_value("css:#name", "Lin"), timeout=2)


async def test_a_cancelled_or_timed_out_wait_frees_the_page(site: str) -> None:
    async with eoka.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = await browser.new_page(site + "/")
        waiting = asyncio.create_task(page.wait_for("#never", timeout=20))
        await asyncio.sleep(0.3)
        waiting.cancel()
        with pytest.raises(asyncio.CancelledError):
            await waiting
        started = time.monotonic()
        assert await page.title() == "Fixture"
        assert time.monotonic() - started < 3
        with pytest.raises(eoka.EokaError) as late:
            await page.evaluate("() => new Promise(() => {})", timeout=0.5)
        assert late.value.code == Code.DEADLINE_EXCEEDED
        started = time.monotonic()
        assert await page.title() == "Fixture"
        assert time.monotonic() - started < 3


class SlowHandler(Handler):
    lock = threading.Lock()
    active = 0
    peak = 0

    def do_GET(self) -> None:
        if self.path.startswith("/slow"):
            with self.lock:
                SlowHandler.active += 1
                SlowHandler.peak = max(self.peak, self.active)
            time.sleep(0.5)
            with self.lock:
                SlowHandler.active -= 1
        super().do_GET()


@pytest.fixture
def slow_site() -> Iterator[str]:
    SlowHandler.active = SlowHandler.peak = 0
    server = ThreadingHTTPServer(("127.0.0.1", 0), SlowHandler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_address[1]}"
    server.shutdown()
    server.server_close()


async def test_fetches_of_one_page_run_together(slow_site: str) -> None:
    async with eoka.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = await browser.new_page(slow_site + "/")
        await page.wait_for("#status")
        fetches = asyncio.gather(*(page.fetch(f"{slow_site}/slow?{index}") for index in range(5)))
        title, replies = await asyncio.gather(page.title(), fetches)
        assert title == "Fixture"
        assert [reply.status for reply in replies] == [200] * 5
        assert SlowHandler.peak == 5


async def test_a_wait_runs_beside_the_click_that_satisfies_it(slow_site: str) -> None:
    async with eoka.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = await browser.new_page(slow_site + "/")
        await page.wait_for("#status")
        _, receipt = await asyncio.gather(
            page.wait_for_text("Saved", timeout=20),
            page.click(role("button", name="Save"), expect=expect_text_contains(css("#status"), "Saved")),
        )
        assert receipt.outcome == eoka.Outcome.VERIFIED_COMPLETE


async def test_evaluations_that_wait_run_together_and_start_in_order(slow_site: str) -> None:
    async with eoka.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = await browser.new_page(slow_site + "/")
        await page.wait_for("#status")
        slow = "async index => { (window.order ??= []).push(index); return (await fetch(`/slow?${index}`)).status; }"
        assert await asyncio.gather(*(page.evaluate(slow, index) for index in range(5))) == [200] * 5
        assert await page.evaluate("() => window.order") == [0, 1, 2, 3, 4]
        assert SlowHandler.peak == 5


@pytest.mark.skipif(sys.platform == "win32", reason="uses pkill")
async def test_a_killed_chrome_is_browser_lost(site: str) -> None:
    async with eoka.launch(server_path=SERVER, executable_path=CHROME, sandbox=SANDBOX) as browser:
        page = await browser.new_page(site + "/")
        killer = await asyncio.create_subprocess_exec("pkill", "-KILL", "-P", str(browser._process.process.pid))
        assert await killer.wait() == 0
        deadline = time.monotonic() + 10
        code = None
        while code != Code.BROWSER_LOST and time.monotonic() < deadline:
            try:
                await page.title()
            except eoka.EokaError as error:
                code = error.code
            await asyncio.sleep(0.05)
        assert code == Code.BROWSER_LOST
        with pytest.raises(eoka.EokaError) as again:
            await browser.new_page(site + "/")
        assert again.value.code == Code.BROWSER_LOST


OWNER = """
import asyncio, os, signal, sys
sys.path.insert(0, {src!r})
import eoka

async def main():
    browser = await eoka.launch(server_path={server!r}, executable_path={chrome!r}, sandbox={sandbox!r})
    await browser.new_page("about:blank")
    print(browser._process.process.pid, flush=True)
    os.kill(os.getpid(), signal.SIGKILL)

asyncio.run(main())
"""


def _descendants(pid: int) -> set[int]:
    found: set[int] = set()
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit():
            continue
        try:
            fields = (entry / "stat").read_text().rsplit(") ", 1)[1].split()
        except OSError:
            continue
        if int(fields[2]) == pid or int(fields[1]) == pid:
            found.add(int(entry.name))
    return found


@pytest.mark.skipif(not sys.platform.startswith("linux"), reason="reads /proc")
def test_killing_the_owner_leaves_no_server_or_chrome(tmp_path: Path) -> None:
    script = tmp_path / "owner.py"
    src = str(Path(__file__).resolve().parents[1] / "src")
    script.write_text(OWNER.format(src=src, server=SERVER, chrome=CHROME, sandbox=SANDBOX), encoding="utf-8")
    owner = subprocess.Popen([sys.executable, str(script)], stdout=subprocess.PIPE, text=True)
    assert owner.stdout is not None
    with owner.stdout:
        server = int(owner.stdout.readline())
        group = os.getpgid(server)
        assert owner.wait(60) == -signal.SIGKILL
    deadline = time.monotonic() + 20
    while time.monotonic() < deadline and _descendants(group):
        time.sleep(0.1)
    assert _descendants(group) == set()
