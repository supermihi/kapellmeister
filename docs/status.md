# Status / handoff

Rewritten at the end of every iteration. A fresh session starts here (after AGENTS.md).

## Current state: free-text words as pills — WP-ALL-FREE, WP-ONE (2026-11-29)

**Works**
- Data model D10–D15 implemented as a projection (`crates/kapellmeister/src/project.rs`, schema in `schema.sql`, typed snapshot view in `mb.rs`). Layers: source (artist, work, album = release group, release, track, recording), derived (work closure, performance, credit), query bridge (`about`).
- `cargo harness rebuild` on `mvp`: 11 albums, 165 performances (≈ 120 single-recording, incl. 29 work-less). No test data had to be added for WP-ALL-FREE / WP-ONE.
- Query engine (`query.rs`): suggestions, results for performance / album / work rows over `about`, entity contents. New this iteration (D29, D31): each word of `Query.text` is a pill for any entity whose name has a word starting with it (via `about`), or matches the result's own name (album and release titles; recording name of work-less performances; indexed in `name`/`name_fts` with kinds `album`, `performance`). Digit-only words match whole words. Suggestions complete the last k words together (largest k first) and carry `remaining_text`. Name search: FTS5, word prefixes, case/diacritic-insensitive (D17).
- HTTP API (D23) `km serve` (`serve.rs`): the only caller of `Engine` (API first, D27). Reference: the generated OpenAPI spec `crates/api/openapi.json` (D28). Changed this iteration: `POST /api/suggest` takes a plain `Query` (`SuggestRequest` is gone); `Suggestion.remaining_text`.
- Rows carry structured credits (`ArtistRef` + role) and work rows / work suggestions carry `composers` (D30). Result order: works, performances, albums.
- Clients, all over the API with an in-process server by default and `--server <url>` for a running one (`serve::connect`): `km` batch CLI (`--term` is now `--text`; `km suggest [<text>]`) and `km repl` (a typed line is the field's text: prints the result count and suggestions; picking keeps `remaining_text`; `text [<t>]` sets it without suggestions), `km-tui` (results follow every keystroke, suggestions open after 250 ms, Enter picks and leaves the other words in the field; Enter without a list goes to the results).
- Running (D26): `cargo km` / `cargo tui` from source, database from `--db` / `KM_DB` (`.envrc`).
- `cargo test -p harness`: 20 walkthrough tests (WP-ALL, WP-ALL-FREE, WP-ONE, POP-ALB, ALIAS, result order, composers) over HTTP in `tests/walkthroughs.rs`; 6 API tests in `tests/api.rs`; 6 TUI tests in `tests/tui.rs` (incl. WP-ONE by keyboard, suggestion delay, live filtering). Shared setup: `harness::serve_mvp`.

**Try it** (after `cargo harness rebuild`, with direnv loaded or `KM_DB` set)
- `cargo tui` — type `rach 3 arge`: one performance and the Philips album; pause, Enter on *Martha Argerich*: the field keeps `rach 3`, same results
- `cargo tui --pill artist:44b16e44-da77-4580-b851-0d765904573e` — Ctrl-T to `performance`, type `concerto` (PC2 + PC3), then ` 3` (the two Rach 3 rows)
- `cargo km repl` — `rach 3 arge`, `1`, `e 1`
- `cargo km results --text "rach 3 arge"`, `cargo km suggest "rach 3 arge"`, `cargo km suggest --type performance --pill artist:44b16e44-da77-4580-b851-0d765904573e "concerto 3"`

## Next increment
**Main and side performers (D32)**, triggered by `beatles` in the TUI (all types): 32 performance rows, each listing composers and every band member and session player before the band. Plan:
1. Fetch: add the performers' `member of band` artist-artist relationships to the snapshot (references only; today artist `relations` are `null`). `cargo harness fetch`, diff.
2. Projection (`project.rs`, one clearly named place for the heuristic): main performers = recording artist credit, in credit order; members of a credited group who are not credited themselves are folded (no credit); other performers get the new role `side` (D13 enum + CHECK); fallback: credit names none of the performers → all main. Keep `side` in `about`.
3. Engine/API: suggestions rank side-only matches below main credits; performance credits ordered main (credit order) then side; regenerate the spec. Clients: show main performers in server order, side ones at most as "+N", in the expander.
4. Tests: Yellow Submarine credits The Beatles first and not Harrison individually; Eleanor Rigby's string players are `side`; Rach 3 credits unchanged (Argerich / orchestra / Chailly, credit order); Kind of Blue keeps Coltrane as `side`.
5. Then subsumption (deferred in D32) once the cleaner rows have been seen.

**Also pending on the user:** add a `de` alias containing "Klavierkonzert" to the Rach 3 (`21b5596b…`) in MB (MB has only "Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30"; word-prefix matching cannot find `klavierkonzert` in it). Then `cargo harness fetch`, diff the snapshot, and assert in an ALIAS test that `klavierkonzert` suggests the Rach 3.

Then: user testing of the TUI with free text; adjust its layout and keys (`crates/tui/src/app.rs`). Then the web frontend project: framework choice open, TypeScript types from the spec (e.g. openapi-typescript, D28); the server needs CORS or static file serving for it. Other candidates: the remaining walkthroughs (WP-ARTIST, WORKS-COMPOSER, BOX-ALBUM, POP-SNG are TODO in mvp.md).

## Known limitations / observations
- No default database: without `--db` / `KM_DB` both binaries error. A personal-collection default (e.g. an XDG data dir) comes with real ingestion (D26).
- Performance rows list every performing credit, so pop rows show all band members and guests before the band (the artist credit comes last). Addressed by the next increment (D32).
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
