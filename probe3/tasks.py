"""Multi-step tasks on bot-protected sites: search, open a result, clear a challenge.

The scoreboard proves the first page loads; this proves an agent can keep going.
Each site in tasks.json is a list of steps run through the eoka CLI. After every
step the page is classified with the scoreboard's probe; a task stops at the
first step that fails or lands on a block or challenge page.
"""

import argparse
import json
import os
import re
import subprocess
import sys
import time
import uuid
from pathlib import Path

import classify

ROOT = Path(__file__).resolve().parent
PROBE = (ROOT / "probe.js").read_text()


class Eoka:
    def __init__(self, binary, headless, input_mode):
        self.binary = binary
        self.headless = headless
        self.human = input_mode in ("human", "mixed")
        self.dwell = input_mode == "dwell"
        self.click_focus = input_mode == "clickfocus"
        self.human_typing = input_mode == "human"
        self.default = input_mode == "default"
        self.session = f"tasks-{uuid.uuid4().hex[:10]}"

    def run(self, *args, timeout=90):
        mode = "--headless" if self.headless else "--headed"
        command = [self.binary, "--json", "--session", self.session, mode, *args]
        try:
            done = subprocess.run(command, text=True, capture_output=True, timeout=timeout)
        except subprocess.TimeoutExpired:
            return {"ok": False, "error": f"{args[0]} timed out"}
        try:
            return json.loads(done.stdout) if done.stdout.strip() else {"ok": False, "error": done.stderr[-300:]}
        except json.JSONDecodeError:
            return {"ok": False, "error": done.stdout[:300]}

    def action(self, action, expect=None, timeout_ms=30000):
        body = {"operation_id": str(uuid.uuid4()), "action": action, "options": {"timeout_ms": timeout_ms}}
        if expect:
            body["options"]["expect"] = expect
        else:
            body["exploratory"] = True
        return self.run("action", json.dumps(body), timeout=timeout_ms / 1000 + 30)

    def close(self):
        subprocess.run([self.binary, "--session", self.session, "kill"], capture_output=True, timeout=30)


def css(selector):
    return {"query": {"kind": "css", "selector": selector}, "index": 0}


def failure(reply):
    data = reply.get("data") or {}
    if reply.get("ok") and data.get("outcome") in (None, "verified_complete"):
        return None
    error = data.get("error") or reply.get("error_detail") or reply.get("error") or {}
    if isinstance(error, dict):
        return f"{error.get('code', data.get('outcome'))}: {str(error.get('message', ''))[:160]}"
    return str(error)[:200]


def snapshot(eoka):
    reply = eoka.run("eval", PROBE, "--max-size", "200000", timeout=40)
    return reply.get("data") if reply.get("ok") else None


def settle(eoka, seconds=15):
    """Poll the page until it classifies as a pass or time runs out."""
    deadline = time.monotonic() + seconds
    result, snap = {"verdict": "error", "reason": "no snapshot", "signals": []}, None
    while True:
        time.sleep(2.5)
        snap = snapshot(eoka) or snap
        if snap:
            result = classify.classify_protected(snap)
        if result["verdict"] == "pass" or time.monotonic() > deadline:
            return result, snap


CONSENT = [
    "#onetrust-accept-btn-handler",
    "button#truste-consent-button",
    "button[data-testid='uc-accept-all-button']",
    "button#didomi-notice-agree-button",
    "button[aria-label='Close']",
]


def dismiss_banners(eoka):
    """Click a consent or modal close button if one shows; never fails the task."""
    for selector in CONSENT:
        reply = eoka.run("exists", selector, timeout=20)
        if reply.get("ok") and (reply.get("data") is True or (reply.get("data") or {}).get("exists")):
            eoka.action({"kind": "click", "target": css(selector), "human": eoka.human}, timeout_ms=5000)


def follow(eoka, reply):
    """Make a verified destination tab current, as `eoka step` does."""
    data = reply.get("data") or {}
    destination = (data.get("receipt") or {}).get("destination_target_id")
    if destination and destination != data.get("target_id"):
        eoka.run("tab", "switch", destination, timeout=30)


def click_action(eoka, selector):
    action = {"kind": "click", "target": css(selector)}
    if not eoka.default:
        action["human"] = eoka.human
    return action


def run_step(eoka, step):
    """Run one step; returns an error string or None."""
    if "open" in step:
        reply = eoka.run("open", step["open"], "--action-timeout-ms", "45000", timeout=90)
        code = ((reply.get("data") or {}).get("error_code")) or ""
        error = None if reply.get("ok") or code == "navigation_timeout" else failure(reply)
        if not error:
            time.sleep(3)
            dismiss_banners(eoka)
        return error
    if "fill" in step:
        mode = "human" if eoka.human_typing else "sequential"
        if eoka.click_focus:
            # A person's click into the field, then machine-speed keys.
            eoka.action({"kind": "click", "target": css(step["fill"]), "human": True})
        fill = {"kind": "fill", "target": css(step["fill"]), "value": step["text"]}
        if not eoka.default:
            fill["input_mode"] = mode
        reply = eoka.action(fill)
        if failure(reply) or not step.get("enter"):
            return failure(reply)
        if eoka.dwell:
            # As long on the page as human typing would take, at machine speed.
            time.sleep(0.27 * len(step["text"]))
        expect = {"kind": "url", "value": step["expect_url"], "contains": True}
        reply = eoka.action({"kind": "press_key", "key": "Enter"}, expect)
        follow(eoka, reply)
        return failure(reply)
    if "click" in step:
        expect = {"kind": "url", "value": step["expect_url"], "contains": True}
        reply = eoka.action(click_action(eoka, step["click"]), expect)
        follow(eoka, reply)
        return failure(reply)
    if "continue" in step:
        # Amazon's "Click the button below to continue shopping" interstitial.
        reply = eoka.run("exists", step["continue"], timeout=20)
        if reply.get("ok") and (reply.get("data") is True or (reply.get("data") or {}).get("exists")):
            reply = eoka.action(click_action(eoka, step["continue"]))
            time.sleep(3)
            step["value"] = "clicked"
            error = failure(reply)
            return None if not error or error.startswith("outcome_unknown") else error
        return None
    if "turnstile" in step:
        reply = eoka.run("captcha", "turnstile", timeout=120)
        return failure(reply)
    if "checkbox" in step:
        view = eoka.run("view")
        controls = (view.get("data") or {}).get("controls") or []
        box = next((c for c in controls if step["checkbox"].lower() in (c.get("name") or "").lower()), None)
        if not box:
            return "checkbox not found"
        click = {"action": {"kind": "click", "target": box["target"], "human": True}, "mode": "explore"}
        eoka.run("step", json.dumps(click))
        time.sleep(4)
        after = eoka.run("view")
        for control in (after.get("data") or {}).get("controls") or []:
            if control.get("target") == box["target"]:
                return None if control.get("checked") else "not checked (image challenge?)"
        return "checkbox gone"
    if "read" in step:
        time.sleep(step.get("wait_s", 5))
        snap = snapshot(eoka) or {}
        match = re.search(step["read"], snap.get("text", ""))
        step["value"] = match.group(1) if match else None
        return None if match else "pattern not found"
    return f"unknown step {step}"


def run_task(eoka, task):
    steps = []
    for index, step in enumerate(task["steps"]):
        started = time.monotonic()
        error = run_step(eoka, step)
        result, snap = settle(eoka, 15 if index == 0 else 8)
        if result["verdict"] == "empty" and task.get("short_pages"):
            result = {"verdict": "pass", "signals": []}
        snap = snap or {}
        steps.append({
            "step": index,
            "kind": next(iter(step)),
            "error": error,
            "verdict": result["verdict"],
            "signals": result.get("signals", []),
            "value": step.get("value"),
            "url": snap.get("url"),
            "title": (snap.get("title") or "")[:120],
            "excerpt": (snap.get("text") or "")[:200].replace("\n", " "),
            "seconds": round(time.monotonic() - started, 1),
        })
        solver_next = index + 1 < len(task["steps"]) and {"turnstile", "checkbox", "continue"} & set(task["steps"][index + 1])
        if error or (result["verdict"] != "pass" and not solver_next):
            break
    done = len(steps) == len(task["steps"]) and not steps[-1]["error"] and steps[-1]["verdict"] == "pass"
    return {"id": task["id"], "vendor": task["vendor"], "done": done, "steps": steps}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--eoka", default="eoka")
    parser.add_argument("--headed", action="store_true")
    parser.add_argument("--input", choices=["agent", "dwell", "clickfocus", "mixed", "human", "default"], default="agent",
                        help="agent: machine speed; mixed: human clicks, machine-speed keystrokes; human: both human")
    parser.add_argument("--repeat", type=int, default=1)
    parser.add_argument("--only", nargs="*")
    parser.add_argument("--tasks", type=Path, default=ROOT / "tasks.json")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    tasks = [t for t in json.loads(args.tasks.read_text()) if not args.only or t["id"] in args.only]
    factor = os.environ.get("EOKA_EXP_TYPING_FACTOR", "1")
    label = os.environ.get("PROBE_LABEL", "")
    config = f"{'headed' if args.headed else 'headless'}/{args.input}{'' if factor == '1' else factor}{label}"
    tasks = tasks * args.repeat
    with args.out.open("a") as out:
        for task in tasks:
            eoka = Eoka(args.eoka, not args.headed, args.input)
            try:
                result = run_task(eoka, task)
            finally:
                eoka.close()
            result["config"] = config
            result["seconds"] = round(sum(s["seconds"] for s in result["steps"]), 1)
            out.write(json.dumps(result) + "\n")
            out.flush()
            last = result["steps"][-1]
            mark = "DONE" if result["done"] else f"stopped at step {last['step']} ({last['kind']}): {last['error'] or last['verdict']} {last['signals']}"
            print(f"{config} {task['id']:<18} {mark} | {last['title']!r} {last['url']}", flush=True)
            for step in result["steps"]:
                print(f"    {json.dumps(step)}", flush=True)


if __name__ == "__main__":
    sys.exit(main())
