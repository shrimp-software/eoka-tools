from __future__ import annotations

import hashlib
import subprocess
import sys
import threading
import time
from collections.abc import Callable, Iterator
from dataclasses import dataclass, field
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest

from eoka import EokaError, __version__, _download, _server

ASSET = f"eoka-server-{_server.asset_suffix()}"
BINARY = bytes(range(256)) * 4096
CUT = len(BINARY) // 4
WORKER = """
import sys
from pathlib import Path
from eoka import _server
_server.RELEASE_BASE_URL = sys.argv[1]
_server.cache_root = lambda: Path(sys.argv[2])
print(_server.ensure_server_binary())
"""


@dataclass
class Reply:
    body: bytes = BINARY
    cut_after: int | None = None
    ranges: bool = True
    status: int = 200
    hold: threading.Event | None = None


@dataclass
class Release:
    replies: list[Reply]
    sums: bytes = f"{hashlib.sha256(BINARY).hexdigest()}  {ASSET}\n".encode()
    offsets: list[int] = field(default_factory=list)
    url: str = ""


@pytest.fixture
def serve(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Iterator[Callable[..., Release]]:
    monkeypatch.setattr(_server, "cache_root", lambda: tmp_path)
    monkeypatch.setattr(_server, "SERVER_SHA256", {})
    monkeypatch.setattr(_download, "FIRST_RETRY_SECONDS", 0.001)
    servers: list[ThreadingHTTPServer] = []

    def start(*replies: Reply) -> Release:
        release = Release(list(replies))
        lock = threading.Lock()

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, format: str, *args: object) -> None:
                pass

            def do_GET(self) -> None:
                if self.path.endswith("SHA256SUMS"):
                    self.send_response(200)
                    self.send_header("Content-Length", str(len(release.sums)))
                    self.end_headers()
                    self.wfile.write(release.sums)
                    return
                offset = int(self.headers.get("Range", "bytes=0-")[6:-1])
                with lock:
                    release.offsets.append(offset)
                    reply = release.replies.pop(0) if len(release.replies) > 1 else release.replies[0]
                if offset and not reply.ranges:
                    offset = 0
                if offset >= len(reply.body):
                    self.send_error(416)
                    return
                self.send_response(206 if offset else reply.status)
                self.send_header("Content-Length", str(len(reply.body) - offset))
                if offset:
                    self.send_header("Content-Range", f"bytes {offset}-{len(reply.body) - 1}/{len(reply.body)}")
                self.end_headers()
                end = len(reply.body) if reply.cut_after is None else offset + reply.cut_after
                self.wfile.write(reply.body[offset:end])
                self.wfile.flush()
                if reply.hold is not None:
                    reply.hold.wait(30)
                self.close_connection = True

        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        server.daemon_threads = True
        servers.append(server)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        release.url = f"http://127.0.0.1:{server.server_port}"
        monkeypatch.setattr(_server, "RELEASE_BASE_URL", release.url)
        return release

    yield start
    for server in servers:
        server.shutdown()
        server.server_close()


def spawn_worker(release: Release, cache: Path) -> subprocess.Popen[str]:
    return subprocess.Popen([sys.executable, "-c", WORKER, release.url, str(cache)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)


def finish(worker: subprocess.Popen[str]) -> str:
    output, errors = worker.communicate(timeout=60)
    assert worker.returncode == 0, errors
    return output.strip()


def wait_for(condition: Callable[[], bool]) -> None:
    deadline = time.monotonic() + 30
    while not condition():
        assert time.monotonic() < deadline
        time.sleep(0.01)


def leftovers(cache: Path) -> list[str]:
    names = {path.name for path in (cache / "eoka").iterdir()}
    server = f"eoka-server-{__version__}-{_server.asset_suffix()}"
    return sorted(names - {server, f"{server}.sha256", f"{server}.lock"})


def test_a_cut_connection_resumes_where_it_stopped(serve: Callable[..., Release], tmp_path: Path) -> None:
    release = serve(Reply(cut_after=CUT), Reply(cut_after=CUT), Reply())
    assert Path(_server.ensure_server_binary()).read_bytes() == BINARY
    assert release.offsets == [0, CUT, 2 * CUT]
    assert leftovers(tmp_path) == []


def test_a_server_that_ignores_range_starts_over(serve: Callable[..., Release]) -> None:
    release = serve(Reply(cut_after=CUT), Reply(ranges=False))
    assert Path(_server.ensure_server_binary()).read_bytes() == BINARY
    assert release.offsets == [0, CUT]


@pytest.mark.parametrize("first", [b"x" * len(BINARY), b"x" * (len(BINARY) * 2)])
def test_a_file_that_changed_between_tries_is_downloaded_whole(serve: Callable[..., Release], first: bytes) -> None:
    release = serve(Reply(first, cut_after=len(first) * 3 // 4), Reply(), Reply())
    assert Path(_server.ensure_server_binary()).read_bytes() == BINARY
    assert release.offsets[-1] == 0


def test_a_server_whose_ranges_are_always_wrong_fails(serve: Callable[..., Release]) -> None:
    release = serve(Reply(cut_after=CUT), Reply(b"y" * len(BINARY)), Reply(b"y" * len(BINARY)))
    with pytest.raises(EokaError, match="checksum mismatch"):
        _server.ensure_server_binary()
    assert release.offsets == [0, CUT, 0]


def test_wrong_bytes_are_refused_without_a_retry(serve: Callable[..., Release]) -> None:
    release = serve(Reply(b"tampered"))
    with pytest.raises(EokaError, match="checksum mismatch"):
        _server.ensure_server_binary()
    assert release.offsets == [0]


def test_a_missing_release_is_not_retried_and_a_busy_server_is(serve: Callable[..., Release]) -> None:
    missing = serve(Reply(status=404))
    with pytest.raises(EokaError, match="404"):
        _server.ensure_server_binary()
    assert missing.offsets == [0]
    busy = serve(Reply(status=503), Reply())
    assert Path(_server.ensure_server_binary()).read_bytes() == BINARY
    assert busy.offsets == [0, 0]


def test_a_connection_that_never_gets_further_fails(serve: Callable[..., Release]) -> None:
    release = serve(Reply(cut_after=CUT), Reply(cut_after=0))
    with pytest.raises(EokaError, match="bytes early"):
        _server.ensure_server_binary()
    assert release.offsets == [0, CUT, CUT, CUT]


def test_a_stalled_connection_is_dropped_and_resumed(serve: Callable[..., Release], monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_download, "IDLE_SECONDS", 1.0)
    hold = threading.Event()
    release = serve(Reply(cut_after=CUT, hold=hold), Reply())
    assert Path(_server.ensure_server_binary()).read_bytes() == BINARY
    hold.set()
    assert release.offsets == [0, CUT]


def test_a_server_that_never_answers_is_tried_once(serve: Callable[..., Release], monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(_download, "IDLE_SECONDS", 0.5)
    hold = threading.Event()
    release = serve(Reply(cut_after=0, hold=hold))
    with pytest.raises(EokaError, match="timed out"):
        _server.ensure_server_binary()
    hold.set()
    assert release.offsets == [0]


def test_eight_workers_share_one_download(serve: Callable[..., Release], tmp_path: Path) -> None:
    hold = threading.Event()
    release = serve(Reply(cut_after=CUT, hold=hold), Reply())
    workers = [spawn_worker(release, tmp_path) for _ in range(8)]
    wait_for(lambda: bool(release.offsets))
    hold.set()
    assert len({finish(worker) for worker in workers}) == 1
    assert release.offsets == [0, CUT]
    assert leftovers(tmp_path) == []


def test_a_killed_worker_does_not_block_the_next(serve: Callable[..., Release], tmp_path: Path) -> None:
    hold = threading.Event()
    release = serve(Reply(cut_after=CUT, hold=hold), Reply())
    killed = spawn_worker(release, tmp_path)
    wait_for(lambda: bool(release.offsets))
    waiting = spawn_worker(release, tmp_path)
    killed.kill()
    killed.communicate()
    assert Path(finish(waiting)).read_bytes() == BINARY
    hold.set()
    assert release.offsets == [0, 0]
    assert leftovers(tmp_path) == []


def test_waiters_stop_queueing_once_the_download_they_waited_for_failed(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    destination = tmp_path / "server"
    arrived: list[Path] = []
    acquire = _download._acquire

    def counted(path: Path) -> int | None:
        arrived.append(path)
        return acquire(path)

    monkeypatch.setattr(_download, "_acquire", counted)
    together = threading.Barrier(3)
    met: list[bool] = []

    def wait_in_line() -> None:
        with _download.download_turn(destination):
            together.wait(30)
            met.append(True)

    waiting = [threading.Thread(target=wait_in_line) for _ in range(3)]

    def fail_while_others_wait() -> None:
        with _download.download_turn(destination):
            for thread in waiting:
                thread.start()
            wait_for(lambda: len(arrived) == 4)
            raise RuntimeError

    with pytest.raises(RuntimeError):
        fail_while_others_wait()
    for thread in waiting:
        thread.join(30)
    assert met == [True] * 3


def test_a_cache_that_cannot_be_written_reports_the_install(serve: Callable[..., Release], tmp_path: Path) -> None:
    release = serve(Reply())
    (tmp_path / "eoka").write_text("not a directory")
    with pytest.raises(EokaError, match=r"installing the downloaded eoka-server in .* failed"):
        _server.ensure_server_binary()
    assert release.offsets == [0]
