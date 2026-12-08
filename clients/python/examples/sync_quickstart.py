"""The synchronous API: ``python examples/sync_quickstart.py [url]``."""

from __future__ import annotations

import os
import sys

from eoka import EokaError, expect_document_ready, sync


def main(url: str) -> None:
    with sync.launch(sandbox=os.environ.get("EOKA_NO_SANDBOX") != "1") as browser:
        page = browser.new_page(url, expect=expect_document_ready())
        print(page.title())
        for control in page.observe(max_controls=10).controls:
            print(f"  {control.role:10} {control.name[:40]:40} {control.target}")
        try:
            print(page.get_text("h1"))
        except EokaError as error:
            print("no heading:", error.code)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else "https://example.com")
