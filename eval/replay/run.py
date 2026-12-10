import argparse
import hashlib
import json
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT.parent / "agent-browsing"))

from fixture import Fixture, TASKS  # noqa: E402

# Values the learning run typed; the saved scripts take them back as --param.
# "answer" reads the reported value from the final page, as the agent's answer would.
# "handback" runs only when the script stops at a dialog: the fixed commands an
# agent would issue after reading the hint. "tail" runs after every replay,
# for work a script cannot record (downloads). "select_tab" switches to the tab
# whose URL contains it when the replay left another tab selected.
SPECS = {
    "pricing": {"answer": r"Pro\s+\$(\d+)"},
    "form": {"params": {"name": "Ava Park", "email": "ava@example.test"}},
    "tabs": {"select_tab": "/tabs/tracker", "answer": r"Tracking code:\s*(\S+)"},
    "download": {"tail": [["download", "--click", "role:link:Download CSV report", "--out", "{downloads}/report.csv", "--wait"]]},
    "dynamic": {},
    "pagination": {"answer": r"Mira Chen\s+(\S+@\S+)"},
    "dialog": {"params": {"email": "ava@example.test"}, "handback": [["dialog", "accept"], ["wait", "--text", "Subscribed ava@example.test", "--timeout", "10000"]]},
    "silent": {"answer": r"Total revenue:\s*(\$[\d,]+)"},
    "login": {"params": {"username": "ava", "password": "hunter2-test"}, "answer": r"Account number:\s*(\S+)"},
    "leave": {"params": {"note": "Draft for the summary"}, "handback": [["dialog", "accept"], ["wait", "--url", "/leave/summary", "--timeout", "10000"]], "answer": r"Summary code:\s*(\S+)"},
}


def sha(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def eoka(binary, session, args, env, timeout=120):
    started = time.monotonic()
    done = subprocess.run([str(binary), "--agent", "--json", "--session", session, *args], env=env, text=True, capture_output=True, timeout=timeout)
    elapsed = time.monotonic() - started
    try:
        reply = json.loads(done.stdout)
    except json.JSONDecodeError:
        reply = {"ok": False, "raw": (done.stdout + done.stderr)[-2000:]}
    return done.returncode, reply, elapsed


def kill_leftovers(work):
    marker = str(work).encode()
    for entry in Path("/proc").iterdir():
        if not entry.name.isdigit() or int(entry.name) == os.getpid():
            continue
        try:
            if marker in (entry / "cmdline").read_bytes() or marker in (entry / "environ").read_bytes():
                os.kill(int(entry.name), signal.SIGKILL)
        except (OSError, PermissionError):
            continue


def replay(args, fixture, task, repetition):
    spec = SPECS[task]
    run = uuid.uuid4().hex[:12]
    session = f"replay-{run}"
    directory = args.output / f"{task}-{repetition}"
    directory.mkdir()
    downloads = directory / "downloads"
    downloads.mkdir()
    work = Path(tempfile.mkdtemp(prefix="rp", dir="/var/tmp"))
    runtime = work / "rt"
    runtime.mkdir(mode=0o700)
    env = os.environ.copy()
    env.update({"TMPDIR": str(work), "EOKA_STATE_DIR": str(work / "state"), "XDG_RUNTIME_DIR": str(runtime), "EOKA_IDLE_TIMEOUT": "900000"})
    base = fixture.url(run, task).rsplit("/", 1)[0]
    params = {"base": base, **spec.get("params", {})}
    result = {"task": task, "repetition": repetition, "run": run}
    commands = []
    try:
        launch = ["--headless", "--no-geo-align", *(["--no-sandbox"] if args.no_sandbox else []), "open", "about:blank"]
        code, reply, launch_s = eoka(args.eoka, session, launch, env)
        if code:
            raise RuntimeError(f"open failed: {json.dumps(reply)[:500]}")
        started = time.monotonic()
        script = ["script", "run", str(args.scripts / f"{task}.yaml"), *[item for name, value in params.items() for item in ("--param", f"{name}={value}")]]
        code, reply, script_s = eoka(args.eoka, session, script, env)
        data = reply.get("data") or {}
        failed = data.get("failed_step") or {}
        failed_code = (failed.get("error") or {}).get("code")
        commands.append({"command": "script run", "exit_code": code, "seconds": round(script_s, 3)})
        follow = []
        if failed_code == "dialog_open":
            follow += spec.get("handback", [])
        follow += spec.get("tail", [])
        for command in follow:
            filled = [part.format(downloads=downloads) for part in command]
            code_f, reply_f, seconds = eoka(args.eoka, session, filled, env)
            commands.append({"command": " ".join(filled[:2]), "exit_code": code_f, "ok": reply_f.get("ok"), "seconds": round(seconds, 3)})
        if spec.get("select_tab"):
            _, viewed, seconds = eoka(args.eoka, session, ["view"], env)
            tabs = (viewed.get("data") or {}).get("tabs", [])
            wanted = next((tab for tab in tabs if spec["select_tab"] in tab.get("url", "")), None)
            if wanted and not wanted.get("selected"):
                commands.append({"command": "view", "seconds": round(seconds, 3)})
                code_t, reply_t, seconds = eoka(args.eoka, session, ["tab", "switch", wanted["id"]], env)
                commands.append({"command": "tab switch", "exit_code": code_t, "ok": reply_t.get("ok"), "seconds": round(seconds, 3)})
        answer = ""
        read_s = 0.0
        if spec.get("answer"):
            _, text, read_s = eoka(args.eoka, session, ["text"], env)
            match = re.search(spec["answer"], str(text.get("data", "")))
            answer = match.group(1) if match else ""
            commands.append({"command": "text", "seconds": round(read_s, 3)})
        driven_s = time.monotonic() - started
        result.update({
            "launch_s": round(launch_s, 3),
            "script_s": round(script_s, 3),
            "driven_s": round(driven_s, 3),
            "total_s": round(launch_s + driven_s, 3),
            "script_exit_code": code,
            "script_status": data.get("status"),
            "steps_total": data.get("total"),
            "steps_completed": data.get("completed"),
            "failed_step": {"index": (failed.get("step") or {}).get("index"), "action": (failed.get("step") or {}).get("action"), "code": failed_code} if failed else None,
            "pure_replay": code == 0 and len(commands) == 1 + (1 if spec.get("answer") else 0),
            "handed_back": bool(failed),
            "extra_commands": len(commands) - 1 - (1 if spec.get("answer") else 0),
            "commands": commands,
            "answer": answer,
            **fixture.score(run, task, answer, downloads),
        })
    except Exception as error:
        result.update({"infrastructure_error": str(error), "success": None})
    finally:
        try:
            eoka(args.eoka, session, ["kill"], env, timeout=20)
        except subprocess.TimeoutExpired:
            pass
        kill_leftovers(work)
        shutil.rmtree(work, ignore_errors=True)
    (directory / "result.json").write_text(json.dumps(result, indent=2))
    print(json.dumps({key: result.get(key) for key in ("task", "repetition", "success", "script_status", "steps_completed", "steps_total", "driven_s", "total_s", "infrastructure_error")}), flush=True)
    return result


def summarize(results):
    summary = {}
    for task in dict.fromkeys(result["task"] for result in results):
        rows = [result for result in results if result["task"] == task and result.get("success") is not None]
        passed = [result for result in rows if result["success"]]
        summary[task] = {
            "runs": len(rows),
            "passed": len(passed),
            "pure_replays": sum(1 for result in rows if result.get("pure_replay")),
            "handed_back": sum(1 for result in rows if result.get("handed_back")),
            "median_script_s": round(statistics.median(result["script_s"] for result in rows), 3) if rows else None,
            "median_driven_s": round(statistics.median(result["driven_s"] for result in rows), 3) if rows else None,
            "median_total_s": round(statistics.median(result["total_s"] for result in rows), 3) if rows else None,
            "steps": rows[0].get("steps_total") if rows else None,
        }
    return summary


def main():
    parser = argparse.ArgumentParser(description="Replay saved eoka scripts on the agent-browsing fixtures, scored by the fixture server")
    parser.add_argument("--eoka", type=Path, required=True)
    parser.add_argument("--scripts", type=Path, default=ROOT / "scripts")
    parser.add_argument("--tasks", nargs="+", choices=TASKS, default=list(TASKS))
    parser.add_argument("--repeats", type=int, default=5)
    parser.add_argument("--no-sandbox", action="store_true", default=os.geteuid() == 0, help="pass --no-sandbox when opening Chrome (default when running as root)")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    args.eoka = args.eoka.resolve()
    args.scripts = args.scripts.resolve()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    pinned = args.output / "bin" / "eoka"
    pinned.parent.mkdir(exist_ok=True)
    shutil.copy2(args.eoka, pinned)
    args.eoka = pinned
    chrome = shutil.which("google-chrome")
    manifest = {
        "eoka": {"sha256": sha(pinned), "version": subprocess.run([str(pinned), "--version"], text=True, capture_output=True).stdout.strip()},
        "chrome": subprocess.run([chrome, "--version"], text=True, capture_output=True).stdout.strip() if chrome else None,
        "scripts": {task: sha(args.scripts / f"{task}.yaml") for task in args.tasks},
        "runner_sha256": sha(__file__),
        "fixture_sha256": sha(ROOT.parent / "agent-browsing" / "fixture.py"),
        "tasks": args.tasks,
        "repeats": args.repeats,
    }
    (args.output / "manifest.json").write_text(json.dumps(manifest, indent=2))
    fixture = Fixture().start()
    results = []
    for repetition in range(1, args.repeats + 1):
        for task in args.tasks:
            results.append(replay(args, fixture, task, repetition))
            (args.output / "results.json").write_text(json.dumps(results, indent=2))
    pinned.unlink()
    pinned.parent.rmdir()
    (args.output / "summary.json").write_text(json.dumps(summarize(results), indent=2))


if __name__ == "__main__":
    main()
