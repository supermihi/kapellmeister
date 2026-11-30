# Architecture

## Principles

- **API first** (D27): every user interaction goes through the HTTP API, so the API fulfils every use case by construction. A use case starts as an endpoint; clients and acceptance tests use only the API. A use case it cannot serve is an API gap, not a client feature.
- **Simple, revisable choices:** the model is a projection, so changing a heuristic means rebuilding, not migrating data.
- **Gaps in MusicBrainz data are not blockers.** Users are assumed to complete it (e.g. missing work links or `parts` attributes) before ingesting. Heuristics may rely on it; fallbacks are optional.
- **Out of scope:** playback (the play action is a stub), performance and security, devices other than a desktop.

## Data flow

Owned releases + MB mirror → **fetch** → snapshot (raw JSON, one file per entity) → **project** → SQLite → query engine → HTTP API → clients.

Only fetch needs the mirror (D3). It includes owned releases, their recordings, linked works with all `parts` ancestors, and all referenced artists with aliases and band memberships; other relationships stay references (D5). All model logic is in project.

## Crates

| Crate | Contents |
|---|---|
| `kapellmeister` | fetch, projection, query engine, server (`km serve`), the CLI `km` and `km repl` |
| `api` | wire types and the blocking client |
| `tui` | `km-tui`; keyboard model in `app.rs` |
| `harness` | test instances and all acceptance tests |

## API

Stateless: every request carries the whole selection state and gets complete results, without pagination. Queries are `POST`, entities `GET` by kind and id (D23). A *row* is a result's summary addressing an entity. The reference is the generated spec, `crates/api/openapi.json` (D28).

## Clients

`km`, `km repl` and `km-tui` are API clients. By default they serve the database in-process over real HTTP; `--server` uses a running server. Session state lives in the client; every `km` call is self-contained.

## Test instances

`testdata/<name>/instance.yaml` lists owned releases and settings; each entry's `why` states what it exercises (D2). `media:` trims a release in the snapshot and does not affect ownership (D4).
