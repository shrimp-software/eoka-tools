"""Launch Chrome, run verified actions, handle a failure and recover an uncertain action.

Run with ``python examples/verified_actions.py``. It serves its own page on 127.0.0.1,
so it needs no network. Set ``EOKA_SERVER_BIN`` or ``EOKA_CHROME_PATH`` to pick the
binaries; ``EOKA_NO_SANDBOX=1`` runs Chrome without its sandbox (some containers).
"""

from __future__ import annotations

import asyncio
import os
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import eoka
from eoka import Code, OperationError, OperationState, Outcome, expect_text, expect_url_contains, label, role

FORM = b"""<!doctype html><title>Signup</title>
<label>Email<input id=email></label>
<button onclick="setTimeout(() => document.querySelector('#status').textContent = 'Saved ' + document.querySelector('#email').value, 300)">Save</button>
<a href="/done">Continue</a>
<p id=status></p>"""


class Site(BaseHTTPRequestHandler):
    def do_GET(self) -> None:
        body = FORM if self.path == "/" else b"<title>Done</title><h1>Done</h1>"
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, format: str, *args: object) -> None:
        return


async def main() -> None:
    server = ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    site = f"http://127.0.0.1:{server.server_address[1]}"
    try:
        async with eoka.launch(sandbox=os.environ.get("EOKA_NO_SANDBOX") != "1") as browser:
            page = await browser.new_page(site + "/")

            await page.fill(label("Email"), "ada@example.com")
            receipt = await page.click(role("button", name="Save"), expect=expect_text("css:#status", "Saved ada@example.com"))
            print(f"save verified in {receipt.elapsed:.2f}s")

            try:
                await page.click("text:Delete account", expect=expect_text("css:#status", "Deleted"), timeout=3, missing_target=1)
            except OperationError as error:
                print(f"{error.code}: nothing was clicked (uncertain={error.uncertain}); hint: {error.hint}")

            try:
                await page.click("text:Continue", expect=expect_text("css:#status", "never shown"), timeout=2)
            except OperationError as error:
                if error.code == Code.TARGET_UNAVAILABLE or not error.uncertain:
                    raise
                record = await browser.wait_operation(error.operation_id)
                landed = record.state == OperationState.FINISHED and record.outcome != Outcome.NOT_DISPATCHED
                print(f"the click was dispatched: {landed}; now at {await page.url()}")
                await page.wait_until(expect_url_contains("/done"))
                print("recovered without clicking twice:", await page.title())
    finally:
        server.shutdown()
        server.server_close()


if __name__ == "__main__":
    asyncio.run(main())
