import json
import os
import subprocess
import sys
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT))

import classify
import drivers
import summary


def page(**fields):
    base = {"url": "https://example.com/", "title": "Shop", "status": 200, "text": "", "text_length": 0, "markers": [], "frames": []}
    base.update(fields)
    if "text" in fields and "text_length" not in fields:
        base["text_length"] = len(fields["text"])
    return base


PROTECTED = {"id": "x", "url": "https://example.com/"}


class ClassifyProtected(unittest.TestCase):
    def verdict(self, snapshot):
        return classify.classify(snapshot, PROTECTED)["verdict"]

    def test_real_page_passes(self):
        self.assertEqual(self.verdict(page(text="product " * 200, markers=["datadome", "_pxAppId"])), "pass")

    def test_cloudflare_interstitial(self):
        result = classify.classify(page(title="Just a moment...", status=403, text="Verifying you are human", markers=["_cf_chl_opt"]), PROTECTED)
        self.assertEqual(result["verdict"], "blocked")
        self.assertIn("cloudflare", result["signals"])

    def test_cloudflare_turnstile_with_ok_status_is_a_challenge(self):
        snapshot = page(title="example.com", text="Verify you are human by completing the action below.", frames=["https://challenges.cloudflare.com/cdn-cgi/challenge-platform/x"])
        self.assertEqual(self.verdict(snapshot), "challenge")

    def test_datadome_captcha(self):
        snapshot = page(status=403, frames=["https://geo.captcha-delivery.com/captcha/?initialCid=x"], markers=["captcha-delivery.com"])
        self.assertEqual(classify.classify(snapshot, PROTECTED)["signals"], ["datadome"])

    def test_akamai_access_denied(self):
        snapshot = page(title="Access Denied", status=403, text="Access Denied You don't have permission. Reference #18.abc", markers=["errors.edgesuite.net"])
        self.assertEqual(self.verdict(snapshot), "blocked")

    def test_perimeterx_press_and_hold(self):
        snapshot = page(title="Access to this page has been denied", text="Press & Hold to confirm you are a human", markers=["px-captcha"])
        self.assertEqual(self.verdict(snapshot), "challenge")

    def test_kasada_blank_429(self):
        snapshot = page(status=429, text="", markers=["KPSDK", "ips.js"])
        self.assertIn("kasada", classify.classify(snapshot, PROTECTED)["signals"])

    def test_google_sorry(self):
        snapshot = page(url="https://www.google.com/sorry/index?continue=x", status=429, text="Our systems have detected unusual traffic")
        self.assertEqual(self.verdict(snapshot), "blocked")

    def test_amazon_captcha(self):
        snapshot = page(text="Enter the characters you see below. Sorry, we just need to make sure you're not a robot.", markers=["validateCaptcha"])
        self.assertEqual(self.verdict(snapshot), "challenge")

    def test_near_empty_page(self):
        self.assertEqual(self.verdict(page(text="Loading")), "empty")

    def test_long_page_mentioning_access_denied_still_passes(self):
        self.assertEqual(self.verdict(page(text="article about access denied errors " * 200)), "pass")

    def test_http_error_without_vendor(self):
        self.assertEqual(self.verdict(page(status=503, text="x" * 1000)), "blocked")


class ClassifyDetectors(unittest.TestCase):
    def test_sannysoft(self):
        site = {"detector": "sannysoft"}
        self.assertEqual(classify.classify(page(sannysoft={"passed": 20, "failed": 0, "warn": 1}), site)["verdict"], "pass")
        self.assertEqual(classify.classify(page(sannysoft={"passed": 18, "failed": 2, "warn": 0}), site)["verdict"], "fail")
        self.assertEqual(classify.classify(page(sannysoft={"passed": 0, "failed": 0, "warn": 0}), site)["verdict"], "unreadable")

    def test_creepjs(self):
        site = {"detector": "creepjs"}
        clean = page(text="chromium: true\n33% like headless: abc\n0% headless: def\n0% stealth: ghi")
        result = classify.classify(clean, site)
        self.assertEqual(result["verdict"], "pass")
        self.assertEqual(result["score"], {"like_headless": 33, "headless": 0, "stealth": 0, "lies": None, "lie_apis": []})
        flagged = page(text="67% like headless: abc\n100% headless: def\n0% stealth: ghi")
        self.assertEqual(classify.classify(flagged, site)["verdict"], "fail")
        text = "0% headless: def\n0% stealth: ghi"
        lying = classify.classify(page(text=text, creepjs={"lies": 4, "lie_apis": ["AudioBuffer"]}), site)
        self.assertEqual(lying["verdict"], "fail")
        self.assertEqual((lying["score"]["lies"], lying["score"]["lie_apis"]), (4, ["AudioBuffer"]))
        honest = classify.classify(page(text=text, creepjs={"lies": 0, "lie_apis": []}), site)
        self.assertEqual(honest["verdict"], "pass")

    def test_rebrowser(self):
        site = {"detector": "rebrowser"}
        self.assertEqual(classify.classify(page(text="\U0001F7E2 a\n\U0001F7E2 b"), site)["verdict"], "pass")
        self.assertEqual(classify.classify(page(text="\U0001F7E2 a\n\U0001F534 runtimeEnableLeak"), site)["verdict"], "fail")

    def test_text_detectors(self):
        cases = [
            ("areyouheadless", "You are not Chrome headless", "pass"),
            ("areyouheadless", "You are Chrome headless", "fail"),
            ("deviceandbrowserinfo", "You are human!", "pass"),
            ("deviceandbrowserinfo", "You are a bot!", "fail"),
            ("browserscan", "Test Results: Normal", "pass"),
            ("browserscan", "Test Results: Robot", "fail"),
        ]
        for detector, text, expected in cases:
            with self.subTest(detector=detector, text=text):
                self.assertEqual(classify.classify(page(text=text), {"detector": detector})["verdict"], expected)


class Summaries(unittest.TestCase):
    def record(self):
        results = [
            {"driver": "eoka", "mode": "headless", "site": "a", "kind": "protected", "vendor": "cloudflare", "verdict": "blocked", "reason": "cloudflare"},
            {"driver": "eoka", "mode": "headed", "site": "a", "kind": "protected", "vendor": "cloudflare", "verdict": "pass", "reason": "", "challenged": True},
            {"driver": "eoka", "mode": "headless", "site": "s", "kind": "detector", "vendor": "sannysoft", "verdict": "pass", "reason": ""},
            {"driver": "eoka", "mode": "headed", "site": "s", "kind": "detector", "vendor": "sannysoft", "verdict": "error", "reason": "boom"},
        ]
        import stealth

        return {"started_at": "2026-12-06T00:00:00+00:00", "runner": "test", "chrome": None, "commit": None, "drivers": {"eoka": "eoka 0"}, "results": results, "totals": stealth.totals(results)}

    def test_totals_exclude_errors(self):
        totals = self.record()["totals"]
        self.assertEqual(totals["eoka/headed"]["detector"], {"pass": 0, "scored": 0, "errors": 1})
        self.assertEqual(totals["eoka/headless"]["protected"], {"pass": 0, "scored": 1, "errors": 0})

    def test_headless_cost_names_sites(self):
        self.assertEqual(summary.headless_cost(self.record())["eoka"]["headed_only"], ["a"])
        self.assertIn("passes only headed on a", summary.render_run(self.record()))

    def test_history_reports_changes(self):
        import stealth

        first = stealth.slim(self.record())
        second = json.loads(json.dumps(first))
        second["started_at"] = "2026-12-07T00:00:00+00:00"
        second["verdicts"]["eoka/headless/a"] = "pass"
        text = summary.render_history([json.dumps(first), json.dumps(second)])
        self.assertIn("eoka/headless/a: blocked → pass", text)


FIXTURES = {
    "/pass": (200, "<title>Shop</title><body>" + "<p>Real product listing with prices.</p>" * 40),
    "/cloudflare": (403, "<title>Just a moment...</title><script>window._cf_chl_opt={}</script><body>Checking your browser</body>"),
    "/datadome": (403, "<title>example</title><body><iframe src='https://geo.captcha-delivery.com/captcha/?x=1'></iframe></body>"),
}


class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        status, body = FIXTURES.get(self.path, (404, "missing"))
        data = body.encode()
        self.send_response(status)
        self.send_header("content-type", "text/html; charset=utf-8")
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def log_message(self, *args):
        pass


class Proxies(unittest.TestCase):
    def test_playwright_gets_credentials_apart_from_the_server(self):
        self.assertEqual(
            drivers.playwright_proxy("http://us%40er:p%3Ass@203.0.113.7:8080"),
            {"server": "http://203.0.113.7:8080", "username": "us@er", "password": "p:ss"},
        )
        self.assertEqual(drivers.playwright_proxy("203.0.113.7:8080"), {"server": "http://203.0.113.7:8080"})


@unittest.skipUnless(os.environ.get("EOKA_BIN"), "set EOKA_BIN to run the browser end-to-end check")
class EndToEnd(unittest.TestCase):
    def test_eoka_classifies_local_fixtures(self):
        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{server.server_address[1]}"
        try:
            with tempfile.TemporaryDirectory() as directory:
                sites = Path(directory) / "sites.json"
                sites.write_text(json.dumps({"protected": [{"id": name.strip("/"), "url": base + name} for name in FIXTURES]}))
                command = [sys.executable, str(ROOT / "stealth.py"), "--sites", str(sites), "--eoka", os.environ["EOKA_BIN"], "--settle", "3", "--modes", "headless", "--output", directory]
                if os.environ.get("EOKA_TEST_NO_SANDBOX"):
                    command.append("--no-sandbox")
                env = dict(os.environ, NO_PROXY="127.0.0.1,localhost", no_proxy="127.0.0.1,localhost")
                subprocess.run(command, check=True, timeout=300, env=env)
                results = json.loads((Path(directory) / "results.json").read_text())["results"]
        finally:
            server.shutdown()
            server.server_close()
        verdicts = {r["site"]: r["verdict"] for r in results}
        self.assertEqual(verdicts, {"pass": "pass", "cloudflare": "blocked", "datadome": "blocked"})


if __name__ == "__main__":
    unittest.main()
