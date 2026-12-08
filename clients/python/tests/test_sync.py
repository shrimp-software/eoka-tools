from __future__ import annotations

import asyncio
import inspect
import threading

import pytest

import eoka
from eoka import Code, EokaError, OperationError, expect_text, ops, sync

from .conftest import Fake


def test_sync_api_runs_the_same_session(fake: Fake) -> None:
    with sync.launch(server_path=fake.path) as browser:
        page = browser.new_page()
        assert page.id == "P1"
        assert page.text() == "fixture text"
        receipt = page.fill("css:#q", "hello")
        assert receipt.action == "fill"
        assert isinstance(page.ops, ops.SyncOperations)
        page.wait_until(expect_text("css:#status", "Saved"))
        with pytest.raises(OperationError):
            page.click("#no-prefix", expect=expect_text("css:#s", "x"))
    assert browser.closed
    assert fake.methods()[-2:] == ["server.shutdown", "exit"]


def test_sync_errors_are_the_async_errors(fake: Fake) -> None:
    fake.on("text", {"error": {"code": "PageUnresponsive", "message": "renderer is busy"}})
    with sync.launch(server_path=fake.path) as browser:
        with pytest.raises(EokaError) as caught:
            browser.page("P1").text()
        assert caught.value.error_class == eoka.ErrorClass.PAGE_UNRESPONSIVE
        assert "browser.new_page" in str(caught.value)


def test_sync_api_works_inside_a_running_event_loop(fake: Fake) -> None:
    async def inside() -> str:
        with sync.launch(server_path=fake.path) as browser:
            return browser.page("P1").text()

    assert asyncio.run(inside()) == "fixture text"


def test_sync_browser_can_be_used_from_another_thread(fake: Fake) -> None:
    results: list[str] = []
    with sync.launch(server_path=fake.path) as browser:
        worker = threading.Thread(target=lambda: results.append(browser.page("P1").text()))
        worker.start()
        worker.join(10)
    assert results == ["fixture text"]


def test_invalid_options_raise_before_starting(fake: Fake) -> None:
    with pytest.raises(EokaError) as caught:
        sync.launch(server_path=fake.path, viewport=(1, -1))
    assert caught.value.code == Code.INVALID_PARAMS
    assert fake.methods() == []


def test_sync_surface_mirrors_async() -> None:
    for name in ("Browser", "Page", "Recording"):
        asynchronous = getattr(eoka, name)
        synchronous = getattr(sync, name)
        public = {member for member, value in vars(asynchronous).items() if callable(value) or isinstance(value, property)}
        public = {member for member in public if not member.startswith("_")}
        mirrored = {member for member in vars(synchronous) if not member.startswith("_")}
        assert public <= mirrored, f"sync.{name} lacks {sorted(public - mirrored)}"
        for member in public:
            value = getattr(asynchronous, member)
            if inspect.iscoroutinefunction(value):
                assert not inspect.iscoroutinefunction(getattr(synchronous, member))
            if callable(value) and not isinstance(value, property):
                assert getattr(synchronous, member).__doc__ == value.__doc__, f"sync.{name}.{member} docstring differs"
