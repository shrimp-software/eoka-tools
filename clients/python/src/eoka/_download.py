from __future__ import annotations

import hashlib
import http.client
import os
import sys
import time
import urllib.error
import urllib.request
from collections.abc import Generator
from contextlib import contextmanager
from pathlib import Path

from ._codes import Code
from ._errors import EokaError, coded
from ._version import __version__

MAX_ASSET_BYTES = 512 * 1024 * 1024
CHUNK_BYTES = 1024 * 1024
IDLE_SECONDS = 60.0
ATTEMPTS_WITHOUT_PROGRESS = 4
FIRST_RETRY_SECONDS = 0.5
RETRYABLE_STATUSES = {408, 416, 429}
LOCK_POLL_SECONDS = 0.1
LOCK_WAIT_SECONDS = 600.0


def launch_error(message: str) -> EokaError:
    return coded(Code.LAUNCH_FAILED, message)


class _Body:
    def __init__(self) -> None:
        self.data = bytearray()
        self.stitched = False

    def restart(self) -> None:
        self.data.clear()
        self.stitched = False

    def receive(self, url: str) -> None:
        headers = {"User-Agent": f"eoka-python/{__version__}"}
        if self.data:
            headers["Range"] = f"bytes={len(self.data)}-"
        with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=IDLE_SECONDS) as response:
            if response.status == 206 and response.headers.get("Content-Range", "").startswith(f"bytes {len(self.data)}-"):
                self.stitched = True
            else:
                self.restart()
            while chunk := response.read1(CHUNK_BYTES):
                self.data += chunk
                if len(self.data) > MAX_ASSET_BYTES:
                    raise launch_error(f"downloading {url}: larger than {MAX_ASSET_BYTES} bytes")
            if response.length:
                raise ConnectionError(f"the connection closed {response.length} bytes early")


def _permanent(error: Exception) -> bool:
    return isinstance(error, urllib.error.HTTPError) and error.code < 500 and error.code not in RETRYABLE_STATUSES


def fetch(url: str, want: str | None = None) -> bytes:
    body = _Body()
    resume = want is not None
    furthest = stuck = 0
    while True:
        started = time.monotonic()
        try:
            body.receive(url)
        except (OSError, http.client.HTTPException) as error:
            if isinstance(error, urllib.error.HTTPError):
                error.close()
            if len(body.data) > furthest:
                furthest, stuck = len(body.data), 0
            elif time.monotonic() - started >= IDLE_SECONDS:
                stuck = ATTEMPTS_WITHOUT_PROGRESS
            stuck += 1
            if _permanent(error) or stuck >= ATTEMPTS_WITHOUT_PROGRESS:
                raise launch_error(f"downloading {url} failed: {error}") from error
            if not resume or (isinstance(error, urllib.error.HTTPError) and error.code == 416):
                body.restart()
            time.sleep(FIRST_RETRY_SECONDS * 2 ** (stuck - 1))
            continue
        got = hashlib.sha256(body.data).hexdigest()
        if want is None or got == want:
            return bytes(body.data)
        if not body.stitched:
            raise launch_error(f"checksum mismatch for {url.rpartition('/')[2]}: got {got}, want {want}")
        resume = False
        furthest = stuck = 0
        body.restart()


if sys.platform == "win32":
    import msvcrt

    def _try_lock(descriptor: int) -> bool:
        try:
            msvcrt.locking(descriptor, msvcrt.LK_NBLCK, 1)
        except PermissionError:
            return False
        return True

    def _unlock(descriptor: int) -> None:
        msvcrt.locking(descriptor, msvcrt.LK_UNLCK, 1)

else:
    import fcntl

    def _try_lock(descriptor: int) -> bool:
        try:
            fcntl.flock(descriptor, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError:
            return False
        return True

    def _unlock(descriptor: int) -> None:
        fcntl.flock(descriptor, fcntl.LOCK_UN)


def _acquire(path: Path) -> int | None:
    try:
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        descriptor = os.open(path, os.O_RDWR | os.O_CREAT, 0o600)
    except OSError:
        return None
    try:
        deadline = time.monotonic() + LOCK_WAIT_SECONDS
        while time.monotonic() < deadline:
            if _try_lock(descriptor):
                return descriptor
            time.sleep(LOCK_POLL_SECONDS)
    except OSError:
        pass
    os.close(descriptor)
    return None


def _release(descriptor: int) -> None:
    try:
        _unlock(descriptor)
    finally:
        os.close(descriptor)


def _content(path: Path) -> bytes | None:
    try:
        return path.read_bytes()
    except OSError:
        return None


@contextmanager
def download_turn(destination: Path) -> Generator[None, None, None]:
    failure = destination.with_name(destination.name + ".failed")
    earlier_failure = _content(failure)
    lock = _acquire(destination.with_name(destination.name + ".lock"))
    if lock is not None and _content(failure) not in (None, earlier_failure):
        _release(lock)
        lock = None
    if lock is None:
        yield
        return
    try:
        yield
    except Exception:
        try:
            failure.write_text(f"{os.getpid()} {time.time_ns()}\n")
        except OSError:
            pass
        raise
    else:
        try:
            failure.unlink(missing_ok=True)
        except OSError:
            pass
    finally:
        _release(lock)
