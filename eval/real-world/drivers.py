import asyncio
import json
import os
import shutil
import subprocess
import tempfile
import urllib.parse
import uuid
from pathlib import Path

PROBE = (Path(__file__).resolve().parent / "probe.js").read_text()


class DriverError(Exception):
    pass


class EokaDriver:
    name = "eoka"

    def __init__(self, binary, headless, extra_args=(), env=None):
        self.binary = str(binary)
        self.headless = headless
        self.extra_args = list(extra_args)
        self.session = f"scoreboard-{uuid.uuid4().hex[:10]}"
        self.env = dict(os.environ if env is None else env)

    def _run(self, *args, timeout=60):
        mode = "--headless" if self.headless else "--headed"
        command = [self.binary, "--json", "--session", self.session, mode, *self.extra_args, *args]
        try:
            done = subprocess.run(command, env=self.env, text=True, capture_output=True, timeout=timeout)
        except subprocess.TimeoutExpired as error:
            raise DriverError(f"{args[0]} timed out") from error
        try:
            reply = json.loads(done.stdout) if done.stdout.strip() else {}
        except json.JSONDecodeError as error:
            raise DriverError(f"{args[0]}: unparseable output: {done.stdout[:200]} {done.stderr[-300:]}") from error
        return reply

    def version(self):
        done = subprocess.run([self.binary, "--version"], text=True, capture_output=True, timeout=30)
        return done.stdout.strip()

    def open(self, url):
        reply = self._run("open", url, "--action-timeout-ms", "45000", timeout=90)
        if not reply.get("ok"):
            data = reply.get("data") or {}
            code = data.get("error_code") or (reply.get("error") or {}).get("code") or "open_failed"
            message = (data.get("error") or {}).get("message") or json.dumps(reply)[:300]
            if code != "navigation_timeout":
                raise DriverError(f"{code}: {message}")

    def snapshot(self):
        reply = self._run("eval", PROBE, "--max-size", "200000", timeout=40)
        if not reply.get("ok"):
            raise DriverError(f"probe failed: {json.dumps(reply)[:300]}")
        return reply.get("data")

    def close(self):
        try:
            subprocess.run([self.binary, "--session", self.session, "kill"], env=self.env, capture_output=True, timeout=30)
        except subprocess.TimeoutExpired:
            pass


class PatchrightDriver:
    name = "patchright"

    def __init__(self, chrome, headless, proxy=None):
        from patchright.sync_api import sync_playwright

        self.profile = tempfile.mkdtemp(prefix="scoreboard-patchright-")
        self.manager = sync_playwright().start()
        options = {"headless": headless, "no_viewport": True}
        if chrome:
            options["executable_path"] = str(chrome)
        else:
            options["channel"] = "chrome"
        if proxy:
            options["proxy"] = playwright_proxy(proxy)
        self.context = self.manager.chromium.launch_persistent_context(self.profile, **options)
        self.page = self.context.pages[0] if self.context.pages else self.context.new_page()

    def version(self):
        from importlib.metadata import version

        return f"patchright {version('patchright')}"

    def open(self, url):
        try:
            self.page.goto(url, wait_until="domcontentloaded", timeout=45000)
        except Exception as error:
            if "ERR_" in str(error):
                raise DriverError(str(error).splitlines()[0]) from error

    def snapshot(self):
        try:
            return self.page.evaluate(PROBE)
        except Exception as error:
            raise DriverError(f"probe failed: {str(error).splitlines()[0]}") from error

    def close(self):
        try:
            self.context.close()
            self.manager.stop()
        finally:
            shutil.rmtree(self.profile, ignore_errors=True)


class NodriverDriver:
    name = "nodriver"

    def __init__(self, chrome, headless, proxy=None):
        import nodriver

        self.loop = asyncio.new_event_loop()
        self.profile = tempfile.mkdtemp(prefix="scoreboard-nodriver-")
        args = [f"--proxy-server={proxy}"] if proxy else []
        sandbox = os.geteuid() != 0 if hasattr(os, "geteuid") else True
        self.browser = self.loop.run_until_complete(
            nodriver.start(
                headless=headless,
                browser_executable_path=str(chrome) if chrome else None,
                user_data_dir=self.profile,
                browser_args=args,
                sandbox=sandbox,
            )
        )
        self.tab = None

    def version(self):
        from importlib.metadata import version

        return f"nodriver {version('nodriver')}"

    def open(self, url):
        async def go():
            self.tab = await self.browser.get(url)
            await self.tab.wait(2)

        try:
            self.loop.run_until_complete(asyncio.wait_for(go(), 60))
        except Exception as error:
            raise DriverError(f"open failed: {error}") from error

    def snapshot(self):
        async def read():
            return await self.tab.evaluate(f"JSON.stringify({PROBE.strip()})", await_promise=True, return_by_value=True)

        try:
            value = self.loop.run_until_complete(asyncio.wait_for(read(), 30))
        except Exception as error:
            raise DriverError(f"probe failed: {error}") from error
        if not isinstance(value, str):
            raise DriverError(f"probe returned {type(value).__name__}")
        return json.loads(value)

    def close(self):
        try:
            self.browser.stop()
            self.loop.run_until_complete(asyncio.sleep(0.5))
        except Exception:
            pass
        finally:
            self.loop.close()
            shutil.rmtree(self.profile, ignore_errors=True)


def playwright_proxy(url):
    parts = urllib.parse.urlsplit(url if "://" in url else f"http://{url}")
    server = f"{parts.scheme}://{parts.hostname}:{parts.port}"
    proxy = {"server": server}
    if parts.username:
        proxy["username"] = urllib.parse.unquote(parts.username)
        proxy["password"] = urllib.parse.unquote(parts.password or "")
    return proxy


def make(name, headless, args):
    if name == "eoka":
        extra = []
        if args.proxy:
            extra += ["--proxy", args.proxy]
        if args.no_sandbox:
            extra += ["--no-sandbox"]
        return EokaDriver(args.eoka, headless, extra)
    if name == "eoka-plain":
        extra = ["--no-stealth"]
        if args.proxy:
            extra += ["--proxy", args.proxy]
        if args.no_sandbox:
            extra += ["--no-sandbox"]
        driver = EokaDriver(args.eoka, headless, extra)
        driver.name = "eoka-plain"
        return driver
    if name == "patchright":
        return PatchrightDriver(args.chrome, headless, args.proxy)
    if name == "nodriver":
        return NodriverDriver(args.chrome, headless, args.proxy)
    raise ValueError(f"unknown driver {name}")
