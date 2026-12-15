from __future__ import annotations

import hashlib
import io
import os
import time
import urllib.request
from pathlib import Path
from typing import Any

import pytest

from eoka import Code, EokaError, __version__, _server


@pytest.mark.parametrize(
    ("system", "machine", "suffix"),
    [
        ("Linux", "x86_64", "linux-amd64"),
        ("Linux", "aarch64", "linux-arm64"),
        ("Darwin", "arm64", "darwin-arm64"),
        ("Windows", "AMD64", "windows-amd64.exe"),
    ],
)
def test_asset_suffix_matches_release_assets(system: str, machine: str, suffix: str) -> None:
    assert _server.asset_suffix(system, machine) == suffix


def test_unsupported_platform_is_a_launch_error() -> None:
    with pytest.raises(EokaError) as caught:
        _server.asset_suffix("Windows", "arm64")
    assert caught.value.code == Code.LAUNCH_FAILED


class Release:
    def __init__(self, monkeypatch: pytest.MonkeyPatch, binary: bytes, listed: bytes | None = None) -> None:
        self.binary = binary
        self.asset = f"eoka-server-{_server.asset_suffix()}"
        digest = hashlib.sha256(listed if listed is not None else binary).hexdigest()
        self.sums = f"{digest}  {self.asset}\n".encode()
        self.fetched: list[str] = []
        monkeypatch.setattr(urllib.request, "urlopen", self.urlopen)

    def urlopen(self, request: urllib.request.Request, timeout: float) -> Any:
        url = request.full_url
        self.fetched.append(url)
        assert url.startswith(f"{_server.RELEASE_BASE_URL}/v{__version__}/")
        return io.BytesIO(self.sums if url.endswith("SHA256SUMS") else self.binary)


@pytest.fixture
def cache(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    monkeypatch.setenv("XDG_CACHE_HOME", str(tmp_path))
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path))
    monkeypatch.setattr(_server, "cache_root", lambda: tmp_path)
    monkeypatch.setattr(_server, "SERVER_SHA256", {})
    return tmp_path


def test_download_is_verified_cached_and_reused(cache: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    release = Release(monkeypatch, b"server bytes")
    path = Path(_server.ensure_server_binary())
    assert path == cache / "eoka" / f"eoka-server-{__version__}-{_server.asset_suffix()}"
    assert path.read_bytes() == b"server bytes"
    assert os.access(path, os.X_OK)
    assert len(release.fetched) == 2
    assert Path(_server.ensure_server_binary()) == path
    assert len(release.fetched) == 2


def test_a_checksum_mismatch_installs_nothing(cache: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    Release(monkeypatch, b"tampered", listed=b"original")
    with pytest.raises(EokaError) as caught:
        _server.ensure_server_binary()
    assert caught.value.code == Code.LAUNCH_FAILED
    assert "checksum mismatch" in str(caught.value)
    assert not (cache / "eoka").exists() or not any((cache / "eoka").iterdir())


def test_an_embedded_checksum_wins_over_the_release_list(cache: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    release = Release(monkeypatch, b"server bytes", listed=b"server bytes")
    monkeypatch.setattr(_server, "SERVER_SHA256", {release.asset: hashlib.sha256(b"other").hexdigest()})
    with pytest.raises(EokaError):
        _server.ensure_server_binary()
    assert not any(url.endswith("SHA256SUMS") for url in release.fetched)


def test_a_modified_cached_binary_is_downloaded_again(cache: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    release = Release(monkeypatch, b"server bytes")
    path = Path(_server.ensure_server_binary())
    path.write_bytes(b"modified")
    _server.ensure_server_binary()
    assert path.read_bytes() == b"server bytes"
    assert len(release.fetched) == 4


def test_resolution_order(monkeypatch: pytest.MonkeyPatch, tmp_path: Path) -> None:
    monkeypatch.setenv("EOKA_SERVER_BIN", "/opt/env-server")
    assert _server.resolve_server("/opt/explicit", True) == ("/opt/explicit", _server.Source.CONFIGURED)
    assert _server.resolve_server(None, True) == ("/opt/env-server", _server.Source.CONFIGURED)
    monkeypatch.delenv("EOKA_SERVER_BIN")
    monkeypatch.setenv("PATH", str(tmp_path))
    with pytest.raises(EokaError) as caught:
        _server.resolve_server(None, False)
    assert "EOKA_SERVER_BIN" in str(caught.value)
    found = tmp_path / "eoka-server"
    found.write_text("#!/bin/sh\n")
    found.chmod(0o755)
    assert _server.resolve_server(None, False) == (str(found), _server.Source.PATH)


def test_the_source_tree_embeds_no_checksums() -> None:
    from eoka import _release

    assert _release.SERVER_SHA256 == {}


def test_release_checksums_are_embedded_for_every_asset(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    import importlib.util

    script = Path(__file__).resolve().parents[1] / "scripts" / "embed_checksums.py"
    spec = importlib.util.spec_from_file_location("embed_checksums", script)
    assert spec is not None
    assert spec.loader is not None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    target = tmp_path / "_release.py"
    monkeypatch.setattr(module, "TARGET", target)
    sums = tmp_path / "SHA256SUMS"
    lines = [f"{index:064x}  {asset}" for index, asset in enumerate(module.ASSETS)]
    sums.write_text("\n".join([*lines, f"{'f' * 64}  eoka-x86_64-unknown-linux-gnu.tar.gz"]) + "\n")
    monkeypatch.setattr("sys.argv", ["embed_checksums.py", str(sums)])
    module.main()
    namespace: dict[str, object] = {}
    exec(target.read_text(), namespace)
    assert namespace["SERVER_SHA256"] == {asset: f"{index:064x}" for index, asset in enumerate(module.ASSETS)}
    sums.write_text(lines[0] + "\n")
    with pytest.raises(SystemExit):
        module.main()


def test_servers_unused_for_a_week_are_removed(cache: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    Release(monkeypatch, b"server bytes")
    suffix = _server.asset_suffix()
    directory = cache / "eoka"
    directory.mkdir()
    week_ago = time.time() - 8 * 24 * 60 * 60

    def cached(name: str, used: float) -> Path:
        binary = directory / name
        for path in (binary, binary.with_name(binary.name + ".sha256")):
            path.write_bytes(b"x")
            os.utime(path, (used, used))
        return binary

    stale = cached(f"eoka-server-0.1.0-{suffix}", week_ago)
    recent = cached(f"eoka-server-0.2.0-{suffix}", time.time())
    other = cached("eoka-server-0.1.0-other-platform", week_ago)
    _server.ensure_server_binary()
    assert not stale.exists()
    assert not stale.with_name(stale.name + ".sha256").exists()
    assert recent.exists()
    assert other.exists()
