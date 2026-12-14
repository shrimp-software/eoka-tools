# Real-world stealth scoreboard

The agent-browsing eval runs on local fixtures, so it says nothing about how
real sites treat eoka. This harness opens public bot detectors and pages behind
commercial bot protection, in a fresh browser per site, and records whether the
page let the browser in. It answers two questions every night:

- Does eoka get through more often than the baselines (Patchright, nodriver)?
- Does headless cost passes compared with headed?

## Targets

`sites.json` has two lists.

| Kind | What counts as a pass |
|---|---|
| `detectors` | The detector's own verdict: sannysoft has no failed rows, CreepJS reports 0% headless, 0% stealth and no lies (the score lists the APIs it caught lying), rebrowser shows no red tests, deviceandbrowserinfo, BrowserScan and Fingerprint say human. |
| `protected` | The real page rendered: HTTP status below 400, no challenge or block page, and at least 400 characters of text. |

The `vendor` of a protected site is the protection it is believed to use
(Cloudflare, DataDome, Akamai, PerimeterX, Kasada, Imperva, plus Google,
Amazon and LinkedIn's own). Sites change vendors; the recorded `signals` say
what the page actually showed.

## Verdicts

`classify.py` reads one page snapshot (`probe.js`, the same script for every
driver) and returns one of:

| Verdict | Meaning |
|---|---|
| `pass` | Real content, or the detector says human |
| `fail` | A detector flagged the browser |
| `challenge` | A challenge page (Turnstile, DataDome captcha, Press & Hold, ...) was still showing at the end |
| `blocked` | A block page or HTTP error |
| `empty` | Under 400 characters of text, with no block signal (often a silent Kasada or Akamai block) |
| `error` | The browser or the network failed; excluded from the score |
| `unreadable` | The detector's verdict could not be found; excluded from the score, and a sign the detector changed its page |

Each page is polled every 2.5 s for up to 15 s (`settle_s` per site) and the
last verdict wins, so a challenge that solves itself counts as a pass and is
marked `challenged`.

## Running

```sh
cargo build --release -p eoka-cli
python3 -m venv /tmp/sb && /tmp/sb/bin/pip install patchright nodriver
/tmp/sb/bin/python eval/real-world/stealth.py \
  --eoka target/release/eoka --chrome "$(command -v google-chrome)" \
  --drivers eoka patchright nodriver --output /tmp/scoreboard-run
```

`--only ID ...` runs a subset, `--modes headless` skips headed, and
`--drivers eoka-plain` runs eoka with `--no-stealth`. On Linux without a
display, run under `xvfb-run -a`. `results.json` keeps every verdict with the
page's status, title, markers and first 300 characters; `summary.md` is the
readable report. `python3 -m unittest discover -s eval/real-world` checks the
classifier; with `EOKA_BIN` set it also runs eoka against local fixture pages.

## Nightly

`.github/workflows/scoreboard.yml` runs every night at 09:17 UTC and on
demand. It appends one line per run to `history.jsonl` on the `scoreboard`
branch, writes the trend table to that branch's `README.md` and keeps each
run's `results.json` and `summary.md` under `runs/`.

It runs on `ubuntu-latest` unless the repository variable `SCOREBOARD_RUNNER`
holds a JSON `runs-on` value such as `["self-hosted","macOS","ARM64"]`. A
GitHub-hosted runner has a datacenter IP, which most of these vendors score as
suspicious before looking at the browser, so its numbers are a floor. The
self-hosted Mac is closer to a real user; headed Chrome there needs the runner
to run in a logged-in GUI session, not as a background daemon.

With the repository secret `SCOREBOARD_PROXY` (a proxy URL such as
`http://user:pass@host:port`, ideally residential), every driver browses
through it and the runner label ends in `-proxy`, so its rows trend apart
from direct runs. nodriver passes only `--proxy-server`, so it needs a proxy
without credentials.

## Challenge clearance

`clearance.py` checks that `eoka fetch` clears a Cloudflare, DataDome or
Akamai challenge once and reuses the cookie. For each of those protected
sites it opens a fresh session on the site's `robots.txt` (same origin, no
vendor script), fetches the protected URL four times, and writes one JSON
line per site with each fetch's status, wall time and `clearance` field.

```bash
python3 eval/real-world/clearance.py [--headed] [--only g2,etsy] --out clearance.jsonl
```

It uses the `eoka` on `PATH`; put `target/debug` first to test a change.

## Limits

One fetch per site per night from one IP is a small sample: a single flip can
be noise, and vendors change their rules without notice. Read the trend, not
one run. The protected-site check proves the first page loaded, not that a
login, search or checkout would work.
