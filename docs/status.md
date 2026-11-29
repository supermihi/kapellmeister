# Status / handoff

Rewritten at the end of every iteration. A fresh session starts here (after AGENTS.md).

## Current state: TUI done, README, run commands simplified (2026-11-29)

**Works**
- Data model D10–D15 implemented as a projection (`crates/kapellmeister/src/project.rs`, schema in `schema.sql`, typed snapshot view in `mb.rs`). Layers: source (artist, work, album = release group, release, track, recording), derived (work closure, performance, credit), query bridge (`about`).
- `cargo harness rebuild` on `mvp`: 11 albums, 165 performances (≈ 120 single-recording, incl. 29 work-less).
- Query engine (`query.rs`): `suggest` and `results` for performance / album / work rows over `about`, `performance(id)` / `album(id)` for an entity's contents (the row expander); free-text `--term` is a naive substring filter on the row text.
- Name search: FTS5 index, word prefixes, case/diacritic-insensitive (D17).
- HTTP API (D23): `km serve` (`crates/kapellmeister/src/serve.rs`), `POST /api/{suggest,results}` with JSON bodies carrying the full query, `GET /api/performances/{id}` and `/api/albums/{id}`. Wire types + blocking client in the new crate `crates/api` (`kapellmeister-api`), re-exported by `query.rs`.
- TUI (D24): `km-tui` in `crates/tui` (`kapellmeister-tui`), ratatui 0.30; `app.rs` holds state and the keyboard model, `ui.rs` draws. Data only through the API client: `--server <url>`, or `--db` / `KM_DB` with an in-process server on a random port. `cargo tui` runs it on the instance database.
- Running (D26): top-level `README.md`; cargo aliases `cargo km` / `cargo tui` run the binaries from source, the database from `--db` or `KM_DB` (`.envrc` → mvp instance, overrides in untracked `.envrc.local`). `cargo harness` is fetch/rebuild only.
- `cargo test -p harness`: 11 walkthrough tests (WP-ALL, POP-ALB, ALIAS) in `tests/walkthroughs.rs`, 5 API tests in `tests/api.rs`, 3 TUI tests in `tests/tui.rs` (key events → `TestBackend` screen).

**Try it** (after `cargo harness rebuild`, with direnv loaded or `KM_DB` set)
- `cargo tui` — Ctrl-T to `performance`, type `rachma`, Enter, `concerto`, ↓ to No. 3, Enter, Tab, → on the Argerich row, `p`; Esc back to the search field, Backspace drops a pill
- `cargo km repl` — interactive session (D19): type `rachma`, `1`, `concerto`, `1`, `e 2`; `help` lists commands; a bare number acts on the last list (pick a suggestion / expand a row, D19)
- `cargo km suggest --type performance rachma`
- `cargo km results --type performance --pill artist:44b16e44-da77-4580-b851-0d765904573e --pill work:21b5596b-5b70-320c-bf3f-c7285f770783`
- `cargo km performance <id from the row>`, `cargo km album <id>`
- `cargo km results --type album --pill artist:b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d`
- `cargo km serve`, then e.g. `curl -s localhost:7878/api/suggest -H 'content-type: application/json' -d '{"query":{"result_types":["performance"]},"text":"rachma"}' | jq`

## Next increment
User testing of the TUI; adjust its layout and keys (`crates/tui/src/app.rs`) from that. Then the web frontend project (framework choice open, TypeScript types generated from `kapellmeister-api`, D24). Before or with it: an OpenAPI spec generated from the backend (utoipa with `ToSchema` on the wire types behind a feature + `#[utoipa::path]` on the handlers, vs. aide; to decide), committed with a staleness test; the frontend's TS types would then come from the spec (e.g. openapi-typescript) instead of a Rust→TS tool. Other candidates: the remaining walkthroughs (WP-ONE, WP-ARTIST, WORKS-COMPOSER, BOX-ALBUM, POP-SNG are TODO in mvp.md).

## Known limitations / observations
- No default database: without `--db` / `KM_DB` both binaries error. A personal-collection default (e.g. an XDG data dir) comes with real ingestion (D26).
- Excerpts are performances of the root work: a single Chopin étude row is titled "Études, Op. 10". Coverage / excerpt display is not modelled yet.
- Work display names follow D8, so with `de, en` the Rach 3 row reads "Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30".
- Name matching (D17) is word-prefix and diacritic-insensitive, but not typo-tolerant; `oe` for `ö` only works where MB has such an alias.
- Album expansion shows the earliest owned product only (D10).
- Work rows cannot be expanded yet (`e <n>` on one errors, no `/api/works/{id}`); what a work expander shows is undefined in mvp.md.
- After schema changes, `cargo harness rebuild` is needed: a stale `km.sqlite` fails with SQL errors such as `no such column`.
- The API has no endpoint for a pill's display name (`Engine::pill_name`), i.e. no `GET /api/artists/{id}` / `/api/works/{id}`; clients get names from the suggestions they picked. Needed if a client restores pills from ids (e.g. a URL); `km-tui` therefore takes no `--pill` yet.
- TUI: the result-type switch is single choice (all or one type); requests are synchronous on the UI thread; long search lines (many pills) are not scrolled; no mouse support.
- The server has no CORS headers and serves no static files yet; the web frontend will need one of the two.
- Pre-existing: 3 clippy `collapsible_if` warnings in `fetch.rs`; the repo is not `cargo fmt`-clean (no rustfmt.toml), so nothing has been reformatted.

## Known facts worth remembering
- Argerich Rach 3 recordings: `c2f6529a…`, `dfefbce4…`, `3389fda9…` (on Philips CD `a0bd7f76…` and Klavier Kaiser disc 5); marked `live` on the work link; recording credit says "RSO Berlin".
- Gilels Rach 3: Russian Legends disc 20; artists have Cyrillic MB names, `en` aliases only (no `de`).
- Prokofiev PC3 mvt II has nested variation sub-parts in MB, but they are not in the snapshot (recordings link the movement; D5 fetches ancestors only). Detection yields one 3-movement performance.
- MB often splits one movement over several tracks linked to the same work (Klavier Kaiser: Schumann Humoreske, Mussorgsky Bilder) — D12 handles it.
- Pop band members are individual `instrument`/`vocal` relationships; the band itself appears only in artist credits.
- Key MBIDs are constants at the top of `crates/harness/tests/walkthroughs.rs`.
