# Kapellmeister – The music organizer for classical nerds

An application in early implementation phase. Start every session by reading, in order:

1. `docs/status.md` — current state, next increment, open questions (handoff note)
2. `docs/mvp.md` — scope, search model, walkthroughs (authoritative)
3. `docs/decisions.md` — decision log (what was decided and why)

`docs/archive/` is outdated background; mvp.md and decisions.md win where they differ.

## Working mode

- Iterative: the user names the next increment, you implement it, the user tests.
- **Escalate design decisions to the user before implementing them**, especially the data model (entities, relationships) and ingestion logic (how the model is derived from owned products + MB). Propose, recommend, wait.
- **API first** (mvp.md principles, D27): a new use case starts as an endpoint (`#[utoipa::path]` handler in `serve.rs`, wire types in `crates/api`); clients and walkthrough tests never call `Engine`. After API changes, regenerate the spec: `cargo km openapi > crates/api/openapi.json` (a test fails while it is stale). The spec is the API reference: don't restate endpoints or wire formats in docs.
- Acceptance tests assert stable properties only (see decisions D6); no shell scripts unless trivial.
- End of each iteration: rewrite `docs/status.md`, append to `docs/decisions.md`, commit.

## MusicBrainz

Local musicbrainz mirror lives in ../musicbrainz-docker. Do not start it yourself: if it is not reachable, ask the user to start it. `MUSICBRAINZ_DATABASE_URL` is set via `.envrc`.

## Test instances and harness

A test instance is `testdata/<name>/instance.yaml` (owned releases + settings) plus its committed MB `snapshot/`. `cargo harness` (default instance `mvp`, `--instance <name>` for another) is test-data tooling:

- `cargo harness fetch` — re-fetch the snapshot from the MB mirror (only on purpose; diff the result)
- `cargo harness rebuild` — rebuild `target/instances/<name>/km.sqlite` from the snapshot, from scratch
- `cargo test -p harness` — the walkthroughs from docs/mvp.md as acceptance tests (assert only stable properties)

The binaries run from source via cargo aliases; their database is `--db` or `KM_DB`, which `.envrc` points at the `mvp` instance (local overrides in the untracked `.envrc.local`):

- `cargo km <km args>` — the CLI, e.g. `cargo km suggest --type performance rachma`; `cargo km serve` serves the HTTP API
- `cargo tui` — the TUI (`km-tui`)

Both are API clients with an in-process server by default; `--server <url>` uses a running `km serve` instead.
