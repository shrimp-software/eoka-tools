import json
import sys
from pathlib import Path

SYMBOL = {"pass": "✅", "fail": "❌", "blocked": "⛔", "challenge": "🧩", "empty": "▫️", "error": "⚠️", "unreadable": "❔"}


def _rate(bucket):
    if not bucket or not bucket["scored"]:
        return "–"
    return f"{bucket['pass']}/{bucket['scored']}"


def _configs(record):
    return list(record["totals"].keys())


def render_totals(record):
    lines = ["config                     detectors  protected  errors"]
    for key, cell in record["totals"].items():
        errors = sum(b["errors"] for b in cell.values())
        lines.append(f"{key:26} {_rate(cell.get('detector')):10} {_rate(cell.get('protected')):10} {errors}")
    return "\n".join(lines)


def headless_cost(record):
    by_key = {(e["driver"], e["mode"], e["site"]): e for e in record["results"]}
    findings = {}
    for driver, mode, site in by_key:
        if mode != "headless":
            continue
        headed = by_key.get((driver, "headed", site))
        headless = by_key[(driver, mode, site)]
        if not headed:
            continue
        a, b = headless["verdict"], headed["verdict"]
        if a == b or "error" in (a, b):
            continue
        bucket = findings.setdefault(driver, {"headless_only": [], "headed_only": [], "other": []})
        if b == "pass" and a != "pass":
            bucket["headed_only"].append(site)
        elif a == "pass" and b != "pass":
            bucket["headless_only"].append(site)
        else:
            bucket["other"].append(f"{site} ({a} vs {b})")
    return findings


def render_run(record):
    out = [f"# Real-world stealth run {record['started_at']}", ""]
    out.append(f"Runner `{record['runner']}`, {record.get('chrome') or 'Chrome unknown'}, commit `{(record.get('commit') or 'local')[:12]}`.")
    for name, version in record["drivers"].items():
        out.append(f"- {name}: {version}")
    out += ["", "| config | detectors passed | protected sites passed | errors |", "|---|---|---|---|"]
    for key, cell in record["totals"].items():
        errors = sum(b["errors"] for b in cell.values())
        out.append(f"| {key} | {_rate(cell.get('detector'))} | {_rate(cell.get('protected'))} | {errors} |")
    cost = headless_cost(record)
    out += ["", "## Headless vs headed", ""]
    if not cost:
        out.append("No site changed verdict between headless and headed.")
    for driver, bucket in cost.items():
        if bucket["headed_only"]:
            out.append(f"- **{driver}**: passes only headed on {', '.join(bucket['headed_only'])}")
        if bucket["headless_only"]:
            out.append(f"- **{driver}**: passes only headless on {', '.join(bucket['headless_only'])}")
        if bucket["other"]:
            out.append(f"- **{driver}**: other differences: {', '.join(bucket['other'])}")
    configs = _configs(record)
    out += ["", "## Sites", "", "| site | vendor | " + " | ".join(configs) + " |", "|---|---|" + "---|" * len(configs)]
    cells = {}
    order = []
    for entry in record["results"]:
        if entry["site"] not in cells:
            order.append(entry["site"])
            cells[entry["site"]] = {"vendor": entry.get("vendor") or "", "by": {}}
        reason = entry.get("reason") or ""
        mark = SYMBOL.get(entry["verdict"], entry["verdict"])
        if entry.get("challenged"):
            mark += "🧩"
        cells[entry["site"]]["by"][f"{entry['driver']}/{entry['mode']}"] = f"{mark} {reason[:40]}".strip()
    for site in order:
        row = cells[site]
        out.append(f"| {site} | {row['vendor']} | " + " | ".join(row["by"].get(c, "") for c in configs) + " |")
    out += ["", "✅ pass · ❌ detector flagged · ⛔ blocked (HTTP error) · 🧩 challenge page (✅🧩 passed after a challenge) · ▫️ near-empty page · ⚠️ infrastructure error · ❔ detector result not found", ""]
    return "\n".join(out)


def render_history(lines, limit=30):
    runs = [json.loads(line) for line in lines if line.strip()][-limit:]
    if not runs:
        return "# Real-world scoreboard\n\nNo runs yet.\n"
    configs = []
    for run in runs:
        for key in run["totals"]:
            if key not in configs:
                configs.append(key)
    out = ["# Real-world scoreboard", "", "Passes per run, newest first: detectors / protected sites. Errors are excluded from the denominator.", ""]
    out.append("| run | runner | " + " | ".join(configs) + " |")
    out.append("|---|---|" + "---|" * len(configs))
    for run in reversed(runs):
        cells = []
        for key in configs:
            cell = run["totals"].get(key)
            cells.append(f"{_rate(cell.get('detector'))} / {_rate(cell.get('protected'))}" if cell else "")
        out.append(f"| {run['started_at'][:16]} | {run['runner']} | " + " | ".join(cells) + " |")
    latest, previous = runs[-1], runs[-2] if len(runs) > 1 else None
    if previous:
        changed = [k for k, v in latest["verdicts"].items() if previous["verdicts"].get(k) not in (None, v)]
        out += ["", "## Changed since the previous run", ""]
        out += [f"- {k}: {previous['verdicts'][k]} → {latest['verdicts'][k]}" for k in sorted(changed)] or ["Nothing changed."]
    out.append("")
    return "\n".join(out)


if __name__ == "__main__":
    print(render_history(Path(sys.argv[1]).read_text().splitlines()))
