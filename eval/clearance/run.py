#!/usr/bin/env python3
"""Real-site check of eoka fetch challenge clearance (eoka-tools PR 271).

Per site, in a fresh session: open the site's robots.txt (same origin, runs no
vendor JS, so no clearance cookie is set), then fetch the protected URL N times
from that tab. The first fetch should hit the challenge, clear it in a temp tab
and retry; later fetches should reuse the cookie. Writes one JSON line per site.
Usage: run.py [--headed] [--only id,id] [--repeat 4] [--out results.jsonl]
"""
import argparse, json, os, subprocess, sys, time
from urllib.parse import urlsplit

HERE = os.path.dirname(os.path.abspath(__file__))
VENDORS = ("cloudflare", "datadome", "akamai")
COOKIES = {"cf_clearance", "__cf_bm", "datadome", "_abck", "bm_sz", "ak_bmsc", "bm_sv"}


def eoka(args, session, mode, timeout=120):
    cmd = ["eoka", *args, "--session", session, f"--{mode}", "--json"]
    t = time.monotonic()
    try:
        p = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
        out, err, code = p.stdout, p.stderr, p.returncode
    except subprocess.TimeoutExpired:
        out, err, code = "", "harness timeout", -1
    ms = round((time.monotonic() - t) * 1000)
    try:
        data = json.loads(out)
    except ValueError:
        data = {"raw": out[-400:]}
    return code, data, ms, err[-400:]


def find(obj, key):
    if isinstance(obj, dict):
        if key in obj:
            return obj[key]
        for v in obj.values():
            r = find(v, key)
            if r is not None:
                return r
    return None


def guess(status, headers, body):
    h = {k.lower(): str(v).lower() for k, v in (headers or {}).items()}
    if h.get("cf-mitigated") == "challenge" or "/cdn-cgi/challenge-platform/" in body:
        return "cloudflare"
    if "x-datadome" in h and status in (403, 429) or "captcha-delivery.com" in body:
        return "datadome"
    if "sec-if-cpt-container" in body or "edgesuite" in body:
        return "akamai"
    return None


def fetch_summary(code, data, ms, err):
    status = find(data, "status")
    body = find(data, "body") or ""
    headers = find(data, "headers") or {}
    error = find(data, "code") if code else None
    return {
        "exit": code, "wallMs": ms, "status": status,
        "bytes": find(data, "bytesRead"), "clearance": find(data, "clearance"),
        "error": error, "message": (find(data, "message") or err)[:300] if code else None,
        "looksChallenged": guess(status or 0, headers, body),
        "server": next((v for k, v in headers.items() if k.lower() == "server"), None),
        "title": body[body.find("<title"):][:120] if "<title" in body else None,
        **({"headers": headers, "body": body[:2500]} if os.environ.get("PROBE_DUMP") else {}),
    }


def run_site(site, mode, repeat):
    session = f"cl-{site['id']}-{mode}"[:40]
    origin = "{0.scheme}://{0.netloc}".format(urlsplit(site["url"]))
    rec = {"id": site["id"], "vendor": site["vendor"], "mode": mode, "url": site["url"]}
    code, data, ms, err = eoka(["open", origin + "/robots.txt"], session, mode)
    rec["open"] = {"exit": code, "wallMs": ms, "error": find(data, "code") if code else None,
                   "title": find(data, "title"), "url": find(data, "url")}
    rec["fetches"] = []
    for _ in range(repeat):
        code, data, ms, err = eoka(["fetch", site["url"], "--max-body", "400000"], session, mode)
        rec["fetches"].append(fetch_summary(code, data, ms, err))
    code, data, ms, err = eoka(["info"], session, mode)
    rec["after"] = {"url": find(data, "url"), "title": find(data, "title")}
    code, data, ms, err = eoka(["cookies"], session, mode)
    names = set()
    found = data if isinstance(data, list) else find(data, "cookies") or find(data, "result") or []
    for c in found if isinstance(found, list) else []:
        if isinstance(c, dict) and c.get("name") in COOKIES:
            names.add(c["name"])
    rec["cookies"] = sorted(names)
    eoka(["close"], session, mode, timeout=30)
    return rec


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--headed", action="store_true")
    ap.add_argument("--only")
    ap.add_argument("--repeat", type=int, default=4)
    ap.add_argument("--out", default="clearance-results.jsonl")
    ap.add_argument("--sites", default=os.path.join(HERE, "..", "real-world", "sites.json"))
    a = ap.parse_args()
    sites = [s for s in json.load(open(a.sites))["protected"] if s["vendor"] in VENDORS]
    if a.only:
        keep = set(a.only.split(","))
        sites = [s for s in sites if s["id"] in keep]
    mode = "headed" if a.headed else "headless"
    with open(a.out, "a") as f:
        for s in sites:
            rec = run_site(s, mode, a.repeat)
            f.write(json.dumps(rec) + "\n")
            f.flush()
            first = rec["fetches"][0]
            later = [x["wallMs"] for x in rec["fetches"][1:]]
            print(f"{s['id']:<18}{mode:<9} open={rec['open']['exit']} first={first['status']}/{first['error']} "
                  f"{first['wallMs']}ms clr={first['clearance']} seen={first['looksChallenged']} "
                  f"later={[x['status'] for x in rec['fetches'][1:]]} {later}ms cookies={rec['cookies']}", flush=True)


if __name__ == "__main__":
    main()
