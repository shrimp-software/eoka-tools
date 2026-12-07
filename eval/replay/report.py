import argparse
import json
import statistics
from pathlib import Path

ROOT = Path(__file__).resolve().parent
BASELINE = ROOT.parent / "agent-browsing" / "results" / "2026-11-14"
TASKS = ["pricing", "form", "tabs", "download", "dynamic", "pagination", "dialog", "silent", "login", "leave"]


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


def main():
    parser = argparse.ArgumentParser(description="Join an agent-browsing baseline with replay results")
    parser.add_argument("replay", type=Path, help="replay results directory (results.json)")
    parser.add_argument("--baseline", type=Path, default=BASELINE)
    parser.add_argument("--version", default="v0.14", help="baseline version label for the headline columns")
    args = parser.parse_args()
    agents = agent_rows(args.baseline)
    replays = [row for row in json.loads((args.replay / "results.json").read_text()) if row.get("success") is not None]
    comparison = {"baseline": str(args.baseline), "baseline_version": args.version, "tasks": {}}
    lines = [
        "| Task | Agent calls | Agent tokens | Agent cost | Agent s | Replay steps | Replay s (driven / with launch) | Replay passed | Pure replay | Speedup (with launch) |",
        "|---|---|---|---|---|---|---|---|---|---|",
    ]
    totals = {"calls": 0, "tokens": 0, "cost": 0.0, "agent_s": 0.0, "replay_s": 0.0, "replay_driven_s": 0.0}
    for task in TASKS:
        agent = agent_summary([row for row in agents if row["task"] == task and row["version"] == args.version])
        released = agent_summary([row for row in agents if row["task"] == task])
        rows = [row for row in replays if row["task"] == task]
        if not rows or not agent["runs"]:
            continue
        replay = {
            "runs": len(rows),
            "passed": sum(1 for row in rows if row["success"]),
            "pure_replays": sum(1 for row in rows if row.get("pure_replay")),
            "handed_back": sum(1 for row in rows if row.get("handed_back")),
            "steps": rows[0].get("steps_total"),
            "driven_s": median(row["driven_s"] for row in rows),
            "total_s": median(row["total_s"] for row in rows),
        }
        speedup = agent["seconds"] / replay["total_s"]
        comparison["tasks"][task] = {"agent": agent, "agent_all_released_versions": released, "replay": replay, "speedup_with_launch": round(speedup, 1)}
        totals["calls"] += agent["tool_calls"]
        totals["tokens"] += agent["tokens"]
        totals["cost"] += agent["cost_usd"]
        totals["agent_s"] += agent["seconds"]
        totals["replay_s"] += replay["total_s"]
        totals["replay_driven_s"] += replay["driven_s"]
        lines.append(
            f"| {task} | {agent['tool_calls']:g} | {agent['tokens']:,.0f} | ${agent['cost_usd']:.4f} | {agent['seconds']:.1f} | {replay['steps']} | {replay['driven_s']:.2f} / {replay['total_s']:.2f} | {replay['passed']}/{replay['runs']} | {replay['pure_replays']}/{replay['runs']} | {speedup:.0f}x |"
        )
    count = len(comparison["tasks"])
    lines.append(
        f"| **Total ({count} tasks)** | {totals['calls']:g} | {totals['tokens']:,.0f} | ${totals['cost']:.4f} | {totals['agent_s']:.1f} | | {totals['replay_driven_s']:.2f} / {totals['replay_s']:.2f} | | | {totals['agent_s'] / totals['replay_s']:.0f}x |"
    )
    comparison["totals"] = {key: round(value, 4) for key, value in totals.items()}
    comparison["totals"]["time_saved_fraction"] = round(1 - totals["replay_s"] / totals["agent_s"], 4)
    (args.replay / "comparison.json").write_text(json.dumps(comparison, indent=2))
    print("\n".join(lines))
    print(f"\nPer task on average: {totals['calls'] / count:.1f} agent tool calls, {totals['tokens'] / count:,.0f} tokens, ${totals['cost'] / count:.4f} and {totals['agent_s'] / count:.1f} s, against {totals['replay_s'] / count:.2f} s replayed ({100 * comparison['totals']['time_saved_fraction']:.1f}% less time).")


if __name__ == "__main__":
    main()
