from __future__ import annotations

import os
import threading
from collections.abc import Iterator
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

import eoka
from eoka import Code, InputMode, OperationError, css, expect_text, expect_url_contains, label, role, sync

SERVER = os.environ.get("EOKA_RELIABILITY_SERVER")
CHROME = os.environ.get("EOKA_RELIABILITY_CHROME") or None
SANDBOX = os.environ.get("EOKA_TEST_NO_SANDBOX") != "1"

pytestmark = pytest.mark.skipif(not SERVER, reason="set EOKA_RELIABILITY_SERVER (and EOKA_RELIABILITY_CHROME) for real-browser tests")

PAGE = b"""<!doctype html><title>Fixture</title>
<label>Name<input id=name oninput="events++"></label>
<select id=size><option value=s>Small</option><option value=l>Large</option></select>
<button onclick="document.querySelector('#status').textContent='Saved '+document.querySelector('#name').value">Save</button>
<a href="/done">Finish</a>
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
