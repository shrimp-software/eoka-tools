from __future__ import annotations

import json
import os
import sys
import threading
import time
from typing import Any

METHODS = [
    "server.hello",
    "server.shutdown",
    "browser.launch",
    "browser.connect",
    "browser.new_page",
    "browser.tabs",
    "browser.close_tab",
    "actions.perform",
    "operations.get",
    "operations.wait",
    "operations.cancel",
    "operations.list",
    "agent.observe",
    "agent.step",
    "text",
    "content",
    "info",
    "frames",
    "eval",
    "exec",
    "exists",
    "wait",
    "get_text",
    "get_attribute",
    "screenshot",
    "emulate",
    "cookies",
    "fetch",
    "release_all_inputs",
    "recording.start",
    "recording.get",
    "recording.stop",
    "recording.cancel",
    "script.save",
    "script.run",
    "script.show",
    "script.clear",
]

CAPABILITIES = [
    "durableActions",
    "operationCancellation",
    "gracefulShutdown",
    "screenshotOptions",
    "screenshotFile",
    "nativeRecording",
    "viewportEmulation",
    "cloudflareAutoSolve",
    "pageBlockers",
]


def receipt(action: str, outcome: str = "verified_complete") -> dict[str, Any]:
    return {
        "action": action,
        "outcome": outcome,
        "dispatch": "acknowledged",
        "target_id": "T1",
        "started_at_ms": 1_700_000_000_000,
        "finished_at_ms": 1_700_000_000_050,
        "elapsed_ms": 50,
    }


def record(identifier: str, action: str, state: str = "finished", outcome: str = "verified_complete", **extra: Any) -> dict[str, Any]:
    value: dict[str, Any] = {
        "id": identifier,
        "runtime_id": "R1",
        "target_id": "T1",
        "action": action,
        "state": state,
        "outcome": outcome,
        "dispatch_intent": True,
        "preparation_intent": True,
        "started_at_ms": 1_700_000_000_000,
    }
    if state == "finished":
        value["finished_at_ms"] = 1_700_000_000_050
        value["receipt"] = receipt(action, outcome)
    value.update(extra)
    return value


def hello() -> dict[str, Any]:
    return {
        "protocol": {"major": 4, "minor": 0},
        "serverVersion": os.environ.get("EOKA_FAKE_VERSION", "fake-server"),
        "coreVersion": "fake-core",
        "methods": METHODS,
        "capabilities": CAPABILITIES,
        "limits": {"maxMessageBytes": 32 * 1024 * 1024, "maxInFlight": 128},
    }


class Server:
    def __init__(self) -> None:
        self.script: dict[str, list[dict[str, Any]]] = json.loads(os.environ.get("EOKA_FAKE_SCRIPT", "{}"))
        self.log_path = os.environ.get("EOKA_FAKE_LOG")
        self.lock = threading.Lock()
        self.operations: dict[str, dict[str, Any]] = {}

    def log(self, entry: dict[str, Any]) -> None:
        if self.log_path:
            with self.lock, open(self.log_path, "a", encoding="utf-8") as handle:
                handle.write(json.dumps(entry) + "\n")

    def send(self, message: dict[str, Any]) -> None:
        data = json.dumps(message) + "\n"
        with self.lock:
            sys.stdout.write(data)
            sys.stdout.flush()

    def scripted(self, method: str) -> dict[str, Any] | None:
        with self.lock:
            queue = self.script.get(method)
            if not queue:
                return None
            return queue.pop(0) if len(queue) > 1 else queue[0]

    def default(self, method: str, params: dict[str, Any]) -> Any:
        if method == "server.hello":
            return hello()
        if method == "browser.launch":
            return {"ownership": "owned", "browserVersion": "Chrome/156.0.0.0"}
        if method == "browser.connect":
            return {"ownership": "borrowed", "browserVersion": "Chrome/156.0.0.0"}
        if method == "browser.new_page":
            return {"pageId": "P1"}
        if method == "browser.tabs":
            return {"tabs": [{"id": "P1", "title": "Fixture", "url": "about:blank"}]}
        if method == "actions.perform":
            value = record(params["operation_id"], params["action"]["kind"])
            self.operations[params["operation_id"]] = value
            return value
        if method in ("operations.wait", "operations.get"):
            return self.operations.get(params["id"]) or record(params["id"], "click")
        if method == "operations.cancel":
            return record(params["id"], "click", outcome="not_dispatched")
        if method in ("text", "content"):
            return "fixture text"
        if method == "eval":
            return {"value": 2} if params.get("raw") else 2
        return {}

    def handle(self, request: dict[str, Any]) -> None:
        method = request.get("method", "")
        params = request.get("params") or {}
        self.log({"method": method, "params": params})
        step = self.scripted(method) or {}
        if step.get("delay"):
            time.sleep(step["delay"])
        if step.get("hang"):
            return
        if step.get("exit") is not None:
            sys.stdout.flush()
            os._exit(step["exit"])
        if step.get("raw") is not None:
            with self.lock:
                sys.stdout.write(step["raw"])
                sys.stdout.flush()
            return
        if "error" in step:
            self.send({"id": request["id"], "error": step["error"]})
        else:
            result = step["result"] if "result" in step else self.default(method, params)
            self.send({"id": request["id"], "result": result})
        if method == "server.shutdown" and "error" not in step:
            self.log({"method": "exit"})
            os._exit(0)

    def run(self) -> None:
        if os.environ.get("EOKA_FAKE_PID_FILE"):
            with open(os.environ["EOKA_FAKE_PID_FILE"], "w", encoding="utf-8") as handle:
                handle.write(str(os.getpid()))
        for line in sys.stdin:
            request = json.loads(line)
            threading.Thread(target=self.handle, args=(request,), daemon=True).start()
        self.log({"method": "eof"})


if __name__ == "__main__":
    Server().run()
