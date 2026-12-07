import argparse
import json
import os
import platform
import subprocess
import sys
import time
import traceback
from datetime import datetime, timezone
from pathlib import Path

import classify
import drivers

ROOT = Path(__file__).resolve().parent
POLL_SECONDS = 2.5
DEFAULT_SETTLE = 15


def load_sites(path, only):
    data = json.loads(Path(path).read_text())
    sites = []
    for kind in ("detectors", "protected"):
        for site in data.get(kind, []):
            site = dict(site, kind="detector" if kind == "detectors" else "protected")
            if not only or site["id"] in only:
                sites.append(site)
    return sites


def chrome_version(chrome):
    candidates = [chrome] if chrome else ["google-chrome", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"]
    for candidate in candidates:
        try:
            done = subprocess.run([str(candidate), "--version"], text=True, capture_output=True, timeout=30)
        except (OSError, subprocess.TimeoutExpired):
            continue
        if done.returncode == 0:
            return done.stdout.strip()
    return None


def probe_site(driver, site, settle_default):
    started = time.monotonic()
    settle = site.get("settle_s", settle_default)
    try:
        driver.open(site["url"])
    except drivers.DriverError as error:
        return {"verdict": "error", "reason": str(error)[:300]}, None, time.monotonic() - started
    deadline = time.monotonic() + settle
    challenged = False
    last_result, last_snapshot, errors = None, None, []
    while True:
        time.sleep(POLL_SECONDS)
        try:
            snapshot = driver.snapshot()
        except drivers.DriverError as error:
            errors.append(str(error)[:200])
            snapshot = None
        if snapshot is not None:
            result = classify.classify(snapshot, site)
            if result["verdict"] in ("challenge", "blocked"):
                challenged = True
            last_result, last_snapshot = result, snapshot
            if classify.settled(result, site):
                break
        if time.monotonic() >= deadline:
            break
    if last_result is None:
        last_result = {"verdict": "error", "reason": "; ".join(errors)[-300:] or "no snapshot"}
    last_result = dict(last_result, challenged=challenged and last_result["verdict"] == "pass")
    return last_result, last_snapshot, time.monotonic() - started


def compact(snapshot):
    if not snapshot:
        return None
    return {
        "url": snapshot.get("url"),
        "title": (snapshot.get("title") or "")[:200],
        "status": snapshot.get("status"),
        "text_length": snapshot.get("text_length"),
        "markers": snapshot.get("markers"),
        "frames": [f[:200] for f in (snapshot.get("frames") or [])[:5]],
        "text_head": (snapshot.get("text") or "")[:300],
        "webdriver": snapshot.get("webdriver"),
        "user_agent": snapshot.get("user_agent"),
    }


def run(args):
    sites = load_sites(args.sites, set(args.only or []))
    modes = args.modes
    output = Path(args.output)
    output.mkdir(parents=True, exist_ok=True)
    started_at = datetime.now(timezone.utc).isoformat(timespec="seconds")
    run_record = {
        "schema": 1,
        "started_at": started_at,
        "runner": args.runner_label or f"{platform.system()}-{platform.machine()}",
        "chrome": chrome_version(args.chrome),
        "commit": os.environ.get("GITHUB_SHA"),
        "drivers": {},
        "results": [],
    }
    for driver_name in args.drivers:
        for index, site in enumerate(sites):
            order = modes if index % 2 == 0 else list(reversed(modes))
            for mode in order:
                headless = mode == "headless"
                label = f"{driver_name}/{mode}"
                entry = {"driver": driver_name, "mode": mode, "site": site["id"], "kind": site["kind"], "vendor": site.get("vendor") or site.get("detector")}
                driver = None
                try:
                    driver = drivers.make(driver_name, headless, args)
                    run_record["drivers"].setdefault(driver_name, driver.version())
                    result, snapshot, seconds = probe_site(driver, site, args.settle)
                except Exception as error:
                    result, snapshot, seconds = {"verdict": "error", "reason": f"{type(error).__name__}: {error}"[:300]}, None, 0
                    if args.verbose:
                        traceback.print_exc()
                finally:
                    if driver is not None:
                        try:
                            driver.close()
                        except Exception:
                            pass
                entry.update(result)
                entry["seconds"] = round(seconds, 1)
                entry["page"] = compact(snapshot)
                if snapshot and snapshot.get("sannysoft"):
                    entry["page"]["sannysoft"] = snapshot["sannysoft"]
                run_record["results"].append(entry)
                print(f"{label:24} {site['id']:22} {result['verdict']:10} {result.get('reason', '')[:80]}", flush=True)
    run_record["finished_at"] = datetime.now(timezone.utc).isoformat(timespec="seconds")
    run_record["totals"] = totals(run_record["results"])
    (output / "results.json").write_text(json.dumps(run_record, indent=2) + "\n")
    if args.history:
        history = Path(args.history)
        history.parent.mkdir(parents=True, exist_ok=True)
        with history.open("a") as handle:
            handle.write(json.dumps(slim(run_record), separators=(",", ":")) + "\n")
    import summary

    (output / "summary.md").write_text(summary.render_run(run_record))
    print(summary.render_totals(run_record))
    return run_record


def totals(results):
    table = {}
    for entry in results:
        key = f"{entry['driver']}/{entry['mode']}"
        cell = table.setdefault(key, {})
        bucket = cell.setdefault(entry["kind"], {"pass": 0, "scored": 0, "errors": 0})
        if classify.counts_as_scored(entry):
            bucket["scored"] += 1
            bucket["pass"] += int(classify.counts_as_pass(entry))
        else:
            bucket["errors"] += 1
    return table


def slim(record):
    return {
        "started_at": record["started_at"],
        "runner": record["runner"],
        "chrome": record["chrome"],
        "commit": record["commit"],
        "drivers": record["drivers"],
        "totals": record["totals"],
        "verdicts": {f"{e['driver']}/{e['mode']}/{e['site']}": e["verdict"] for e in record["results"]},
    }


def main():
    parser = argparse.ArgumentParser(description="Real-world stealth scoreboard")
    parser.add_argument("--sites", default=str(ROOT / "sites.json"))
    parser.add_argument("--only", nargs="*", help="site ids to run")
    parser.add_argument("--drivers", nargs="+", default=["eoka"], help="eoka, eoka-plain, patchright, nodriver")
    parser.add_argument("--modes", nargs="+", default=["headless", "headed"], choices=["headless", "headed"])
    parser.add_argument("--eoka", default="eoka", help="eoka CLI binary")
    parser.add_argument("--chrome", help="Chrome executable for baselines")
    parser.add_argument("--proxy")
    parser.add_argument("--no-sandbox", action="store_true")
    parser.add_argument("--settle", type=float, default=DEFAULT_SETTLE, help="seconds to wait for a page to settle")
    parser.add_argument("--output", required=True)
    parser.add_argument("--history", help="JSONL file to append one line per run")
    parser.add_argument("--runner-label")
    parser.add_argument("--verbose", action="store_true")
    run(parser.parse_args())


if __name__ == "__main__":
    sys.path.insert(0, str(ROOT))
    main()
