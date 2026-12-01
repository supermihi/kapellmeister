# Kapellmeister – The music organizer for classical nerds

## Where things are

Start every session by skimming the headers, not the files:

```sh
head -qn 6 docs/stories/*.md      # what it should do, and whether it does
head -qn 6 docs/decisions/*.md    # why it is as it is, and what is undecided
```

Then read what the increment concerns: its stories, the decisions in its area, and the page of `docs/reference/`:

- `search.md`: search model, names, matching, suggestions
- `data-model.md`: entities, performance detection, credits, `about`
- `ui.md`: UI vocabulary (search field, pill, result row, …)
- `architecture.md`: principles and scope, data flow, crates, API, clients, test instances
- `musicbrainz.md`: how MB data behaves

How to build, run and test: `README.md`. Vision: `docs/index.md`.

## Working mode

- Iterative: the user names the next increment, you implement it, the user tests.
- **Escalate design decisions to the user before implementing them**, especially the data model (entities, relationships) and ingestion logic (how the model is derived from owned products + MB). Propose, recommend, wait. An increment that depends on an `open` decision starts with that decision.
- **API first** (D27): a new use case starts as an endpoint (`#[utoipa::path]` handler in `serve.rs`, wire types in `crates/api`); clients and acceptance tests never call `Engine`. After API changes, regenerate the spec: `cargo km openapi > crates/api/openapi.json` (a test fails while it is stale). The spec is the API reference: don't restate endpoints or wire formats in docs, and don't refer to docs or decisions in its descriptions.
- Acceptance tests assert stable properties only (D6); no shell scripts unless trivial.
- The repo is not `cargo fmt`-clean: don't reformat files.
- End of each iteration: update the documentation as below, then commit. The commit message is the handoff; there is no status file.

## Documentation

Every fact has exactly one home. Link to it instead of repeating it.

| Question | Home |
|---|---|
| What should it do for the user, and does it? | `docs/stories/` |
| How does it work now? | `docs/reference/` (API: the OpenAPI spec; details: code comments) |
| Why this way, what was rejected, what is undecided? | `docs/decisions/` |
| How do I build, run, test? | `README.md` |
| What changed, and when? | git log |

**Reference** describes what is true now, in the present tense: behaviour and concepts.
- No progress, plans, dates, history, test counts, or "new" / "currently" / "not yet". Something that does not exist is a story (or its `missing`), an undecided question is an open decision.
- No rationale: cite the decision (`D32`).
- Nothing that the code or the spec already says better.
- Edit the affected passage in place, never append a change note.

Before writing a story or a decision, read the `index.md` of its directory: [stories](docs/stories/index.md), [decisions](docs/decisions/index.md).

## MusicBrainz

Local musicbrainz mirror lives in ../musicbrainz-docker. Do not start it yourself: if it is not reachable, ask the user to start it. `MUSICBRAINZ_DATABASE_URL` is set via `mise.local.toml` (untracked).
