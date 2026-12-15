from __future__ import annotations

import asyncio
import hashlib
import logging
import os
import platform
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import urllib.request
from collections import deque
from enum import Enum
from pathlib import Path

from ._codes import Code
from ._errors import EokaError, RequestState, coded
from ._release import SERVER_SHA256
from ._transport import MAX_MESSAGE_BYTES
from ._version import __version__

RELEASE_BASE_URL = "https://github.com/shrimp-software/eoka-tools/releases/download"
MAX_ASSET_BYTES = 512 * 1024 * 1024
STDERR_TAIL_LINES = 40
UNUSED_SERVER_SECONDS = 7 * 24 * 60 * 60

log = logging.getLogger("eoka.server")


class Source(Enum):
    CONFIGURED = "configured"
    PATH = "path"
    DOWNLOADED = "downloaded"


def launch_error(message: str) -> EokaError:
    return coded(Code.LAUNCH_FAILED, message)


def asset_suffix(system: str | None = None, machine: str | None = None) -> str:
    system = (system or platform.system()).lower()
    machine = (machine or platform.machine()).lower()
    arch = {"x86_64": "amd64", "amd64": "amd64", "aarch64": "arm64", "arm64": "arm64"}.get(machine)
    if system == "linux" and arch is not None:
        return f"linux-{arch}"
    if system == "darwin" and arch is not None:
        return f"darwin-{arch}"
    if system == "windows" and arch == "amd64":
        return "windows-amd64.exe"
    raise launch_error(f"no prebuilt eoka-server binary for {system}/{machine}; build it with cargo build -p eoka-server --release and pass server_path")


def cache_root() -> Path:
    if sys.platform == "win32":
        base = os.environ.get("LOCALAPPDATA")
        if not base:
            raise launch_error("%LOCALAPPDATA% is not set, so there is no cache directory for the eoka-server download")
        return Path(base)
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Caches"
    xdg = os.environ.get("XDG_CACHE_HOME")
    return Path(xdg) if xdg and os.path.isabs(xdg) else Path.home() / ".cache"


def resolve_server(explicit: str | os.PathLike[str] | None, auto_download: bool) -> tuple[str, Source]:
    if explicit:
        return os.fspath(explicit), Source.CONFIGURED
    configured = os.environ.get("EOKA_SERVER_BIN")
    if configured:
        return configured, Source.CONFIGURED
    found = shutil.which("eoka-server")
    if found:
        return found, Source.PATH
    if not auto_download:
        raise launch_error("eoka-server binary not found (pass server_path, set EOKA_SERVER_BIN, or add eoka-server to PATH)")
    return ensure_server_binary(), Source.DOWNLOADED


def _fetch(url: str) -> bytes:
    request = urllib.request.Request(url, headers={"User-Agent": f"eoka-python/{__version__}"})
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            data: bytes = response.read(MAX_ASSET_BYTES + 1)
    except OSError as error:
        raise launch_error(f"downloading {url} failed: {error}") from error
    if len(data) > MAX_ASSET_BYTES:
        raise launch_error(f"downloading {url}: larger than {MAX_ASSET_BYTES} bytes")
    return data


def _checksum(checksums: bytes, asset: str) -> str:
    for line in checksums.decode("utf-8", "replace").splitlines():
        parts = line.split()
        if len(parts) == 2 and parts[1].lstrip("*") == asset:
            return parts[0].lower()
    raise launch_error(f"the release's SHA256SUMS has no entry for {asset}")


def _verified(path: Path, want: str) -> bool:
    try:
        return hashlib.sha256(path.read_bytes()).hexdigest() == want
    except OSError:
        return False


def ensure_server_binary(base_url: str = RELEASE_BASE_URL) -> str:
    suffix = asset_suffix()
    asset = f"eoka-server-{suffix}"
    destination = cache_root() / "eoka" / f"eoka-server-{__version__}-{suffix}"
    record = destination.with_name(destination.name + ".sha256")
    want = SERVER_SHA256.get(asset)
    recorded = record.read_text().strip() if record.exists() else None
    expected = want or recorded
    if expected and _verified(destination, expected):
        _mark_used(record)
        _prune_unused_servers(destination, suffix)
        return str(destination)
    release = f"{base_url}/v{__version__}"
    if want is None:
        want = _checksum(_fetch(f"{release}/SHA256SUMS"), asset)
    data = _fetch(f"{release}/{asset}")
    got = hashlib.sha256(data).hexdigest()
    if got != want:
        raise launch_error(f"checksum mismatch for {asset}: got {got}, want {want}")
    try:
        destination.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        handle, temporary = tempfile.mkstemp(prefix=destination.name, suffix=".tmp", dir=destination.parent)
        try:
            with os.fdopen(handle, "wb") as file:
                file.write(data)
            os.chmod(temporary, 0o700)
            os.replace(temporary, destination)
        except BaseException:
            Path(temporary).unlink(missing_ok=True)
            raise
        record.write_text(got + "\n")
        os.chmod(record, 0o600)
    except OSError as error:
        raise launch_error(f"installing the downloaded eoka-server in {destination.parent} failed: {error}") from error
    _prune_unused_servers(destination, suffix)
    return str(destination)


def _mark_used(record: Path) -> None:
    try:
        os.utime(record)
    except OSError:
        pass


def _prune_unused_servers(keep: Path, suffix: str) -> None:
    cutoff = time.time() - UNUSED_SERVER_SECONDS
    for binary in keep.parent.glob(f"eoka-server-*-{suffix}"):
        if binary == keep:
            continue
        record = binary.with_name(binary.name + ".sha256")
        try:
            used = (record if record.exists() else binary).stat().st_mtime
            if used < cutoff:
                binary.unlink()
                record.unlink(missing_ok=True)
        except OSError:
            continue


class ServerProcess:
    def __init__(self, process: asyncio.subprocess.Process, path: str) -> None:
        self.process = process
        self.path = path
        self.stderr_tail: deque[str] = deque(maxlen=STDERR_TAIL_LINES)
        self._drain: asyncio.Task[None] | None = None
        if process.stderr is not None:
            self._drain = asyncio.get_running_loop().create_task(self._read_stderr(process.stderr))

    async def _read_stderr(self, stream: asyncio.StreamReader) -> None:
        while True:
            try:
                line = await stream.readline()
            except (ValueError, OSError):
                return
            if not line:
                return
            text = line.decode("utf-8", "replace").rstrip()
            self.stderr_tail.append(text)
            log.debug("%s", text)

    def describe_stderr(self) -> str:
        return "\n".join(self.stderr_tail)

    def kill_tree(self) -> None:
        if self.process.returncode is not None:
            return
        if sys.platform == "win32":
            subprocess.run(["taskkill", "/T", "/F", "/PID", str(self.process.pid)], capture_output=True, check=False)
        else:
            try:
                os.killpg(self.process.pid, signal.SIGKILL)
            except (ProcessLookupError, PermissionError):
                pass
        try:
            self.process.kill()
        except ProcessLookupError:
            pass

    async def wait(self) -> int:
        code = await self.process.wait()
        if self._drain is not None:
            try:
                await asyncio.wait_for(asyncio.shield(self._drain), 1.0)
            except TimeoutError:
                self._drain.cancel()
        return code


async def spawn(path: str) -> ServerProcess:
    pipe = asyncio.subprocess.PIPE
    try:
        if sys.platform == "win32":
            process = await asyncio.create_subprocess_exec(
                path, stdin=pipe, stdout=pipe, stderr=pipe, limit=MAX_MESSAGE_BYTES + 1, creationflags=subprocess.CREATE_NEW_PROCESS_GROUP
            )
        else:
            process = await asyncio.create_subprocess_exec(path, stdin=pipe, stdout=pipe, stderr=pipe, limit=MAX_MESSAGE_BYTES + 1, start_new_session=True)
    except OSError as error:
        raise EokaError(
            Code.LAUNCH_FAILED.error_class, f"starting {path} failed: {error}", code=Code.LAUNCH_FAILED, request_state=RequestState.NOT_SENT
        ) from error
    return ServerProcess(process, path)
