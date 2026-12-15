"""Track product prices: ``python price_tracker.py URL... [--below PRICE]``.

Each run opens every product page, reads its name, price and stock without
selectors, appends them to prices.json and prints what changed.
"""

from __future__ import annotations

import argparse
import json
import sys
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import urlsplit

from eoka import EokaError, sync

PRODUCT = {
    "type": "object",
    "properties": {
        "name": {"type": "string"},
        "price": {"type": "number"},
        "availability": {"type": "string"},
    },
}


def read_product(page: sync.Page, url: str) -> dict:
    page.goto(url)
    landed = page.url()
    if urlsplit(landed).path.rstrip("/") != urlsplit(url).path.rstrip("/"):
        raise ValueError(f"redirected to {landed}")
    found = page.extract(schema=PRODUCT)
    product = found.get("data") or {}
    if not isinstance(product.get("price"), (int, float)):
        raise ValueError("no price on the page")
    return product


def describe(product: dict, previous: dict | None) -> str:
    line = f"{product.get('name', '?')[:48]:48} {product['price']:>9.2f}  {product.get('availability', '')}"
    if previous and previous["price"] != product["price"]:
        change = (product["price"] - previous["price"]) / previous["price"] * 100
        line += f"  (was {previous['price']:.2f}, {change:+.1f}%)"
    return line


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("urls", nargs="+", help="product pages to check")
    parser.add_argument("--below", type=float, help="alert when a price drops below this")
    parser.add_argument("--history", type=Path, default=Path("prices.json"))
    args = parser.parse_args()

    history = json.loads(args.history.read_text()) if args.history.exists() else {}
    now = datetime.now(timezone.utc).isoformat(timespec="seconds")
    alerts = []
    failed = 0
    with sync.launch() as browser:
        page = browser.new_page()
        for url in args.urls:
            try:
                product = read_product(page, url)
            except (EokaError, ValueError) as error:
                print(f"{url}: {error}", file=sys.stderr)
                failed += 1
                continue
            seen = history.setdefault(url, [])
            print(describe(product, seen[-1] if seen else None))
            if args.below is not None and product["price"] < args.below:
                alerts.append(f"{product.get('name', url)} is {product['price']:.2f}, below {args.below:.2f}: {url}")
            seen.append({"at": now, **product})
    args.history.write_text(json.dumps(history, indent=2) + "\n")
    for alert in alerts:
        print("ALERT", alert)
    return 2 if failed else 1 if alerts else 0


if __name__ == "__main__":
    sys.exit(main())
