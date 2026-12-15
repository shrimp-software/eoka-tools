# AGENTS.md

## No comments

Do not write comments in code in this repo. No `//`, `///`, `//!` in Rust;
no `//` in Go. Code must be self-explanatory through naming and structure. If
you think a comment is needed, restructure or rename instead.

Three exceptions, all for SDK reference docs. The Go SDK (`clients/go`) gives every exported identifier a
doc comment, in Go's convention (a sentence starting with the identifier's
name), plus a package comment in `doc.go`, so pkg.go.dev and editor hover
document the API. Example functions there may end with Go's `// Output:`
directive so `go test` runs them. Nothing else in Go gets a comment.

The Node SDK (`clients/node`) gives every symbol exported from its package
entry points (`src/index.ts`, `src/internal.ts`) and their public members a
TSDoc `/** ... */` comment, so editor hover and the API report document the
API. Nothing else in TypeScript gets a comment: no `//`, and no TSDoc on
internal code.

The Python SDK (`clients/python`) gives every name exported from `eoka`,
`eoka.sync` and `eoka.ops`, and their public methods, properties, dataclass
fields and enum members, a docstring (`tests/test_api.py` checks it), so
`help()`, editor hover and `api.txt` document the API. Examples may open with a
module docstring that says how to run them. Nothing else in Python gets a
comment or docstring: no `#`, and none on private modules, private functions or
tests. Generated files (`ops.py`, `_codes.py`, `_waits.py`, `sync.py`), like the
generated Node and Go files, start with one line naming their generator.

This applies to all crates and modules in this repo, not just new code —
when you touch a file, strip comments you find in the code you're editing.

Markdown docs (README.md, docs/protocol.md, this file) are not code comments and
are unaffected by this rule.

## Agent setup

- To drive a browser without changing this repo, install the released CLI
  (3s): `curl -fsSL https://raw.githubusercontent.com/shrimp-software/eoka-tools/main/crates/eoka-cli/scripts/install.sh | sh`.
- To try a change, build debug and run `target/debug/eoka`/`eoka-mcp`:
  a rebuild after an edit takes ~6s; `--release` takes 2-5 minutes.
  Start `cargo build -p eoka-cli -p eoka-mcp` in the background first thing.
- As root (cloud containers) set `EOKA_NO_SANDBOX=1`.

## Tool protocol source of truth

Use `crates/eoka-protocol` as the canonical definition point for Eoka tools,
operation metadata, request/input types, schema generation, manifests, and tool
exposure rules. Do not duplicate tool descriptors independently in the CLI, MCP
server, SDK, or Tack adapter.

When adding or changing a tool, update the protocol catalog first and project
the downstream surfaces from it. The CLI `tools manifest` output, `eoka-tack`
tool registration, SDK request helpers, and MCP input types should stay derived
from `eoka-protocol` so paths, schemas, tags, exposure, and capability metadata
cannot drift.

## Tasks

Use `mise` for repo workflows. Prefer `mise run drift` after protocol,
CLI, MCP, SDK, or Tack changes, and `mise run release-check` before release or
PR handoff.

## eoka releases

Changes that need unreleased breaking eoka go on the `eoka-next` branch
(merge, don't rebase), not `main`. When eoka publishes, the `eoka port`
workflow turns it into the port PR, merges it and releases; keep it merged
with `main` so that merge stays clean. See eoka's
[RELEASING.md](https://github.com/shrimp-software/eoka/blob/main/RELEASING.md).

## Self-hosted runners

Only workflows that cannot be triggered by `pull_request` or
`pull_request_target` (i.e. triggers restricted to `push` on protected
branches/tags, or `workflow_dispatch`) may target the self-hosted runner
(`[self-hosted, macOS, ARM64]`). `pull_request`-triggered workflows
(`ci.yml`) must stay on GitHub-hosted runners — a fork PR's workflow run
must never execute on our own hardware.
