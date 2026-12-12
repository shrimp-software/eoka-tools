from __future__ import annotations

import asyncio
import time
from typing import Any

import pytest

from eoka import (
    Click,
    Code,
    EokaError,
    ErrorClass,
    Fill,
    Navigate,
    OperationError,
    Outcome,
    RequestState,
    expect_text,
    expect_url_contains,
    launch,
    text,
)

from .conftest import Fake
from .fake_server import record


async def test_do_sends_one_action_and_returns_the_verified_receipt(fake: Fake) -> None:
    async with launch(server_path=fake.path) as browser:
        page = browser.page("P1")
        receipt = await page.fill("label:Email", "a@b.c", timeout=5)
        assert receipt.outcome == Outcome.VERIFIED_COMPLETE
        assert receipt.elapsed == 0.05
    params = fake.requests("actions.perform")[0]["params"]
    assert params["pageId"] == "P1"
    assert params["action"] == {"kind": "fill", "target": {"query": {"kind": "label", "text": "Email"}}, "value": "a@b.c", "input_mode": "sequential"}
    assert params["options"] == {"timeout_ms": 5000}
    assert len(params["operation_id"]) == 36


async def test_do_waits_on_a_running_operation(fake: Fake) -> None:
    fake.on("actions.perform", {"result": record("00000000-0000-4000-8000-000000000001", "click", state="running", outcome="unknown")})
    fake.on(
        "operations.wait",
        {"result": record("00000000-0000-4000-8000-000000000001", "click", state="running", outcome="unknown")},
        {"result": record("00000000-0000-4000-8000-000000000001", "click")},
    )
    async with launch(server_path=fake.path) as browser:
        receipt = await browser.page("P1").click(text("Save"), expect=expect_text("css:#status", "Saved"), operation_id="00000000-0000-4000-8000-000000000001")
        assert receipt.action == "click"
    waits = fake.requests("operations.wait")
    assert len(waits) == 2
    assert all(wait["params"]["id"] == "00000000-0000-4000-8000-000000000001" for wait in waits)
    assert 0 < waits[0]["params"]["timeout_ms"] <= 35_000
    options = fake.requests("actions.perform")[0]["params"]["options"]
    assert options["expect"]["kind"] == "text"
    assert options["timeout_ms"] == 30_000


async def test_a_click_without_expectation_is_refused_before_sending(fake: Fake) -> None:
    async with launch(server_path=fake.path) as browser:
        untyped: Any = browser.page("P1")
        with pytest.raises(OperationError) as caught:
            await untyped.do(Click("css:#go"))
    assert caught.value.code == Code.EXPECTATION_REQUIRED
    assert caught.value.not_sent
    assert not caught.value.uncertain
    assert "actions.perform" not in fake.methods()


async def test_a_failed_action_is_an_operation_error_with_its_record(fake: Fake) -> None:
    failed = record(
        "00000000-0000-4000-8000-000000000002",
        "click",
        outcome="outcome_unknown",
        error_code="expectation_failed",
        error={"code": "expectation_failed", "message": "status never said Saved", "hint": "check the expectation"},
    )
    fake.on("actions.perform", {"result": failed})
    async with launch(server_path=fake.path) as browser:
        with pytest.raises(OperationError) as caught:
            await browser.page("P1").do(Click("css:#go").expecting(expect_url_contains("/done")), operation_id="00000000-0000-4000-8000-000000000002")
    error = caught.value
    assert error.operation_id == "00000000-0000-4000-8000-000000000002"
    assert error.record is not None
    assert error.code == "expectation_failed"
    assert error.uncertain
    assert error.hint == "check the expectation"
    assert "click 'css:#go'" in str(error)


async def test_a_server_rejection_keeps_class_and_code(fake: Fake) -> None:
    fake.on("actions.perform", {"error": {"code": "Action", "message": "no element", "data": {"detail": {"code": "target_unavailable"}}}})
    async with launch(server_path=fake.path) as browser:
        with pytest.raises(OperationError) as caught:
            await browser.page("P1").do(Navigate("https://example.com"))
    assert caught.value.error_class == ErrorClass.ACTION
    assert caught.value.code == Code.TARGET_UNAVAILABLE
    assert caught.value.request_state == RequestState.ACKNOWLEDGED


async def test_an_operation_still_running_at_its_budget_is_reported(fake: Fake, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr("eoka._page.SERVER_GRACE", 0.2)
    running = {"result": record("00000000-0000-4000-8000-000000000003", "navigate", state="running", outcome="unknown")}
    fake.on("actions.perform", running)
    fake.on("operations.wait", {"delay": 0.05, **running})
    async with launch(server_path=fake.path) as browser:
        with pytest.raises(OperationError) as caught:
            await browser.page("P1").goto("https://example.com", timeout=0.3, operation_id="00000000-0000-4000-8000-000000000003")
    assert caught.value.code == Code.OPERATION_RUNNING
    assert caught.value.uncertain


async def test_cancelling_do_cancels_the_server_operation(fake: Fake) -> None:
    fake.on("actions.perform", {"hang": True})
    async with launch(server_path=fake.path) as browser:
        task = asyncio.create_task(browser.page("P1").fill("css:#q", "x", operation_id="00000000-0000-4000-8000-000000000004"))
        await asyncio.sleep(0.2)
        task.cancel()
        with pytest.raises(asyncio.CancelledError):
            await task
    cancels = fake.requests("operations.cancel")
    assert [cancel["params"] for cancel in cancels] == [{"id": "00000000-0000-4000-8000-000000000004"}]


async def test_read_and_extract_send_their_options(fake: Fake) -> None:
    fake.on("read", {"result": {"text": "# Title", "truncated": False}})
    fake.on("extract", {"result": {"groups": [], "truncated": False, "missing": ["price"]}})
    async with launch(server_path=fake.path) as browser:
        page = browser.page("P1")
        assert (await page.read(links=False, max_chars=100))["text"] == "# Title"
        assert (await page.extract(schema={"type": "object"}, max_rows=5))["missing"] == ["price"]
    assert fake.requests("read")[0]["params"] == {"pageId": "P1", "no_links": True, "max_chars": 100}
    assert fake.requests("extract")[0]["params"] == {"pageId": "P1", "schema": {"type": "object"}, "max_rows": 5}


async def test_reads_evaluate_and_waits(fake: Fake) -> None:
    fake.on("exists", {"result": {"exists": True}})
    async with launch(server_path=fake.path) as browser:
        page = browser.page("P1")
        assert await page.text() == "fixture text"
        assert await page.evaluate("(a, b) => a + b", 1, 1) == 2
        assert await page.exists("#main")
        await page.wait_until(expect_text("css:#status", "Saved"), timeout=2)
    evaluated = fake.requests("eval")[0]["params"]
    assert evaluated == {"pageId": "P1", "code": "(a, b) => a + b", "function": True, "arguments": [1, 1]}
    waited = fake.requests("wait")[0]["params"]
    assert waited["timeout"] == 2000
    assert waited["expect"]["kind"] == "text"


async def test_evaluation_errors_keep_their_class(fake: Fake) -> None:
    fake.on("eval", {"error": {"code": "Evaluation", "message": "ReferenceError: nope is not defined"}})
    async with launch(server_path=fake.path) as browser:
        with pytest.raises(EokaError) as caught:
            await browser.page("P1").evaluate("() => nope")
    assert caught.value.error_class == ErrorClass.EVALUATION
    assert "ReferenceError" in caught.value.message


async def test_agent_step_sends_one_line_targets(fake: Fake) -> None:
    observation = {"observation_id": "o1", "tab_id": "P1", "tabs": [], "controls": [], "truncated": False, "total_controls": 0, "warnings": []}
    fake.on("agent.step", {"result": {"status": "verified_complete", "operation_id": "00000000-0000-4000-8000-000000000005", "observation": observation}})
    async with launch(server_path=fake.path) as browser:
        page = browser.page("P1")
        await page.step(Fill("@main:3", "hello"))
    params = fake.requests("agent.step")[0]["params"]
    assert params["action"] == {"kind": "fill", "target": "@main:3", "value": "hello"}
    assert params["timeout_ms"] == 10_000


async def test_timeouts_are_validated_locally(fake: Fake) -> None:
    async with launch(server_path=fake.path) as browser:
        page = browser.page("P1")
        for bad in (0, -1, float("nan"), True):
            with pytest.raises(EokaError) as caught:
                await page.text(timeout=bad)
            assert caught.value.code == Code.INVALID_PARAMS
        started = time.monotonic()
        with pytest.raises(OperationError):
            await page.goto("https://example.com", timeout=10**9)
        assert time.monotonic() - started < 1
    assert "text" not in fake.methods()


async def test_operation_ids_must_be_uuids(fake: Fake) -> None:
    async with launch(server_path=fake.path) as browser:
        with pytest.raises(OperationError) as caught:
            await browser.page("P1").fill("css:#q", "x", operation_id="order-42")
    assert caught.value.code == Code.INVALID_PARAMS
    assert caught.value.not_sent
    assert caught.value.operation_id == "order-42"
    assert "actions.perform" not in fake.methods()


def test_a_failure_names_the_url_it_was_given_without_query() -> None:
    from eoka._page import _subject

    assert _subject({"kind": "navigate", "url": "https://a.example/x?token=1#f"}) == "navigate 'https://a.example/x'"
    assert _subject({"kind": "navigate", "url": "/page2.html?q=1"}) == "navigate '/page2.html'"
    assert _subject({"kind": "navigate", "url": "about:blank"}) == "navigate 'about:blank'"
