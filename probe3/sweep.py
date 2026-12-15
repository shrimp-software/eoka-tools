"""Land on each protected site with eoka and with plain Chrome, same runner/IP.

Configs: eoka-headless, eoka-headed, eoka-plain (--no-stealth, headless),
raw-headed, raw-headless (plain Chrome, URL on the command line, page read
with one Runtime.evaluate, no Runtime.enable). A site eoka loses but raw
Chrome passes on the same IP is an eoka tell; one everyone loses is IP.
Usage: sweep.py EOKA_BIN DIR_WITH_classify_and_probe SITES.json SHARD NSHARDS REPEAT [configs]
"""
import json, os, shutil, subprocess, sys, tempfile, time, urllib.request, uuid

import websocket

EOKA, LIB, SITES, SHARD, NSHARDS, REPEAT = sys.argv[1], sys.argv[2], sys.argv[3], int(sys.argv[4]), int(sys.argv[5]), int(sys.argv[6])
CONFIGS = (sys.argv[7] if len(sys.argv) > 7 else "raw-headed,eoka-headless,eoka-headed,raw-headless,eoka-plain").split(";")
sys.path.insert(0, LIB)
import classify  # noqa: E402

PROBE = open(os.path.join(LIB, "probe.js")).read()
CHROME = os.environ.get("RAW_CHROME", "google-chrome")


class Raw:
    def __init__(self, url, headless):
        self.dir = tempfile.mkdtemp()
        port = 9300 + os.getpid() % 500
        self.port = port
        args = [CHROME, f"--remote-debugging-port={port}", f"--user-data-dir={self.dir}", "--no-first-run",
                "--no-default-browser-check", "--window-size=1600,1000"]
        if headless:
            args.append("--headless")
        self.proc = subprocess.Popen(args + [url], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

    def snapshot(self):
        try:
            pages = json.load(urllib.request.urlopen(f"http://127.0.0.1:{self.port}/json", timeout=5))
            page = next(p for p in pages if p["type"] == "page" and not p["url"].startswith("chrome"))
            ws = websocket.create_connection(page["webSocketDebuggerUrl"], suppress_origin=True, timeout=20)
            ws.send(json.dumps({"id": 1, "method": "Runtime.evaluate", "params": {"expression": PROBE, "returnByValue": True}}))
            while True:
                msg = json.loads(ws.recv())
                if msg.get("id") == 1:
                    ws.close()
                    return msg["result"]["result"].get("value")
        except Exception as error:
            return {"error": str(error)[:100]}

    def close(self):
        self.proc.kill()
        self.proc.wait()
        shutil.rmtree(self.dir, ignore_errors=True)


class Eoka:
    def __init__(self, url, headless, extra=(), env=None):
        self.env = dict(os.environ, **(env or {}))
        self.session = f"sw-{uuid.uuid4().hex[:8]}"
        self.mode = "--headless" if headless else "--headed"
        self.extra = list(extra)
        self.run("open", url, "--action-timeout-ms", "45000", timeout=90)

    def run(self, *args, timeout=60):
        try:
            done = subprocess.run([EOKA, "--json", "--session", self.session, self.mode, *self.extra, *args],
                                  text=True, capture_output=True, timeout=timeout, env=self.env)
            return json.loads(done.stdout) if done.stdout.strip() else {"ok": False, "error": done.stderr[-200:]}
        except Exception as error:
            return {"ok": False, "error": str(error)[:200]}

    def snapshot(self):
        reply = self.run("eval", PROBE, "--max-size", "200000", timeout=40)
        return reply.get("data") if reply.get("ok") else {"error": json.dumps(reply)[:200]}

    def close(self):
        subprocess.run([EOKA, "--session", self.session, "kill"], capture_output=True, timeout=30, env=self.env)


def make(config, url):
    # "eoka-headless@SKIP=A,B" sets EOKA_EXP_SKIP; "@DROP=--x|--y" sets EOKA_EXP_DROP_ARGS.
    if "@" in config:
        base, exp = config.split("@", 1)
        key, value = exp.split("=", 1)
        env = {{"SKIP": "EOKA_EXP_SKIP", "DROP": "EOKA_EXP_DROP_ARGS", "EV": "EOKA_EXP_DROP_EVASIONS"}[key]: value}
        return Eoka(url, base == "eoka-headless", env=env)
    if config == "raw-headed":
        return Raw(url, False)
    if config == "raw-headless":
        return Raw(url, True)
    if config == "eoka-headless":
        return Eoka(url, True)
    if config == "eoka-headed":
        return Eoka(url, False)
    if config == "eoka-plain":
        return Eoka(url, True, ["--no-stealth"])
    raise ValueError(config)


def settle(driver, site, seconds=25):
    deadline = time.monotonic() + max(seconds, site.get("settle_s", 0) + 10)
    result, snap = {"verdict": "error", "reason": "no snapshot"}, None
    while True:
        time.sleep(3)
        got = driver.snapshot()
        if got and "error" not in got:
            snap = got
            result = classify.classify(snap, site)
        if classify.settled(result, site) or time.monotonic() > deadline:
            return result, snap or got or {}


sites = json.load(open(SITES))
only = os.environ.get("ONLY")
if only:
    sites = [s for s in sites if s["id"] in only.split()]
sites = sites[SHARD - 1::NSHARDS]
for rep in range(REPEAT):
    for site in sites:
        order = CONFIGS[rep % len(CONFIGS):] + CONFIGS[:rep % len(CONFIGS)]
        for config in order:
            started = time.monotonic()
            driver = make(config, site["url"])
            try:
                result, snap = settle(driver, site)
            finally:
                driver.close()
            row = {"site": site["id"], "vendor": site.get("vendor") or site.get("detector"), "config": config, "rep": rep,
                   "verdict": result["verdict"], "reason": result.get("reason", ""), "score": result.get("score"),
                   "status": snap.get("status"), "title": (snap.get("title") or "")[:80],
                   "url": (snap.get("url") or "")[:120], "chars": snap.get("text_length"),
                   "excerpt": (snap.get("text") or snap.get("error") or "")[:160].replace("\n", " "),
                   "s": round(time.monotonic() - started)}
            print("ROW " + json.dumps(row), flush=True)
