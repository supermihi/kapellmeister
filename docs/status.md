# Status / handoff

Rewritten at the end of every iteration. A fresh session starts here (after AGENTS.md).

## Current state: TUI review fixes — composers, structured credits, result order (2026-11-29)

**Works**
- Data model D10–D15 implemented as a projection (`crates/kapellmeister/src/project.rs`, schema in `schema.sql`, typed snapshot view in `mb.rs`). Layers: source (artist, work, album = release group, release, track, recording), derived (work closure, performance, credit), query bridge (`about`).
- `cargo harness rebuild` on `mvp`: 11 albums, 165 performances (≈ 120 single-recording, incl. 29 work-less).
- Query engine (`query.rs`): suggestions, results for performance / album / work rows over `about`, entity contents; free-text term is a naive substring filter on the row text. Name search: FTS5, word prefixes, case/diacritic-insensitive (D17).
- HTTP API (D23) `km serve` (`serve.rs`): the only caller of `Engine` (API first, D27). Reference: the generated OpenAPI spec `crates/api/openapi.json` (D28; `cargo km openapi`, served at `/api/openapi.json`, staleness test). New this iteration: `GET /api/artists/{id}`, `/api/works/{id}` (display names). `Option` fields of responses are required + nullable in the spec (always sent), request fields optional.
- New this iteration (TUI review, D30): rows carry structured credits (`ArtistRef {id, name}` + role) instead of a server-picked `performers` list (D18 withdrawn); work rows and work suggestions carry `composers`. Clients show "Composer: work — performers" and leave out artists that are pills (TUI, REPL; the batch CLI shows everything). Result order is works, performances, albums (mvp.md, *Result list*; the rest of D29 is still open). `Role` now lives in the api crate.
- Clients, all over the API with an in-process server by default and `--server <url>` for a running one (`serve::connect`): `km` batch CLI and `km repl` (`cli.rs`, `repl.rs`), `km-tui` (`crates/tui`, D24). `km artist|work <id>` are new; `km repl --pill` and the new `km-tui --pill` name their pills via the API (`Client::pill_name`; an unknown id shows as `kind:id` and matches nothing). Fixed: `km-tui --server` was refused whenever `KM_DB` was set (clap counted the env value as a conflicting `--db`).
- Running (D26): `cargo km` / `cargo tui` from source, database from `--db` / `KM_DB` (`.envrc`).
- `cargo test -p harness`: 13 walkthrough tests (WP-ALL, POP-ALB, ALIAS, result order, composers in suggestions/rows) over HTTP in `tests/walkthroughs.rs`; 6 API tests in `tests/api.rs` (HTTP = engine, 404s, malformed requests, spec current and served); 5 TUI tests in `tests/tui.rs` (incl. pill artists left out of rows). Shared setup: `harness::serve_mvp`.

**Try it** (after `cargo harness rebuild`, with direnv loaded or `KM_DB` set)
- `cargo tui --pill artist:44b16e44-da77-4580-b851-0d765904573e` — starts with the Rachmaninov pill
- `cargo tui` — Ctrl-T to `performance`, type `argerich`, Enter: rows read "Sergei Rachmaninow: Konzert … — Riccardo Chailly / …", without Argerich
- `cargo tui` — Ctrl-T to `performance`, type `rachma`, Enter, `concerto`, ↓ to No. 3, Enter, Tab, → on the Argerich row, `p`
- `cargo km repl --type performance --pill artist:44b16e44-da77-4580-b851-0d765904573e` — the pill shows as "Sergei Rachmaninow"; then `concerto`, `1`, `e 2`
- `cargo km suggest --type performance rachma`, `cargo km work 21b5596b-5b70-320c-bf3f-c7285f770783`
- `cargo km serve`, then `cargo km --server http://127.0.0.1:7878 results --type album` or `curl -s localhost:7878/api/openapi.json | jq '.paths | keys'`

## Next increment
**Pending on the user:** add a `de` alias containing "Klavierkonzert" to the Rach 3 (`21b5596b…`) in MB (MB has only "Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30"; word-prefix matching cannot find `klavierkonzert` in it). Then `cargo harness fetch`, diff the snapshot, and assert in an ALIAS test that `klavierkonzert` suggests the Rach 3.

Then implement the rest of D29 (walkthroughs WP-ALL-FREE and WP-ONE, written this session; search model rule 8): free-text words via `about` + name FTS (albums need names in the index for title matches), whole-word digits, suggestions on trailing words consistent with free words, API fields for free words and the word being completed, ~250 ms suggestion delay in the TUI. Then: user testing of the TUI; adjust its layout and keys (`crates/tui/src/app.rs`). Then the web frontend project: framework choice open, TypeScript types from the spec (e.g. openapi-typescript, D28); the server needs CORS or static file serving for it. Other candidates: the remaining walkthroughs (WP-ARTIST, WORKS-COMPOSER, BOX-ALBUM, POP-SNG are TODO in mvp.md).

## Known limitations / observations
- No default database: without `--db` / `KM_DB` both binaries error. A personal-collection default (e.g. an XDG data dir) comes with real ingestion (D26).
- Performance rows list every performing credit, so pop rows show all band members and guests before the band (the artist credit comes last). Dropping minor performers is a relationship-filtering question for projection (D30), not yet addressed. The client role order (soloist, conductor, ensemble, performer, credited) is a first guess.
- Free text is still the naive substring filter on the row text (now over all credited names), until D29.
- Excerpts are performances of the root work: a single Chopin étude row is titled "Études, Op. 10". Coverage / excerpt display is not modelled yet.
- Work display names follow D8, so with `de, en` the Rach 3 row reads "Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30".
- Name matching (D17) is word-prefix and diacritic-insensitive, but not typo-tolerant; `oe` for `ö` only works where MB has such an alias.
- Album expansion shows the earliest owned product only (D10).
- Work rows cannot be expanded yet (`e <n>` on one errors); `GET /api/works/{id}` returns only the name, since what a work expander shows is undefined in mvp.md.
- After schema changes, `cargo harness rebuild` is needed: a stale `km.sqlite` fails with SQL errors such as `no such column`.
- `km` starts a fresh in-process server per call (one SQLite open + bind); unnoticeable so far.
- TUI: the result-type switch is single choice (all or one type); requests are synchronous on the UI thread; long search lines (many pills) are not scrolled; no mouse support.
- The server has no CORS headers and serves no static files yet; the web frontend will need one of the two.
- 3 clippy `collapsible_if` warnings in `fetch.rs`; the repo is not `cargo fmt`-clean (no rustfmt.toml), so nothing has been reformatted.

## Known facts worth remembering
- Argerich Rach 3 recordings: `c2f6529a…`, `dfefbce4…`, `3389fda9…` (on Philips CD `a0bd7f76…` and Klavier Kaiser disc 5); marked `live` on the work link; recording credit says "RSO Berlin".
- Gilels Rach 3: Russian Legends disc 20; artists have Cyrillic MB names, `en` aliases only (no `de`).
- Prokofiev PC3 mvt II has nested variation sub-parts in MB, but they are not in the snapshot (recordings link the movement; D5 fetches ancestors only). Detection yields one 3-movement performance.
- MB often splits one movement over several tracks linked to the same work (Klavier Kaiser: Schumann Humoreske, Mussorgsky Bilder) — D12 handles it.
- Pop band members are individual `instrument`/`vocal` relationships; the band itself appears only in artist credits.
- Key MBIDs are constants at the top of `crates/harness/tests/walkthroughs.rs`.
