# Decision log

Short entries, newest last. Each: what was decided, why. Revisit by adding a new entry that supersedes an old one (don't silently edit history).

## 2026-11-29

### D1 — Shortest path to working code, driven by walkthroughs
Build iteratively against the walkthroughs in [mvp.md](./mvp.md) (WP-ALL, POP-ALB first) instead of writing more up-front requirements. mvp.md is authoritative; the archived docs are background only.
**Why:** requirements were getting ahead of any validation on real data.

### D2 — One well-defined test instance
`testdata/mvp/instance.yaml` lists owned releases (MBID + `title` + `why`), with the walkthrough products plus targeted noise. Each noise entry states which behaviour it guards.
**Why:** a small, fixed truth makes results reviewable; noise proves search actually filters.

### D3 — Ingestion is two stages: fetch → snapshot, project → database
- **fetch:** user truth + MB mirror → raw MB subgraph as JSON (`testdata/<instance>/snapshot/`, one file per entity, committed). Refreshed only on purpose; diffs show MB changes.
- **project:** snapshot + settings → SQLite, rebuilt from scratch every time. All data-model / ingestion logic lives here.
**Why:** the MB mirror replicates and the user edits MB, so the same release list is not reproducible over time; also makes rebuilds fast and offline.

### D4 — User truth is owned release MBIDs; `media:` is a test-data trim only
The collection is a list of owned MB release MBIDs (stored in the snapshot manifest). Ownership is always the whole release; search and derivation never look below it. Partial ownership in real collections (missing downloads, lost discs) can later be expressed as per-track *playability* metadata, which affects only playback and display, never search results or credits. The instance file's `media: [n…]` only trims what fetch writes into the snapshot; projection treats every snapshot release as wholly owned.
**Why:** the truth format should not be able to represent states the product rules out (partially owned albums are not a feature); releases are what users actually own, and release MBIDs are at least as stable as track MBIDs. The trim keeps the instance small (the Russian Legends box has 964 tracks; we need one disc).

### D5 — What fetch includes
Owned releases (after the `media:` trim), recordings of their tracks, linked works and their ancestors via `parts` only (not medley, arrangement, quotation…), all referenced artists with all aliases. Other relationships are kept as references without fetching the target.
**Why:** raw and broad, so projection can evolve without re-fetching; `parts` is the only work-work link that defines structure.

### D6 — Acceptance tests assert only stable properties
Walkthrough tests (`crates/harness/tests/walkthroughs.rs`) check e.g. "Rachmaninov is among the suggestions", never exact lists or formatting. No golden-output files; no shell scripts unless trivial.
**Why:** data, noise and heuristics change rapidly in early iterations.

### D7 — Rust, single workspace, CLI in-process; HTTP API later
Crates: `kapellmeister` (lib + `km` binary), `harness` (instance tooling + tests). The CLI calls the core in-process; the HTTP API is added as a thin adapter once walkthroughs pass. SQLite via `rusqlite` with bundled SQLite.
**Why:** strict model with closed enums benefits from the type system; HTTP would tax every early increment.

### D8 — Names: one global display name, ranked languages, no time dependence
- Settings carry a ranked language list (instance: `de, en`).
- Display name = primary alias for the first configured language that has one, else the MB name. Global per entity, not per performance (so the 1982 Argerich row shows "Deutsches Symphonie-Orchester Berlin", not "RSO Berlin").
- All names Kapellmeister knows for an entity are equivalent for search and filtering; nothing depends on dates of aliases.
- A historically correct / as-credited name is a possible later, **display-only** refinement.
**Why:** time-dependent matching would be confusing ("I neither know nor care when that orchestra was renamed").

### D9 — Searchable names
MB name + aliases whose locale is in the configured languages + credited-as names (relationship credits, artist-credit names), the latter collected into the entity's global name set. Excluded: locale-less aliases, sort names.
**Why:** credited-as names are what is printed on the owned product; locale-less aliases are mostly noise. Credited-as is effectively a context-local alias.

### D10 — Album = release group; product = owned release
An album is the MB release group of an owned release; the owned release is its product. Two owned editions of one album give one album row; "owned on N albums" counts release groups. Album rows show the release group's name, artist credit and first release year. Expanding an album with several owned products shows the tracklist of the earliest one (revisit when it matters). Albums inside box sets (owned-via) are deferred to BOX-ALBUM; until then a box is just its own compilation album.
**Why:** cheap, given by MB, matches "each once" and the archived design; the projection can be revised without migration.

### D11 — Work closure and root work
`work_closure` is the reflexive-transitive closure over all snapshot `parts` links. A recording's *root work* climbs `parts` links except `part of collection` (so a movement's root is the concerto; a single Op. 23 prélude's root is "10 Preludes, Op. 23", whose `parts` links carry no attribute in MB).
**Why:** relies on MB data being complete (mvp.md principles); collection membership must not turn a song into a performance of the whole collection.

### D12 — Performance detection (MVP heuristic)
Walk each owned release in (disc, position) order. A track continues the current run iff its recording has exactly one root work, the same as the previous track's, the same *key performers* (conductor + ensemble, or the individual performers if there are none), and none of its works occurred earlier in the run — except on the immediately preceding track (one movement split over tracks). Runs sharing a recording are merged (union-find), so the same performance on several releases is one performance. Identity: FNV-1a hash of the sorted recording MBIDs. Year = earliest year on the recordings' performance/performer relationships; length = sum of recording lengths.
**Why:** simplest rule that gets the instance right (Argerich on 2 albums = 1 performance; Humoreske/Bilder with split movements stay whole; Rubinstein's interleaved Op. 10/Op. 25 études stay separate excerpts).

### D13 — One credit table, closed roles
`credit(subject_kind ∈ {work, performance, album}, subject, artist, role, instrument?)`; roles: `composer` (MB composer, writer; inherited down `parts`), `lyricist` (lyricist, librettist), `conductor`, `ensemble` (performing orchestra; instrument/vocal/performer on a group, orchestra or choir), `soloist` (instrument/vocal/performer on a person, if the performance has a conductor or ensemble), `performer` (otherwise), `credited` (artist credits; Various Artists and [unknown] excluded). Producer, engineer etc. are dropped.
**Why:** one uniform join path; the enum is enforced in Rust and by a CHECK.

### D14 — Every recording belongs to exactly one performance
Including pop songs and recordings without a work: those become a synthetic, work-less single-recording performance (also when a recording links works with several roots, e.g. a medley). It can match artist pills, never a work pill; work-less recordings are never grouped. When works are added in MB, re-projection merges them into real performances.
**Why:** uniform result types (needed for POP-SNG); scales because grouping only happens where work data exists.

### D15 — "Entirely about": credit derivation and the `about` bridge
`about(result_kind, result, pill_kind, pill)` materializes search-model rule 2:
- performance: its credits = union of its recordings' credits (D13) ∪ composer/lyricist of its works; about every ancestor-or-self of its root work.
- album: about its release-group artist credit ∪ the artists credited on *every* performance on it (strict intersection, no tolerance yet); about the works that are ancestor-or-self of every performance's root (none if any performance is work-less). The MB credit counts: the Philips Rach 3 / Tchaikovsky 1 CD is about Kondrashin and Tchaikovsky too.
- work (roots of owned performances): about its composers/lyricists and its ancestors-or-self.
Results = rows with an `about` entry for every pill; suggestions = pill entities co-occurring in `about` with a matching result, filtered by name — so rule 6 holds by construction (a movement is never suggested under *performance*). No downward inheritance (album → performance) yet.
**Why:** one table answers results and suggestions consistently; heuristics stay in projection.

### D16 — Performance row performers (provisional)
Soloists, conductor, ensemble (in that order, display names); if none, the performers; if none, the credited artists; at most 4.
**Why:** answers the WP-ALL open question well enough; not the focus of this phase.

### D17 — Name matching: FTS5 word prefixes, diacritic-insensitive
Searchable names (D9) are indexed in an FTS5 table (`unicode61 remove_diacritics 2`). Typed text is split into words; each must be a prefix of some word of the same name, in any order (`rachm serg` → Sergei Rachmaninow). Case and diacritics are ignored (`dvorak` → Dvořák); letters without a Unicode decomposition (`ł ß ø æ œ đ ð þ ı`) are folded in Rust, identically for names and typed text. Replaces the lowercase substring match of iteration 1, so mid-word fragments (`maninov`) no longer match. Not covered: typo tolerance, and transliteration conventions (`oe` for `ö`) beyond what MB aliases provide.
**Why:** fixes diacritics with SQLite's own machinery; word-prefix is how a search field is typed.

### D18 — Performance row performers: artist credit before performers (supersedes D16's fallback order)
Soloists, conductor, ensemble; if none, the credited artists; if none, the performers; at most 4.
**Why:** with performers first, pop rows listed band members ("Ringo Starr / George Harrison / …") and Eleanor Rigby its string players; the artist credit ("The Beatles", "Arthur Rubinstein") is what one expects to read.

### D19 — `km repl`: line-based interactive session
A session-stateful REPL (rustyline for editing/history, ANSI colors unless `NO_COLOR` or not a TTY) instead of a full-screen TUI. Typed text shows numbered suggestions; a bare number picks one into a pill and lists results; `e <n>` expands, `x <n>` drops a pill, `t <types>` switches result type, `term` sets free text. Results are capped at 20 rows (`r all`). Initial state can be given with the batch flags (`--type`, `--pill`, `--term`). Interacts through the same `Engine` API as tests and batch CLI.
**Why:** the mvp.md REPL flow, no copy-pasted MBIDs, scriptable via stdin; a TUI would cost far more for no gain at this stage. rustyline is pinned to 17 (19 needs a newer rustc than 1.93).

### D20 — Expanding a performance: its recordings once, titled by their works
The row expander of a performance lists each of its recordings once, however many copies are owned, plus a note per album with the track positions ("on Klavier Kaiser … (5-2–4)"). A recording's title is the display name of the work(s) it records, without the performance's work name in front ("I. Allegro ma non tanto"; any of the root's names in any language counts, case-insensitive, at a word boundary); recordings without a work fall back to the recording name. Track titles are not used: they differ per album. Album expansion is unchanged: the tracklist as printed on the (earliest) owned product.
**Why:** a performance is the same music on every album (D12 identity is the recording set), so its children must not depend on the album; matches WP-ALL step 8. Replaces the per-copy track list of iteration 1.

### D21 — Part names relative to an ancestor are derived in projection (supersedes the title rule of D20)
`work_closure.relative_name` holds, per (ancestor, descendant), the descendant's display name without a leading name of the ancestor (any of its names — display, MB, configured-language aliases — case-insensitive, longest first, only at a word boundary, never to nothing; otherwise the display name unchanged). NULL for the work itself. Nested parts keep the intermediate level: under the concerto a variation would read "II. Tema con variazioni: Variazione I". The expander reads `relative_name` under the performance's root work; recordings without a work show their recording name.
**Why:** what a movement is called within its work is a property of the work hierarchy, not of a client; one derivation for REPL, tests and the later HTTP API. Note: the snapshot holds only linked works and their ancestors (D5), so the mvp instance has no nesting below movements to show it.

### D22 — `km repl`: a bare number refers to the list printed last
Amends D19. A bare `<n>` picks suggestion n if a suggestion list was printed last, otherwise expands result row n. Listing results discards pending suggestions, so a stale suggestion list can no longer be picked from. Expanding a work row errors ("not implemented yet"): mvp.md does not define a work-row expander. `s <text>` / `suggest <text>` is the explicit suggest command and the default when a line is no other command; `s 30` searches for a number (quoting, `"30"`, also works: the FTS query ignores the quotes). Help and the out-of-range errors say so. Every suggestion and result list ends with a dim one-line hint on what to type next ("enter 1–3 to add one as a pill", "enter 1–11 to expand a row; type text to narrow down, `x` drops the last pill").
**Why:** after `term 30` the user typed `3` against the result list and got "no suggestion 3"; numbers should mean what is on screen.


### D23 — HTTP API: `km serve`; queries are POSTed, entities are GET by kind and id; shared types crate
`km serve [--addr 127.0.0.1:7878]` (axum). Two kinds of endpoints:
- **Queries**, `POST` with a JSON body carrying the whole selection state (`Query`: `result_types`, `pills` as `{kind, id}`, `text`; all optional, `{}` is the empty query): `/api/suggest` (`{query, text}` → suggestions), `/api/results` (`Query` → rows). Nothing is kept between requests.
- **Entities**, `GET` by kind and id: `/api/performances/{id}` (summary, recordings titled relative to the work (D21), albums owned on with track positions) and `/api/albums/{id}` (summary, tracklist of the earliest owned product, D10). Each kind has its own response type (`PerformanceDetail`, `AlbumDetail`) whose `summary` equals the entity's result row. Works: none until mvp.md defines what a work row's expander shows.

A *row* is not a data-model entity: it is the summary of one result (performance, album or work) in a results response, and its `type` + `id` address the entity. The UI's *row expander* is "GET that row's entity". Errors are `{"error": "…"}`: 404 for an unknown entity (also an id of another kind), 4xx for malformed requests, 500 otherwise. Each request opens its own read-only `Engine` on a blocking thread. The engine methods mirror the endpoints (`suggest`, `results`, `performance`, `album`; the latter two return `Option`), as does the batch CLI (`km performance <id>`, `km album <id>`). The wire types live in a new crate `kapellmeister-api` (serde only; feature `clap` for the CLI, feature `client` for a blocking ureq client), re-exported by the engine, so engine, server, clients and tests share one definition; TypeScript types for the web frontend will be generated from it (D24). `serve::spawn` starts a server on a background thread (port 0 allowed) for tests and clients that bring their own server. Acceptance tests in `crates/harness/tests/api.rs`.
**Why:** both planned clients (D24) need the API, so it is the one increment that is not throwaway for either. The first draft had `POST /api/expand {row_id}`, mirroring the engine's `expand`: that put a UI concept (row, expander) into the API, guessed the entity kind from a bare id, and forced performance recordings and album tracks into one type with kind-specific optional fields. An entity's contents do not depend on the query, so they are a resource (GET, cacheable); queries stay POST because pills nest. mvp.md's "lightweight client library for acceptance tests" is the `client` feature.

### D24 — UI roadmap: a TUI and a web frontend, both over HTTP (revises D19 and mvp.md's "Graphical UI" exclusion)
Mid-term there are two clients, both talking only to the HTTP API (D23): (1) a keyboard-driven TUI (ratatui + the blocking API client; mouse support optional); (2) a full frontend project (TypeScript, a modern framework, build setup) using types generated from `kapellmeister-api`. Order: API → TUI → web. No throwaway UI code: everything built must evolve into one of these two. `km repl` stays as an in-process developer tool.

**TUI crate and process model (approved):** own crate `crates/tui` (`kapellmeister-tui`), binary `km-tui` — not a `km` subcommand, since `kapellmeister` would then depend on the TUI crate while the TUI needs `serve::spawn` from it (cycle). `km-tui --server <url>` connects to a running `km serve`; without it, `km-tui --db <path>` (or `KM_DB`) starts an in-process server via `serve::spawn` on a random localhost port — still real HTTP. The dependency on `kapellmeister` is for that spawn only: all data goes through `kapellmeister_api::client::Client`, never `Engine`. A harness entry (e.g. `cargo harness tui`, against the instance database) to be added with it.

**TUI keyboard model (approved):** the search field has focus at start.
- Typing shows live suggestions (consistent with the pills, D15); ↑/↓ moves through them, Enter picks one into a pill and clears the text.
- Backspace in an empty search field drops the last pill.
- Tab or ↓ (when no suggestion list is open) moves focus into the result list; ↑/↓ moves between rows.
- → or Enter expands a row in place (GET its entity, D23), ← collapses it. Work rows are not expandable yet.
- `p` triggers the play action (stub) on the row.
- Esc returns focus to the search field.
- The result list updates live as pills change.

**Why:** the user wants a realistic feel of the later app now. The TUI comes first because it is cheaper, stays in Rust, exercises the API with a real client before committing to type generation, and defers the framework choice until the API has settled. A web UI was estimated as less work only when mouse support was required in the TUI.

### D25 — TUI: layout, free-text term, result-type switch (details of D24)
`km-tui` / `cargo harness tui` (crate `crates/tui`: `app.rs` state and keyboard model, `ui.rs` drawing; ratatui 0.30 with crossterm). Settled while building, within D24:
- **Layout**, top to bottom: the search field (bordered; pills as `artist`/`work`-tagged chips, then the typed text); the result-type switch (one line, `all performance album work`, current one highlighted); the result list (bordered, title "Results: n", plus the applied term); a footer with the keys of the focused area, or a one-line message (play stub, errors) until the next key. The suggestion list pops up over the result list right below the search field. Expanded rows show their contents indented below the row (▸/▾ marks expandable rows); only the selected row is highlighted, and only while the result list has focus.
- **Free-text term:** the search field's text becomes the term when it is committed: focus leaves the field (Tab, or ↓ without a suggestion list), or Enter without a suggestion list. Typing alone only refreshes suggestions, so `rachma` does not empty the result list on the way to the pill. Picking a suggestion clears text and term; emptying the field (Backspace, Ctrl-U) drops the term. Suggestions ignore the term (it is the text being edited). The results title shows the applied term.
- **Result-type switch:** Ctrl-T, in either focus, cycles all → performance → album → work → all. Single choice for now; mvp.md's multiple choice is not needed by any walkthrough.
- **Further keys:** Esc in the search field closes the suggestion list; printable keys in the result list (other than `p`) and Backspace go to the search field; PgUp/PgDn/Home/End in the result list; Ctrl-C or Ctrl-Q quits.
- Every request is synchronous on the UI thread (local server, no debouncing). Entity details are cached per row (kind + id); expanded rows and the selected row survive result refreshes. Pills cannot be given on the command line yet (no pill-name endpoint).
- Acceptance tests `crates/harness/tests/tui.rs` drive `App::handle_key` and render to ratatui's `TestBackend` against an in-process server.
**Why:** committing the term on leaving the field keeps the mvp.md rule "text not turned into a pill is a free-text term" without live substring filtering fighting the suggestion flow. A control-key switch works in both focuses without stealing printable keys from the search field.


### D26 — Running from source: cargo aliases + `KM_DB`, harness is test-data tooling only (revises D24/D25's `cargo harness tui`)
`cargo harness km` / `cargo harness tui` are removed: they only injected `--db target/instances/<name>/km.sqlite`, which both binaries already take from `KM_DB`. Instead the cargo aliases `cargo km …` (`run -q --bin km --`) and `cargo tui …` (`run -q --bin km-tui --`) run the binaries from source, and the committed `.envrc` exports `KM_DB` pointing at the `mvp` instance; `.envrc` sources the untracked `.envrc.local` for personal overrides (another instance, later the personal collection). `--db` still wins per call. `cargo harness` keeps `fetch` and `rebuild` (instance.yaml → snapshot → `km.sqlite`), the only way to build a database until real ingestion exists. A top-level `README.md` points to `docs/index.md` and documents these commands.
**Why:** the wrapper was a third entry point into the same `run` functions, adding only a path. The aliases themselves carry no database, so the test-vs-personal default lives in the environment: the dev checkout defaults to the test instance, while installed binaries will default to the personal collection (a data-dir default, to be decided with ingestion), never the test data.
