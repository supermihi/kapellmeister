# Decision log

Key technical decisions: what was decided, why, and which alternatives were rejected. Newest last. A decision that replaces an earlier one is folded into it (or the earlier one is deleted) and keeps the rejected alternative as a note; IDs are never reused, so gaps are deleted entries. Details of individual clients and the API live in the code (module docs).

## 2026-11-29

### D1 — Shortest path to working code, driven by walkthroughs
Build iteratively against the walkthroughs in [mvp.md](./mvp.md) instead of writing more up-front requirements. mvp.md is authoritative; the archived docs are background only.
**Why:** requirements were getting ahead of any validation on real data.

### D2 — One well-defined test instance
`testdata/mvp/instance.yaml` lists owned releases (MBID + `title` + `why`): the walkthrough products plus targeted noise, each noise entry stating which behaviour it guards.
**Why:** a small, fixed truth makes results reviewable; noise proves search actually filters.

### D3 — Ingestion is two stages: fetch → snapshot, project → database
- **fetch:** user truth + MB mirror → raw MB subgraph as JSON (`testdata/<instance>/snapshot/`, one file per entity, committed). Refreshed only on purpose; diffs show MB changes.
- **project:** snapshot + settings → SQLite, rebuilt from scratch every time. All data-model / ingestion logic lives here.
**Why:** the mirror replicates and the user edits MB, so the same release list is not reproducible over time; rebuilds are fast and offline.

### D4 — User truth is owned release MBIDs; `media:` is a test-data trim only
The collection is a list of owned release MBIDs. Ownership is always the whole release; search and derivation never look below it. Partial ownership (missing downloads, lost discs) may later become per-track *playability*, affecting only playback and display. The instance file's `media: [n…]` only trims what fetch writes; projection treats every snapshot release as wholly owned.
**Why:** the truth format should not represent states the product rules out; releases are what users own, and their MBIDs are at least as stable as track MBIDs. The trim keeps the instance small (one disc of a 964-track box).

### D5 — What fetch includes
Owned releases (after the trim), their recordings, linked works and their ancestors via `parts` only, all referenced artists with all aliases. Other relationships are kept as references without fetching the target.
**Why:** raw and broad, so projection can evolve without re-fetching; `parts` is the only work-work link that defines structure.

### D6 — Acceptance tests assert only stable properties
Walkthrough tests check e.g. "Rachmaninov is among the suggestions", never exact lists or formatting. No golden files; no shell scripts unless trivial.
**Why:** data, noise and heuristics change rapidly in early iterations.

### D7 — Rust, single workspace
Crates `kapellmeister` (lib + `km`), `harness` (instance tooling + tests), `api` (D23) and `tui` (D24). SQLite via `rusqlite`, bundled. The CLI called the core in-process until the HTTP API existed (D23); since D27 it is an API client.
**Why:** a strict model with closed enums benefits from the type system; HTTP from day one would have taxed every early increment.

### D8 — Names: one global display name, ranked languages, no time dependence
Settings carry a ranked language list (instance: `de, en`). Display name = primary alias of the first configured language that has one, else the MB name — global per entity, not per performance. All known names are equivalent for search; nothing depends on alias dates. An as-credited name is a possible later, display-only refinement.
**Why:** time-dependent matching would be confusing ("I neither know nor care when that orchestra was renamed").

### D9 — Searchable names
MB name + aliases in the configured languages + credited-as names (relationship and artist credits), collected into the entity's global name set. Excluded: locale-less aliases, sort names.
**Why:** credited-as names are what is printed on the product; locale-less aliases are mostly noise.

### D10 — Album = release group; product = owned release
Two owned editions of one album give one album row; "owned on N albums" counts release groups. Album rows show the release group's name, artist credit and first release year; expanding shows the tracklist of the earliest owned product. Albums inside box sets are deferred to BOX-ALBUM; until then a box is its own album.
**Why:** given by MB, matches "each once"; the projection can be revised without migration.

### D11 — Work closure and root work
`work_closure` is the reflexive-transitive closure over all snapshot `parts` links. A recording's *root work* climbs `parts` except `part of collection` (a movement's root is the concerto; an Op. 23 prélude's root is "10 Preludes, Op. 23").
**Why:** relies on MB data being complete; collection membership must not turn a song into a performance of the whole collection.

### D12 — Performance detection (MVP heuristic)
Walk each owned release in (disc, position) order. A track continues the current run iff its recording has exactly one root work, the same as the previous track's, the same *key performers* (conductor + ensemble, else the individual performers), and none of its works occurred earlier in the run except on the immediately preceding track (a movement split over tracks). Runs sharing a recording are merged (union-find). Identity: FNV-1a hash of the sorted recording MBIDs. Year = earliest performance-relationship year; length = sum of recording lengths.
**Why:** simplest rule that gets the instance right (Argerich on 2 albums = 1 performance; split movements stay whole; Rubinstein's interleaved études stay separate excerpts).

### D13 — One credit table, closed roles
`credit(subject_kind ∈ {work, performance, album}, subject, artist, role, instrument?)`. Roles: `composer` (composer, writer; inherited down `parts`), `lyricist` (lyricist, librettist), `conductor`, `ensemble` (performing orchestra; instrument/vocal/performer on a group), `soloist` (instrument/vocal/performer on a person, if there is a conductor or ensemble), `performer` (otherwise), `credited` (artist credits, minus Various Artists / [unknown]). Producer, engineer etc. are dropped. Enforced by a Rust enum and a CHECK.
**Why:** one uniform join path.

### D14 — Every recording belongs to exactly one performance
Recordings without a work (or with several roots, e.g. a medley) become a synthetic single-recording performance: it can match artist pills, never a work pill, and is never grouped. Adding works in MB merges them into real performances on re-projection.
**Why:** uniform result types (POP-SNG); grouping happens only where work data exists.

### D15 — "Entirely about": credit derivation and the `about` bridge
`about(result_kind, result, pill_kind, pill)` materializes search-model rule 2:
- performance: credits = union of its recordings' credits ∪ composer/lyricist of its works; about every ancestor-or-self of its root work.
- album: about its release-group artist credit ∪ the artists credited on *every* performance on it (strict intersection); about the works that are ancestor-or-self of every performance's root (none if any is work-less).
- work (roots of owned performances): about its composers/lyricists and ancestors-or-self.

Results = rows with an `about` entry for every pill; suggestions = pill entities co-occurring in `about` with a matching result, so rule 6 holds by construction. No downward inheritance (album → performance) yet.
**Why:** one table answers results and suggestions consistently; heuristics stay in projection.

### D17 — Name matching: FTS5 word prefixes, diacritic-insensitive
Searchable names are indexed in FTS5 (`unicode61 remove_diacritics 2`). Each typed word must be a prefix of some word of the same name, in any order (`rachm serg`). Letters without a Unicode decomposition (`ł ß ø æ œ đ ð þ ı`) are folded in Rust, identically for names and input. Not covered: typos, transliteration beyond MB aliases.
**Rejected:** lowercase substring match (iteration 1): no diacritic folding, and mid-word fragments (`maninov`) matched.
**Why:** SQLite's own machinery; word-prefix is how a search field is typed.

### D19 — `km repl`: line-based in-process developer tool
A session-stateful REPL (rustyline) over the HTTP API client like the batch CLI (D27), scriptable via stdin. A bare number acts on the list printed last (pick a suggestion, else expand a row). Commands: `help`.
**Rejected:** a full-screen TUI at that stage (now D24, which keeps the REPL as a developer tool); a bare number always meaning a suggestion (after `term 30`, `3` against the result list gave "no suggestion 3").

### D21 — Expanding a performance: recordings once, titled relative to the work
A performance's expander lists each recording once, however many copies are owned, plus the albums it is on with track positions. Titles come from `work_closure.relative_name`, derived in projection: the descendant's display name without a leading name of the ancestor (any of its names, case-insensitive, word boundary, never to nothing), so "I. Allegro ma non tanto" under the concerto; nested parts keep the intermediate level. Recordings without a work show their recording name.
**Rejected:** track titles (they differ per album, while a performance is the same music everywhere, D12); stripping the work name in the client (a property of the work hierarchy, needed identically by every client).

### D23 — HTTP API: stateless queries POSTed, entities GET by kind; shared types crate
`km serve` (axum). Queries are `POST` with the whole selection state in the body; nothing is kept between requests. Entities are `GET` by kind and id, each kind with its own response type; where the kind has result rows, its `summary` equals its row. A *row* is not an entity, only a result's summary addressing one. The wire types live in `kapellmeister-api` (serde; features `clap`, `client` for a blocking ureq client, `openapi`), shared by engine, server, clients and tests. Reference: the OpenAPI spec (D28).
**Rejected:** `POST /api/expand {row_id}`: it put a UI concept into the API, guessed the entity kind from a bare id, and forced tracks and recordings into one type with optional fields. Entity contents do not depend on the query, so they are cacheable resources; queries stay POST because pills nest.

### D24 — UI: a TUI, then a web frontend, both only over HTTP
Two clients, both using only the HTTP API (D27): a keyboard-driven TUI (ratatui, crate `crates/tui`, binary `km-tui`), then a web frontend (TypeScript, types generated from the OpenAPI spec, D28). No throwaway UI code. Its keyboard model is documented in `crates/tui/src/app.rs`.
**Rejected:** `km tui` as a subcommand (dependency cycle: the TUI needs `serve::spawn` from `kapellmeister`); web first (more work unless the TUI needed mouse support; the TUI exercises the API with a real client before committing to type generation and a framework).

### D26 — Running from source: cargo aliases + `KM_DB`; harness is test-data tooling
`cargo km …` / `cargo tui …` run the binaries from source; the committed `.envrc` sets `KM_DB` to the `mvp` instance and sources the untracked `.envrc.local` for overrides; `--db` wins per call. `cargo harness` only does `fetch` and `rebuild`.
**Rejected:** `cargo harness km|tui` wrappers: a third entry point that only injected a `--db` path.
**Why:** the default database lives in the environment: the dev checkout defaults to the test instance, installed binaries will default to the personal collection (data dir, decided with ingestion), never the test data.

### D27 — API first: every user interaction goes through the HTTP API
All clients (`km`, `km repl`, `km-tui`, the web frontend) and the walkthrough tests use only the HTTP API; only the server calls `Engine`. A new use case therefore starts as an endpoint, and a use case the API cannot serve is an API gap to close, not a client feature (so `km repl --pill` led to `GET /api/artists/{id}` and `/api/works/{id}`, which `km-tui --pill` uses too). The batch CLI and TUI keep their UX: without `--server <url>` they serve `--db` / `KM_DB` in-process on a random port (`serve::connect`), still real HTTP; `--server` wins over `KM_DB`. Principle stated in mvp.md; working rule in AGENTS.md.
**Rejected:** the CLI calling `Engine` in-process (D7's starting point): two paths into the engine, and the API was not guaranteed to cover what the CLI could do; walkthroughs against `Engine` (they would not prove the API fulfils the use cases; `tests/api.rs` keeps an HTTP-equals-engine check); a separate CLI crate (the boundary would still be convention, since it needs `serve` for the in-process server).
**Why:** the web frontend can only do what the API offers; with every client on the API, the API is complete for every existing use case by construction.

### D28 — OpenAPI spec generated from the server, committed, single source of truth
utoipa 6 + utoipa-axum: `ToSchema` on the wire types (feature `openapi` of `kapellmeister-api`, so the TUI does not build it), `#[utoipa::path]` on the handlers; router and spec come from the same `routes!` list, so they cannot diverge. Doc comments are the schema descriptions; the API-wide description is the spec's `info`. `Option` fields of response types are marked required (and nullable), since the server always sends them; request fields stay optional (`{}` is the empty query). The spec is committed as `crates/api/openapi.json` (OpenAPI 3.1, pretty JSON), written by `km openapi`, checked by a staleness test, and served at `GET /api/openapi.json`. It is the only API reference: docs and module docs point to it instead of listing endpoints or formats. The web frontend's TypeScript types will come from it (e.g. openapi-typescript).
**Rejected:** aide (only 0.16 alpha releases); a hand-written spec (drifts); YAML (one more dependency, JSON suits jq); an endpoint table in the api crate's module doc (the previous reference, redundant with the spec).

### D29 — Free-text words are pills for any matching entity; completion on trailing words
Search model rule 8 (mvp.md), driven by WP-ONE and WP-ALL-FREE (promoted to MVP: it needs nothing beyond WP-ONE). The typed text is split into words; each unresolved word constrains the result like a pill that accepts *any* entity with a name matching it (word prefix, D17), through the same `about` bridge (D15), or the result's own name. Words of digits only match whole words (`3` ≠ "Op. 30"). Parts' names and owned-on album titles do not count. The suggestion list completes the last word or last few words (longer matches first), consistent with pills and the other free words; a pick replaces exactly the words it matched. Clients open it after a ~250 ms typing pause. With several result types, rows are ordered works, performances, albums.
**Rejected:** matching the displayed row text (iteration 1: one substring, display names only, so `concerto` missed the German-named Rach 3, and owned-on album titles let it match Richter's Preludes); completing the last word only (breaks multi-word names, ALIAS step 3); whole text as one name (empty dropdown for `rach 3 arge`); digit words as prefixes (`3` matched op. 32, op. 39).
**Why:** one constraint model for resolved and unresolved words; "entirely about" applies to free text the same way as to pills.

### D30 — Rows carry structured credits; clients choose whom to show
Artists in rows and suggestions are `ArtistRef {id, name}`. A performance row carries all its credits as `{artist, role}` (roles of D13, composers included, each pair once); a work row and a work suggestion carry their composers. The server makes no display selection: which roles to show, how many names fit and leaving out artists that are pills (they are in the search field already) are client concerns. Shared client helpers live in the api crate (`PerformanceRow::performers()`: soloists, conductors, ensembles, performers, then the artist credit minus composers and lyricists; `title(pills)`: "Composer: work"; `without_pills`). D18 (key performers, at most 4, on the server) is withdrawn.
**Rejected:** a server-side `performers` selection (D18): the number of names depends on screen and configuration, and dropping minor performers (Eleanor Rigby's string players) is a matter of relationship filtering in projection, not of row display; a suggestion `detail {text, type}`: preformatted text cannot leave out a composer that is a pill; a server-supplied rank among credits (kept out for now).
**Why:** a row's contents must not depend on the query (D23), but what is worth showing does: only the client knows the pills and the space.
