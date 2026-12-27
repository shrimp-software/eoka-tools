import argparse
import json
import statistics
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BASELINE = ROOT.parent / "agent-browsing" / "results" / "2026-11-14"
TASKS = ["pricing", "form", "tabs", "download", "dynamic", "pagination", "dialog", "silent", "login", "leave"]


PACES = ("human", "fast")
LABELS = {"human": "Replay", "fast": "Replay with --fast"}


def median(values):
    values = list(values)
    return statistics.median(values) if values else None


def agent_rows(directory):
    rows = json.loads((directory / "results.json").read_text())
    extra = directory / "baseline-leave-results.json"
    if extra.exists():
        rows += json.loads(extra.read_text())
    return [row for row in rows if row.get("success") and row.get("valid", True)]


def agent_summary(rows):
    return {
        "runs": len(rows),
        "tool_calls": median(row["tool_calls"] for row in rows),
        "tokens": median(row["usage"]["totalTokens"] for row in rows),
        "cost_usd": median(row["cost_usd"] for row in rows),
        "seconds": median(row["elapsed_s"] for row in rows),
        "by_surface": {row["surface"]: {"tool_calls": row["tool_calls"], "tokens": row["usage"]["totalTokens"], "cost_usd": row["cost_usd"], "seconds": row["elapsed_s"]} for row in rows} if len({row["surface"] for row in rows}) == len(rows) else None,
    }


def replay_summary(rows):
    return {
        "runs": len(rows),
        "passed": sum(1 for row in rows if row["success"]),
        "pure_replays": sum(1 for row in rows if row.get("pure_replay")),
        "handed_back": sum(1 for row in rows if row.get("handed_back")),
        "steps": rows[0].get("steps_total"),
        "driven_s": median(row["driven_s"] for row in rows),
        "total_s": median(row["total_s"] for row in rows),
    }


def main():
    parser = argparse.ArgumentParser(description="Join an agent-browsing baseline with replay results")
    parser.add_argument("replay", type=Path, help="replay results directory (results.json)")
    parser.add_argument("--baseline", type=Path, default=BASELINE)
    parser.add_argument("--version", default="v0.14", help="baseline version label for the headline columns")
    args = parser.parse_args()
    agents = agent_rows(args.baseline)
    replays = [row for row in json.loads((args.replay / "results.json").read_text()) if row.get("success") is not None]
    paces = [pace for pace in PACES if any(row.get("pace", "human") == pace for row in replays)]
    comparison = {"baseline": str(args.baseline), "baseline_version": args.version, "tasks": {}}
    header = ["Task", "Agent s", "Replay steps"]
    for pace in paces:
        header += [f"{LABELS[pace]} s (driven / with launch)", "Passed", "Pure replay", "Speedup (with launch)"]
    lines = [f"| {' | '.join(header)} |", "|" + "---|" * len(header)]
    totals = {"calls": 0, "tokens": 0, "cost": 0.0, "agent_s": 0.0, "replay_s": dict.fromkeys(paces, 0.0), "replay_driven_s": dict.fromkeys(paces, 0.0)}
    for task in TASKS:
        agent = agent_summary([row for row in agents if row["task"] == task and row["version"] == args.version])
        released = agent_summary([row for row in agents if row["task"] == task])
        rows = {pace: [row for row in replays if row["task"] == task and row.get("pace", "human") == pace] for pace in paces}
        if not all(rows.values()) or not agent["runs"]:
            continue
        totals["calls"] += agent["tool_calls"]
        totals["tokens"] += agent["tokens"]
        totals["cost"] += agent["cost_usd"]
        totals["agent_s"] += agent["seconds"]
        cells = [task, f"{agent['seconds']:.1f}", str(rows[paces[0]][0].get("steps_total"))]
        replayed = {}
        for pace in paces:
            replay = replay_summary(rows[pace])
            speedup = agent["seconds"] / replay["total_s"]
            replayed[pace] = {**replay, "speedup_with_launch": round(speedup, 1)}
            totals["replay_s"][pace] += replay["total_s"]
            totals["replay_driven_s"][pace] += replay["driven_s"]
            cells += [f"{replay['driven_s']:.2f} / {replay['total_s']:.2f}", f"{replay['passed']}/{replay['runs']}", f"{replay['pure_replays']}/{replay['runs']}", f"{speedup:.0f}x"]
        comparison["tasks"][task] = {"agent": agent, "agent_all_released_versions": released, "replay": replayed}
        lines.append(f"| {' | '.join(cells)} |")
    count = len(comparison["tasks"])
    cells = [f"**Total ({count} tasks)**", f"{totals['agent_s']:.1f}", ""]
    for pace in paces:
        cells += [f"{totals['replay_driven_s'][pace]:.2f} / {totals['replay_s'][pace]:.2f}", "", "", f"{totals['agent_s'] / totals['replay_s'][pace]:.0f}x"]
    lines.append(f"| {' | '.join(cells)} |")
    totals["time_saved_fraction"] = {pace: 1 - totals["replay_s"][pace] / totals["agent_s"] for pace in paces}
    comparison["totals"] = {key: {pace: round(number, 4) for pace, number in value.items()} if isinstance(value, dict) else round(value, 4) for key, value in totals.items()}
    (args.replay / "comparison.json").write_text(json.dumps(comparison, indent=2))
    print("\n".join(lines))
    print(f"\nPer task on average: {totals['calls'] / count:.1f} agent tool calls, {totals['tokens'] / count:,.0f} tokens, ${totals['cost'] / count:.4f} and {totals['agent_s'] / count:.1f} s, against " + " and ".join(f"{totals['replay_s'][pace] / count:.2f} s ({LABELS[pace].lower()})" for pace in paces) + ".")


if __name__ == "__main__":
    main()
