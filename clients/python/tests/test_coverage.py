from __future__ import annotations

import ast
import base64
import inspect
from datetime import UTC, datetime
from pathlib import Path
from typing import Any, cast

import pytest

import eoka
from eoka import Code, EokaError, OperationError, ScriptRunError, expect_text, launch, sync

from .conftest import Fake
from .fake_server import record

OP = "00000000-0000-4000-8000-0000000000aa"
REC = "00000000-0000-4000-8000-0000000000bb"
RECORDING = {"recordingId": REC, "pageId": "P1", "state": "running", "path": "/tmp/out.mp4"}
ARTIFACT = {"path": "/tmp/out.mp4", "bytes": 10, "mimeType": "video/mp4"}
OBSERVATION = {"observation_id": "o1", "tab_id": "P1", "tabs": [], "controls": [], "truncated": False, "total_controls": 0, "warnings": []}
RUN = {"status": "verified_complete", "name": "flow", "total": 1, "completed": 1, "steps": [{"index": 0, "action": "click"}], "remaining": []}

REPLIES: dict[str, Any] = {
    "info": {"title": "Fixture", "url": "https://example.com/"},
    "get_text": "Saved",
    "get_attribute": {"value": "/next"},
    "exists": {"exists": False},
    "frames": [{"id": "F1", "url": "https://example.com/"}],
    "click_shadow": {"frame_id": "F1", "selector": "#host >>> button", "x": 1.5, "y": 2.5},
    "captcha.turnstile": {"tab_id": "P1", "clicks": 1, "elapsed_ms": 900},
    "page.solve_captcha": {"injection": {"kind": "recaptcha", "updated_count": 1, "created": [], "callbacks": [], "errors": []}},
    "page.capture_state": {"state": {"cookies": [], "userAgent": "UA", "url": "https://example.com/", "localStorage": {"k": "v"}}},
    "fetch": {
        "url": "https://example.com/a",
        "status": 200,
        "status_text": "OK",
        "type": "basic",
        "redirected": False,
        "headers": {},
        "body": "hi",
        "truncated": False,
        "bytes_read": 2,
    },
    "screenshot": [{"dataBase64": base64.b64encode(b"\x89PNG").decode()}, ARTIFACT],
    "recording.start": RECORDING,
    "recording.get": RECORDING,
    "recording.stop": {**RECORDING, "state": "completed", "artifact": ARTIFACT},
    "recording.cancel": {**RECORDING, "state": "cancelled"},
    "script.save": {"yaml": "steps: []", "name": "flow", "url": "https://example.com/", "steps": 1, "params": [], "warnings": []},
    "script.run": [RUN, {**RUN, "status": "outcome_unknown", "completed": 0, "remaining": [{"index": 0, "action": "click"}]}],
    "script.show": {"steps": [{"action": "click"}], "dropped": 0},
    "script.clear": {"cleared": 3},
    "live.start": {"url": "http://127.0.0.1:4100/#t", "control": False, "viewers": 0},
    "live.handoff": {
        "url": "http://127.0.0.1:4100/#t",
        "control": True,
        "viewers": 0,
        "tab_id": "P1",
        "handoff": {"reason": "Enter the code", "state": "with_human", "requested_at_ms": 1},
    },
    "live.wait": {
        "url": "http://127.0.0.1:4100/#t",
        "control": False,
        "viewers": 1,
        "handoff": {"reason": "Enter the code", "state": "returned", "note": "done", "requested_at_ms": 1, "ended_at_ms": 2},
    },
    "live.stop": {"stopped": True, "handoff": {"reason": "Enter the code", "state": "returned", "requested_at_ms": 1, "ended_at_ms": 2}},
    "agent.observe": OBSERVATION,
    "operations.list": [record(OP, "click")],
    "operations.get": record(OP, "click"),
    "operations.wait": record(OP, "click"),
    "operations.cancel": record(OP, "click", outcome="not_dispatched"),
    "browser.close_tab": {"cleanupError": None},
}


async def test_every_page_and_browser_call_reaches_its_method(fake: Fake, tmp_path: Path) -> None:
    for method, reply in REPLIES.items():
        steps = reply if isinstance(reply, list) and method in ("screenshot", "script.run") else [reply]
        fake.on(method, *({"result": step} for step in steps))
    upload = tmp_path / "file.txt"
    upload.write_text("x")
    async with launch(server_path=fake.path) as browser:
        page = await browser.new_page()
        saved = expect_text("css:#status", "Saved")
        for receipt in (
            await page.goto("https://example.com", referrer="https://ref.example"),
            await page.back(),
            await page.forward(),
            await page.reload(),
            await page.hover("css:#menu", human=True),
            await page.focus("label:Email"),
            await page.scroll_into_view("css:footer"),
            await page.fill("label:Email", "a@b.c", human=True),
            await page.type("label:Email", "d", expect=saved),
            await page.select("css:#size", "s", "m"),
            await page.upload("css:input[type=file]", upload),
            await page.double_click("text:Row", expect=saved),
            await page.press_key("Enter", expect=saved),
            await page.submit("css:form", expect=saved),
            await page.drag("css:#knob", 10, -5, expect=saved),
        ):
            assert receipt.outcome == eoka.Outcome.VERIFIED_COMPLETE
        assert await page.title() == "Fixture"
        assert await page.url() == "https://example.com/"
        assert await page.get_text("#status") == "Saved"
        assert await page.get_attribute("a", "href") == "/next"
        assert await page.exists("#nope") is False
        assert await page.content() == "fixture text"
        assert await page.evaluate_raw("1 + 1") == {"value": 2}
        await page.execute("() => window.scrollTo(0, 0)")
        await page.execute_raw("window.x = 1")
        await page.wait_for("#main", timeout=1)
        await page.wait_for_visible("css:#main", timeout=1)
        await page.wait_for_text("Welcome", timeout=1)
        assert [frame.id for frame in await page.frames()] == ["F1"]
        assert (await page.click_shadow("#host >>> button")).x == 1.5
        assert (await page.solve_turnstile(timeout=5)).clicks == 1
        assert (await page.solve_captcha(api_key="k", website_url="https://example.com", website_key="s")).kind == "recaptcha"
        state = await page.capture_state()
        assert state["user_agent"] == "UA"
        assert state["local_storage"] == {"k": "v"}
        await page.restore_state(state)
        with pytest.raises(EokaError) as camel:
            await page.restore_state(cast("eoka.BrowserState", {"cookies": [], "userAgent": "UA", "url": "x"}))
        assert "user_agent" in str(camel.value)
        response = await page.fetch("https://example.com/a", method="GET")
        assert response.status == 200
        assert response.ok
        assert (await page.fetch_bounded("https://example.com/a", 10)).bytes_read == 2
        assert await page.screenshot(format="jpeg", quality=80) == b"\x89PNG"
        assert (await page.screenshot_to_file(tmp_path / "shot.png", clip={"x": 0, "y": 0, "width": 10, "height": 10})).bytes == 10
        await page.set_viewport(640, 360, 2)
        await page.reset_viewport()
        await page.mouse_move(1, 2)
        await page.mouse_down(1, 2, "right")
        await page.mouse_up(1, 2, "right")
        await page.key_down("Shift")
        await page.key_up("Shift")
        await page.release_all_inputs()
        assert (await page.observe(max_controls=5)).observation_id == "o1"
        assert (await page.save_script(name="flow")).steps == 1
        assert (await page.run_script("steps: []", params={"q": "x"}, base_dir=tmp_path)).completed == 1
        with pytest.raises(ScriptRunError) as stopped:
            await page.run_script("steps: []")
        assert stopped.value.result.remaining[0].action == "click"
        assert (await page.show_script()).dropped == 0
        assert await page.clear_script() == 3
        assert not (await page.start_live_view()).control
        handed = await page.handoff("Enter the code")
        assert handed.handoff is not None
        assert handed.handoff.state == eoka.HandoffState.WITH_HUMAN
        back = await page.wait_for_handback(timeout=5)
        assert back.handoff is not None
        assert back.handoff.note == "done"
        stopped_handoff = await page.stop_live_view()
        assert stopped_handoff is not None
        assert stopped_handoff.ended_at_ms == 2
        recording = await page.record(tmp_path / "out.mp4", fps=30, recording_id=REC)
        assert recording.id == REC
        assert recording.record is not None
        assert (await recording.status()).state == eoka.RecordingState.RUNNING
        assert (await recording.stop()).mime_type == "video/mp4"
        assert (await browser.recording(REC).cancel()).state == eoka.RecordingState.CANCELLED
        started = await page.perform(eoka.Fill("css:#q", "x"), operation_id=OP)
        assert started.id == OP
        assert (await browser.operation(OP)).id == OP
        assert (await browser.wait_operation(OP, timeout=1)).state == eoka.OperationState.FINISHED
        assert (await browser.cancel_operation(OP)).outcome == eoka.Outcome.NOT_DISPATCHED
        assert len(await browser.operations(limit=5, before=datetime.now(UTC))) == 1
        assert [item.id for item in await browser.pages()] == ["P1"]
        assert page.has_capability("nativeRecording")
        assert await page.invoke("text") == "fixture text"
        assert cast("object", await page.ops.cookies()) == {}
        await browser.close_tab("P1")
        async with browser.page("P1") as scoped:
            assert scoped.id == "P1"
    methods = fake.methods()
    for method in (
        "emulate",
        "mouse.down",
        "key.up",
        "release_all_inputs",
        "script.run",
        "recording.cancel",
        "operations.list",
        "cookies",
        "browser.close_tab",
    ):
        assert method in methods, method
    shot = fake.requests("screenshot")[1]["params"]
    assert shot["clip"] == {"x": 0, "y": 0, "width": 10, "height": 10}
    assert fake.requests("page.restore_state")[0]["params"]["state"]["userAgent"] == "UA"
    assert fake.requests("operations.list")[0]["params"]["limit"] == 5


async def test_local_value_checks_refuse_before_sending(fake: Fake, tmp_path: Path) -> None:
    async with launch(server_path=fake.path) as browser:
        page = browser.page("P1")
        untyped: Any = page
        refusals: list[Any] = [
            untyped.fetch("https://example.com", redirect="bogus"),
            untyped.mouse_down(0, 0, "side"),
            page.screenshot(clip={"x": 0}),
            untyped.screenshot(format="gif"),
            page.set_viewport(0, 10),
            page.observe(max_controls=500),
            page.record(tmp_path / "a.mp4", recording_id="nope"),
            browser.recording(REC).stop(timeout=0),
            browser.operations(limit=0),
            page.upload("css:input"),
        ]
        for call in refusals:
            with pytest.raises(EokaError) as caught:
                await call
            assert caught.value.code == Code.INVALID_PARAMS, caught.value
            assert caught.value.not_sent
        with pytest.raises(OperationError) as mode:
            await page.do(eoka.Fill("css:#q", "x", mode=cast("eoka.InputMode", "bogus")))
        assert mode.value.code == Code.INVALID_PARAMS
        with pytest.raises(EokaError):
            eoka.Expectation("nope")
    assert [method for method in fake.methods() if method not in ("server.hello", "browser.launch", "server.shutdown", "exit")] == []


def test_constructors_are_not_for_applications() -> None:
    for cls in (eoka.Browser, eoka.Page, eoka.Recording, eoka.BrowserStart, sync.Browser, sync.Page, sync.Recording):
        with pytest.raises(TypeError):
            cls()


def _called_names() -> set[str]:
    names: set[str] = set()
    for path in Path(__file__).parent.glob("test_*.py"):
        for node in ast.walk(ast.parse(path.read_text(encoding="utf-8"))):
            if isinstance(node, ast.Attribute):
                names.add(node.attr)
    return names


@pytest.mark.parametrize("cls", [eoka.Browser, eoka.Page, eoka.Recording])
def test_every_public_method_is_exercised(cls: type) -> None:
    public = {name for name, value in vars(cls).items() if not name.startswith("_") and (inspect.isfunction(value) or isinstance(value, property))}
    assert sorted(public - _called_names()) == []
