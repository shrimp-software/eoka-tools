"""Fingerprint values of eoka headless/headed vs plain Chrome on this machine.
Usage: RAW_CHROME=... python3 fpdiff.py EOKA_BIN"""
import json, os, subprocess, sys, tempfile, time, urllib.request, uuid, shutil
import websocket

EOKA = sys.argv[1]
CHROME = os.environ.get("RAW_CHROME", "google-chrome")
URL = "https://example.com/"
JS = r"""(async () => { const u = navigator.userAgentData;
 const he = u ? await u.getHighEntropyValues(['platformVersion','architecture','model','uaFullVersion','fullVersionList','bitness','formFactors']) : null;
 let gl = null; try { const c = document.createElement('canvas').getContext('webgl'); const d = c.getExtension('WEBGL_debug_renderer_info'); gl = [c.getParameter(d.UNMASKED_VENDOR_WEBGL), c.getParameter(d.UNMASKED_RENDERER_WEBGL)]; } catch (e) { gl = String(e); }
 return JSON.stringify({ua: navigator.userAgent, platform: navigator.platform, he, langs: navigator.languages, tz: Intl.DateTimeFormat().resolvedOptions().timeZone,
  dpr: devicePixelRatio, screen: [screen.width, screen.height, screen.availWidth, screen.availHeight, screen.availLeft, screen.availTop, screen.colorDepth],
  win: [innerWidth, innerHeight, outerWidth, outerHeight, screenX, screenY], gamut: ['srgb','p3','rec2020'].filter(g => matchMedia('(color-gamut: ' + g + ')').matches),
  dark: matchMedia('(prefers-color-scheme: dark)').matches, hdr: matchMedia('(dynamic-range: high)').matches, cores: navigator.hardwareConcurrency, mem: navigator.deviceMemory,
  touch: navigator.maxTouchPoints, pointer: matchMedia('(any-pointer: fine)').matches, hover: matchMedia('(any-hover: hover)').matches, gl,
  share: 'share' in navigator, pdf: navigator.pdfViewerEnabled, plugins: navigator.plugins.length, webdriver: navigator.webdriver,
  conn: navigator.connection && [navigator.connection.effectiveType, navigator.connection.rtt], vv: visualViewport && [visualViewport.width, visualViewport.height, visualViewport.scale]}); })()"""

def raw(headless):
    d = tempfile.mkdtemp(); port = 9444
    args = [CHROME, f"--remote-debugging-port={port}", f"--user-data-dir={d}", "--no-first-run", "--no-default-browser-check"]
    if headless: args.append("--headless")
    if os.environ.get("EOKA_NO_SANDBOX"): args.append("--no-sandbox")
    p = subprocess.Popen(args + [URL], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(6)
    try:
        pages = json.load(urllib.request.urlopen(f"http://127.0.0.1:{port}/json"))
        page = next(x for x in pages if x["type"] == "page")
        ws = websocket.create_connection(page["webSocketDebuggerUrl"], suppress_origin=True)
        ws.send(json.dumps({"id": 1, "method": "Runtime.evaluate", "params": {"expression": JS, "awaitPromise": True, "returnByValue": True}}))
        while True:
            m = json.loads(ws.recv())
            if m.get("id") == 1: return json.loads(m["result"]["result"]["value"])
    finally:
        p.kill(); p.wait(); shutil.rmtree(d, ignore_errors=True)

def eoka(headless):
    s = "fp-" + uuid.uuid4().hex[:6]; mode = "--headless" if headless else "--headed"
    run = lambda *a: json.loads(subprocess.run([EOKA, "--json", "--session", s, mode, *a], capture_output=True, text=True, timeout=90).stdout)
    try:
        run("open", URL)
        return json.loads(run("eval", JS)["data"])
    finally:
        subprocess.run([EOKA, "--session", s, "kill"], capture_output=True)

out = {"raw-headed": raw(False), "raw-headless": raw(True), "eoka-headed": eoka(False), "eoka-headless": eoka(True)}
keys = sorted({k for v in out.values() for k in v})
for k in keys:
    vals = {c: json.dumps(v.get(k)) for c, v in out.items()}
    flag = "" if len(set(vals.values())) == 1 else "  <-- differs"
    print(f"{k}{flag}")
    for c, v in vals.items(): print(f"   {c:14} {v[:220]}")
