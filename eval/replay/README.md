# Learn once, replay for free

How much does an agent spend to do a browsing task, and how much does it cost
to do the same task again from a script saved by `eoka script save`? This
directory answers that for the ten fixture tasks of
[`eval/agent-browsing`](../agent-browsing/README.md).

## Method

**Agent cost (baseline).** No new agent runs were made. The numbers come from
the committed run in
[`agent-browsing/results/2026-11-14`](../agent-browsing/results/2026-11-14/README.md):
Pi 1.4.0 with `openrouter/deepseek/deepseek-v4-flash` (thinking high), one
repeat per task and surface. The headline columns use eoka **v0.14**
(CLI 0.14.1, MCP 0.10.0), the newest released version in that run and the only
one that passed all 30 cases. For each task the agent numbers are the median of
its three successful runs, one per surface (`tool`, `skill`, `mcp`), so with
n=1 per surface the median is the middle surface. `comparison.json` also has the
per-surface values and medians over every successful run of v0.12, v0.13 and
v0.14. "Calls" are the agent's tool calls; the baseline does not record model
turns, which are at least that many minus parallel calls plus the final answer.

**Learning run.** Each task was done once by hand with the eoka CLI at this
commit (0.28.8), the way an agent works: `open`, `view`, then `step` with an
expectation for each click, `fill`/`select` with view references or live
targets. Then `eoka script save TASK.yaml`. The fixture origin and run prefix
in the saved URLs were replaced with a `${base}` param (each replay needs a
fresh run id so the fixture can score it); everything else is as saved. Typed
values were saved as params by `script save`; the replay passes the task's
values. The scripts are in [`scripts/`](scripts).

**Replay.** [`run.py`](run.py) starts the fixture server from
`agent-browsing/fixture.py`, then for each task and repeat: a fresh session and
state directory, `eoka open about:blank` (headless; this is the launch time),
`eoka script run scripts/TASK.yaml --param ...`, the fixed follow-up commands
listed below, and `eoka text` with a fixed pattern to read the value the task
asks for (the agent's "answer"). Success is decided by `Fixture.score`, exactly
as in `agent-browsing/run.py`: side effects seen by the server, visited paths,
downloaded bytes, and the answer. "Driven" time runs from `script run` to the
answer; "with launch" adds starting the browser. Each task runs twice per repeat:
as `script run` does by default, at a person's pace, and with `--fast`, at
machine speed (`--paces` picks one).

```sh
mkdir -p /tmp/chromebin && ln -sf /path/to/real/chrome /tmp/chromebin/google-chrome
PATH=/tmp/chromebin:$PATH python3 eval/replay/run.py --eoka ./target/debug/eoka --repeats 5 \
  --output eval/replay/results/$(date +%F)
python3 eval/replay/report.py eval/replay/results/$(date +%F)
```

`run.py` passes `--no-sandbox` to Chrome when run as root. It writes
`manifest.json` (binary, script, runner and fixture hashes, Chrome version),
`results.json` (one entry per replay with per-command timings) and
`summary.json`, plus one directory per case. `report.py` joins the replay with
the baseline, prints the table and writes `comparison.json`.

## Results (2026-12-26)

eoka 0.64.4 plus `script run --fast`, release build, Chrome for Testing 159
headless, 5 replays per task and pace, on 4 cores. Same agent baseline as below.

| Task | Agent s | Replay steps | Replay s (driven / with launch) | Passed | Pure replay | Speedup (with launch) | Replay with --fast s (driven / with launch) | Passed | Pure replay | Speedup (with launch) |
|---|---|---|---|---|---|---|---|---|---|---|
| pricing | 14.2 | 2 | 0.58 / 0.97 | 5/5 | 5/5 | 15x | 0.10 / 0.47 | 5/5 | 5/5 | 30x |
| form | 32.6 | 5 | 8.69 / 9.10 | 5/5 | 5/5 | 4x | 1.54 / 1.93 | 5/5 | 5/5 | 17x |
| tabs | 23.7 | 2 | 0.45 / 0.81 | 5/5 | 5/5 | 29x | 0.12 / 0.51 | 5/5 | 5/5 | 47x |
| download | 17.9 | 1 | 0.55 / 0.90 | 5/5 | 0/5 | 20x | 0.61 / 0.95 | 5/5 | 0/5 | 19x |
| dynamic | 60.6 | 3 | 2.67 / 3.06 | 5/5 | 5/5 | 20x | 1.34 / 1.71 | 5/5 | 5/5 | 36x |
| pagination | 41.5 | 3 | 0.81 / 1.19 | 5/5 | 5/5 | 35x | 0.16 / 0.52 | 5/5 | 5/5 | 80x |
| dialog | 15.0 | 3 | 5.40 / 5.77 | 5/5 | 5/5 | 3x | 0.80 / 1.17 | 5/5 | 5/5 | 13x |
| silent | 31.7 | 2 | 0.65 / 1.05 | 5/5 | 5/5 | 30x | 0.10 / 0.49 | 5/5 | 5/5 | 65x |
| login | 35.7 | 4 | 5.68 / 6.06 | 5/5 | 5/5 | 6x | 1.19 / 1.58 | 5/5 | 5/5 | 23x |
| leave | 26.5 | 3 | 6.86 / 7.28 | 5/5 | 5/5 | 4x | 0.82 / 1.21 | 5/5 | 5/5 | 22x |
| **Total (10 tasks)** | 299.5 |  | 32.35 / 36.19 |  |  | 8x | 6.79 / 10.53 |  |  | 28x |

A replay now takes 3.6 s per task with the launch (3.2 s without), 8x faster
than the agent; the 0.25 s of 2026-12-10 no longer holds. Since eoka 0.27 a
stealth session clicks and types at a person's pace, about four characters a
second, because bot-protected sites refuse faster input. `--fast` brings it to
1.05 s (0.68 s without), 28x faster. Of its 6.8 s in total, 3.0 s is the 0.5 s
pause after each of the six typed fields, which lets a page that reads a field
late catch up. These fixtures have no bot protection; see
[docs/cli.md](../../docs/cli.md#save-and-replay) for when not to use `--fast`.

## Results (2026-12-10)

These numbers are from before scripts replayed at a person's pace.


eoka 0.52.0 release build, Chrome for Testing 158 headless, 5 replays per task.
Same agent baseline as below.

| Task | Agent s | Replay steps | Replay s (driven / with launch) | Replay passed | Pure replay | Speedup (with launch) |
|---|---|---|---|---|---|---|
| pricing | 14.2 | 2 | 0.09 / 0.39 | 5/5 | 5/5 | 37x |
| form | 32.6 | 5 | 0.17 / 0.49 | 5/5 | 5/5 | 67x |
| tabs | 23.7 | 2 | 0.13 / 0.43 | 5/5 | 5/5 | 55x |
| download | 17.9 | 1 | 0.09 / 0.40 | 5/5 | 0/5 | 45x |
| dynamic | 60.6 | 3 | 1.35 / 1.65 | 5/5 | 5/5 | 37x |
| pagination | 41.5 | 3 | 0.14 / 0.44 | 5/5 | 5/5 | 95x |
| dialog | 15.0 | 3 | 0.15 / 0.44 | 5/5 | 5/5 | 34x |
| silent | 31.7 | 2 | 0.10 / 0.41 | 5/5 | 5/5 | 76x |
| login | 35.7 | 4 | 0.17 / 0.49 | 5/5 | 5/5 | 73x |
| leave | 26.5 | 3 | 0.15 / 0.46 | 5/5 | 5/5 | 57x |
| **Total (10 tasks)** | 299.5 | | 2.53 / 5.60 | | | 54x |

Against the agent's 30 s per task, a replay takes 0.56 s with the browser launch
(about 0.3 s of it) and 0.25 s without: 54x and 118x. Nine of ten tasks now
replay on their own: scripts record dialog answers (`dialog: accept`), and
`script run` follows the tab a step opened. Only the download is still a
follow-up command. `dynamic` waits 1.2 s for the fixture's button.

## Results (2026-12-07)

eoka 0.28.8 debug build, Chrome for Testing 158 headless, 5 replays per task.

| Task | Agent calls | Agent tokens | Agent cost | Agent s | Replay steps | Replay s (driven / with launch) | Replay passed | Pure replay | Speedup (with launch) |
|---|---|---|---|---|---|---|---|---|---|
| pricing | 8 | 91,940 | $0.0053 | 14.2 | 2 | 0.12 / 0.45 | 5/5 | 5/5 | 32x |
| form | 11 | 98,783 | $0.0057 | 32.6 | 5 | 0.24 / 0.55 | 5/5 | 5/5 | 59x |
| tabs | 11 | 73,433 | $0.0043 | 23.7 | 2 | 0.18 / 0.51 | 5/5 | 0/5 | 47x |
| download | 11 | 84,760 | $0.0050 | 17.9 | 1 | 0.12 / 0.47 | 5/5 | 0/5 | 38x |
| dynamic | 15 | 103,919 | $0.0060 | 60.6 | 3 | 1.38 / 1.73 | 5/5 | 5/5 | 35x |
| pagination | 18 | 180,228 | $0.0101 | 41.5 | 3 | 0.17 / 0.50 | 5/5 | 5/5 | 83x |
| dialog | 12 | 133,147 | $0.0072 | 15.0 | 3 | 0.59 / 0.94 | 5/5 | 0/5 | 16x |
| silent | 10 | 91,477 | $0.0053 | 31.7 | 2 | 0.12 / 0.44 | 5/5 | 5/5 | 71x |
| login | 17 | 231,467 | $0.0123 | 35.7 | 4 | 0.20 / 0.53 | 5/5 | 5/5 | 68x |
| leave | 20 | 137,798 | $0.0079 | 26.5 | 3 | 0.59 / 0.91 | 5/5 | 0/5 | 29x |
| **Total (10 tasks)** | 133 | 1,226,952 | $0.0690 | 299.5 | | 3.73 / 7.03 | | | 43x |

Per task on average the agent made 13.3 tool calls, used 123,000 tokens,
$0.0069 and 30 s. The replay used no model calls and 0.70 s including the
browser launch (0.37 s without), 97.7% less time. 50 of 50 replays passed.
Replay steps count the starting navigation.

By surface, the v0.14 agent totals for the ten tasks were: `tool` 83 calls,
748,000 tokens, $0.043, 312 s; `skill` 143 calls, 1.31 M tokens, $0.075, 354 s;
`mcp` 176 calls, 1.80 M tokens, $0.099, 374 s. The `tool` surface starts with
the browser already open, so compare it with the driven replay time (3.7 s
total); against it, replay is about 84x faster.

`dynamic` is bounded by the fixture: the Generate button appears 1.2 s after
Prepare, and the replay waits for it through the saved `enabled` expectation.

## Tasks that do not replay on their own

"Pure replay" means `script run` verified every step and nothing but the answer
read followed. Four tasks needed something more. Each extra command is fixed,
so the harness runs it without a model, but an agent replaying the script would
spend at least one model call on it.

- **dialog, leave (handed back at the dialog).** A JavaScript `confirm` and a
  leave-page (`beforeunload`) dialog are not recorded: `dialog accept` is not an
  action, and an action cannot say how to answer a dialog. The saved click
  replays, Chrome opens the dialog, and `script run` stops at that step with
  `script_step_failed` (exit 3), the click's status `running` and the inner
  error `dialog_open`. The harness then runs `dialog accept` and `wait --text`
  / `wait --url`, and the fixture saw exactly one submission in all five runs.
  Note that the outer hint says "Continue from step 3 by hand (view, then
  step)", while step 3 was already dispatched and only needs the dialog
  answered; an agent that redoes the step would click Subscribe again.
  Fixed after this measurement: the hint now says the step was sent, a dialog
  is open, not to repeat it, and to continue from the next step.
- **download (not recordable).** `eoka download --click ... --out ... --wait`
  is not recorded, and a `step` click with a `download_started` expectation did
  not verify (it returned `operation_pending`). The saved script is only the
  navigation; the download is a fixed follow-up command.
- **tabs (verified but on the wrong tab).** The saved click on a
  `target="_blank"` link replays and verifies its `/tracker` URL expectation in
  the new tab, but `script run` leaves the opener tab selected. During the
  learning run `step` switched to the new tab (its observation attaches the
  receipt's `destination_target_id`; `script run` sends plain action requests
  and does not). The harness switches tabs with `view` and `tab switch`. A
  script with steps after the new tab opens would run them on the opener.
  Fixed after this measurement: `script run` now switches to the tab a
  verified step opened, as `step` does.

None of the fixtures has randomness that broke a replay. `silent` replays
because the learning run clicked mirror B directly; unverified steps (such as a
click on mirror A that never loads) are not recorded, so a learning run that
hit the dead mirror first would still save only the working path, as long as it
did not abandon it with a recorded navigation.

## Caveats

- **Different builds.** The baseline is eoka 0.14.1 / MCP 0.10.0 on Chrome 157
  beta; the replay is eoka 0.28.8 on Chrome for Testing 158. Agent behaviour on
  0.28 was not measured. The fixture source is the same file
  (`task_source_sha256` matches).
- **One model, one repeat.** The baseline is one model at n=1 per surface and
  task. Agent wall time includes model latency through OpenRouter. Per-task
  agent numbers move a lot between surfaces (form: 32 to 55 s, tabs: 9,000 to
  282,000 tokens).
- **Local fixtures.** Pages are tiny, local and deterministic. Real sites change
  markup, add consent prompts and A/B tests; a replay that fails hands back to
  the agent, which then pays again.
- **Learning is not free and is not counted here.** Replay presumes one earlier
  successful agent run that saved the script. That first run costs what the
  agent columns show, or more: the learning agent must use live targets and
  verified steps so that `script save` accepts them. The savings are per
  repetition after it.
- **Replay answers are read with fixed patterns.** The agent reads and reports
  the answer; the harness extracts it from `eoka text` with one regular
  expression per task. A caller of a saved script owns that read.
- **Follow-ups cost model calls.** The fixed follow-up for download (and, in the
  2026-12-07 run, those for dialog, leave and tabs, since removed from `run.py`)
  stands in for what an agent would do after reading the result. Counting it as
  zero model calls is optimistic by at least one call.
