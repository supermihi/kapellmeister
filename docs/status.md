# Status / handoff

Rewritten at the end of every iteration. A fresh session starts here (after AGENTS.md).

## Current state: TUI review after D32 (2026-11-30)

**Works**
- Data model D10–D15 implemented as a projection (`crates/kapellmeister/src/project.rs`, schema in `schema.sql`, typed snapshot view in `mb.rs`). Layers: source (artist, work, album = release group, release, track, recording), derived (work closure, performance, credit), query bridge (`about`).
- Snapshot: artists now carry their `member of band` relationships (as members, references only; `fetch.rs` filters relationship sides by link type). Refetched; only artist files changed.
- `cargo harness rebuild` on `mvp`: 11 albums, 165 performances (≈ 120 single-recording, incl. 29 work-less).
- D32: a recording's performers are *main* (in its artist credit), *folded* (member of a credited group: no credit) or *side* (anyone else; new role `side`); if the credit names none of them, all are main (`project::standings`). Performance credits are stored in display order: main performers in credit order, then side, then composers/lyricists. Side credits stay in `about`. In the instance, side credits occur only on Abbey Road, Revolver and Kind of Blue (60 credits); no recording needs the fallback.
- Query engine (`query.rs`): suggestions, results for performance / album / work rows over `about`, entity contents. Free-text words as pills (D29, D31). Suggestions rank side-only artist matches below main ones (then by count, name). Name search: FTS5, word prefixes, case/diacritic-insensitive (D17).
- HTTP API (D23) `km serve` (`serve.rs`): the only caller of `Engine` (API first, D27). Reference: the generated OpenAPI spec `crates/api/openapi.json` (D28).
- Rows carry structured credits (`ArtistRef` + role) and work rows / work suggestions carry `composers` (D30). Client helpers: `PerformanceRow::performers()` = main performers in server order (writers that are only credited left out), `side_performers()`. Result order: works, performances, albums.
- Clients, all over the API with an in-process server by default and `--server <url>` for a running one: `km` batch CLI, `km repl`, `km-tui`. Rows show main performers plus a dim "+N" for side performers; performance expanders (TUI, REPL, `km performance`) list them in a "with" line.
- New this iteration: the TUI result list is drawn and scrolled by line (`ui.rs`). Ratatui's `List` draws whole items only, so expanding a row taller than the screen (Klavier Kaiser, 259 tracks) left it empty. ↑/↓ and PgUp/PgDn scroll within such a row before moving on.
- Running (D26): `cargo km` / `cargo tui` from source, database from `--db` / `KM_DB` (`.envrc`).
- Tests: `cargo test -p harness` — 25 walkthrough tests over HTTP in `tests/walkthroughs.rs` (D32: band members folded, session players and jazz sidemen side, classical credit order, side-only suggestions ranked lower), 6 API tests, 7 TUI tests; unit tests for `standings` in `project.rs`.

**Try it** (after `cargo harness rebuild`, with direnv loaded or `KM_DB` set)
- `cargo tui`, result type *album*, expand *Klavier Kaiser* and scroll through it
- `cargo tui`, type `beatles`: rows read "… — The Beatles +8"; expand *Eleanor Rigby* for the string players
- `cargo km suggest jo`: Lennon (composer) above Coltrane (side only)
- `cargo km results --text "so what"`, then `cargo km performance <id>`

## Next increment
**Subsumption (deferred in D32)**, now that rows are cleaner: should `beatles` show the 2 albums plus *Across the Universe* instead of 32 performance rows? Options in D32 (all performances, or only single-recording ones, since classical rows would otherwise vanish into their albums). Needs a user decision before implementing.

Then: user testing of the TUI with free text; adjust its layout and keys (`crates/tui/src/app.rs`). Then the web frontend project: framework choice open, TypeScript types from the spec (e.g. openapi-typescript, D28); the server needs CORS or static file serving for it. Other candidates: the remaining walkthroughs (WP-ARTIST, WORKS-COMPOSER, BOX-ALBUM, POP-SNG are TODO in mvp.md).

## Known limitations / observations
- No default database: without `--db` / `KM_DB` both binaries error. A personal-collection default (e.g. an XDG data dir) comes with real ingestion (D26).
- `credit`'s UNIQUE constraint does not deduplicate rows with a NULL instrument (SQLite treats NULLs as distinct), so multi-recording performances store repeated `credited`/`composer` rows; readers deduplicate. Harmless so far.
- A credited songwriter without a performing relationship (e.g. a singer-songwriter credited on their own recording) is left out of `performers()`, as before D32.
- Suggestions complete trailing words only, not the word under a cursor mid-text. A short last word can bring in weak suggestions (`piano concerto e minor` also suggests the Rach 3 via `minor`, below Chopin's PC1, which matches all four words).
- Free words are matched per word against any entity, so short words (`e`, `no`) match almost everything; harmless so far.
- The TUI refreshes results synchronously on every keystroke; fine against a local server.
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
