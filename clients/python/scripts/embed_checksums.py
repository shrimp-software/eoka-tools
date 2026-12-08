from __future__ import annotations

import re
import sys
from pathlib import Path

TARGET = Path(__file__).resolve().parents[1] / "src" / "eoka" / "_release.py"
ASSETS = ("eoka-server-linux-amd64", "eoka-server-linux-arm64", "eoka-server-darwin-amd64", "eoka-server-darwin-arm64", "eoka-server-windows-amd64.exe")


def parse(text: str) -> dict[str, str]:
    sums: dict[str, str] = {}
    for line in text.splitlines():
        parts = line.split()
        if len(parts) == 2 and re.fullmatch(r"[0-9a-f]{64}", parts[0]):
            sums[parts[1].lstrip("*")] = parts[0]
    missing = [asset for asset in ASSETS if asset not in sums]
    if missing:
        raise SystemExit(f"SHA256SUMS lacks {', '.join(missing)}")
    return {asset: sums[asset] for asset in ASSETS}


def render(sums: dict[str, str]) -> str:
    lines = ["SERVER_SHA256: dict[str, str] = {"]
    lines += [f'    "{asset}": "{digest}",' for asset, digest in sums.items()]
    lines.append("}")
    return "\n".join(lines) + "\n"


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: embed_checksums.py SHA256SUMS")
    TARGET.write_text(render(parse(Path(sys.argv[1]).read_text(encoding="utf-8"))), encoding="utf-8")


if __name__ == "__main__":
    main()
