# Decision log

Key technical decisions: what was decided, why, and which alternatives were rejected. Newest last. A decision that replaces an earlier one is folded into it (or the earlier one is deleted) and keeps the rejected alternative as a note; IDs are never reused, so gaps are deleted entries. Details of individual clients and the API live in the code (module docs).

Key design decisions only; no details, no spec, no walkthroughs.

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

### D29 — Free-text words are pills for any matching entity
Each unresolved word constrains results like a pill accepting any entity whose name matches it, through `about` (D15), or the result's own name (search model rule 8). Suggestions complete the trailing word(s).
**Rejected:** matching the displayed row text (one language only, and owned-on album titles matched); completing only the last word (breaks multi-word names).
**Why:** one constraint model for pills and free text; "entirely about" applies to both.

### D30 — Rows carry structured credits; clients choose whom to show
Rows and suggestions carry artists with ids and roles; the server makes no display selection. Which artists to show, how many, and omitting those that are pills is up to the client.
**Rejected:** server-picked key performers (former D18): space depends on the client, and dropping minor performers belongs to relationship filtering in projection; preformatted suggestion detail text (cannot omit a pill composer).
**Why:** a row must not depend on the query (D23), but what is worth showing does.

### D31 — Free words in the API: query text, own names, suggestions say what remains
`Query.text` is the search field's whole text; the server splits it into words (runs of letters and digits) and applies each as in D29. `POST /api/suggest` takes a plain `Query` and completes the trailing words of its text: for k from all words down to one, entities whose name matches the last k words together and that co-occur with a result of the query with those words removed; an entity is listed once, for its largest k. Each suggestion carries `remaining_text`, the field's text after picking it, so clients never tokenize. Results' *own names* (rule 8) are indexed with the entity names: album = release-group title plus owned release titles; a work-less performance (D14) = its recording name; a work is its own name through `about`. Digit-only words are whole-word FTS terms. Clients: results follow every keystroke, the TUI opens suggestions after a 250 ms pause; the REPL treats a typed line as the field's text.
**Rejected:** a separate suggest `text` beside the free words (the client would decide what is being completed and could not offer multi-word matches); a matched-word count (clients would have to split words exactly like the server); committing free text on Enter (no longer needed: a half-typed `rachma` matches as a prefix, so live filtering does not empty the list).
**Why:** one text field, one request shape; the server owns word splitting.

### D32 — Main and side performers: the recording's artist credit decides
A recording's *main performers* are the artists in its artist credit, in credit order. A performer (instrument, vocal, performer relationship) who is a `member of band` of a group in that credit, and is not credited directly, is *folded* into the group: no individual credit. Every other performer is a *side* performer (new role `side`, extending D13): still in `about`, so searchable and pickable, but ranked below main credits in suggestions and left out of rows by clients (at most "+N"; listed in the expander). Fallback: if the credit names none of the recording's performers, directly or by membership (e.g. only the composer is credited), all performers are main. Rows list main performers in credit order, then side performers; the server orders, clients choose how many to show (D30). Relationship roles stay attached as information but no longer decide order. Fetch adds the performers' `member of band` artist-artist relationships (as references, D5). Membership dates are ignored, as for names (D8). No configuration options: the projection is rebuilt from scratch, so a changed heuristic costs a rebuild, and the right knob is unknown until a counterexample (which becomes an `instance.yaml` noise entry plus a test).
**Rejected:** MB's `guest` attribute (applied inconsistently: 9 uses in the instance, all on two Beatles recordings; the Revolver horns and Billy Preston lack it); dropping non-credited performers (loses jazz sidemen such as Coltrane on *Kind of Blue*); the client role order of D30 (soloist, conductor, ensemble, performer, credited), which put the band after all its members; promoting a folded group to `ensemble` (unnecessary with credit order); separating band from orchestra membership (MB uses `member of band` for both, and string quartets are artist type `Group` like bands).
**Why:** MB's classical style guide puts every main performer (soloist, orchestra, conductor) in the track credit, while pop and jazz credit the band or leader and keep musicians in relationships: in the instance, 1 of 376 performer links on the classical releases points outside the credit, against all 147 on Abbey Road and Revolver. The rule is genre-neutral and needs no classical/pop classification.
**Deferred:** *subsumption*, i.e. omitting performance rows that an album in the same results covers entirely (`beatles` would show 2 albums plus *Across the Universe*). It hides classical rows too (under `argerich`, her concertos vanish into their albums while box-set tracks remain); a variant limited to single-recording performances is an option. A "canonical performance" or genre classification (genre tags, writer-performs, `cover`) was considered and deferred: MB has no canonical-recording flag, and tags are sparse on classical releases.
**Implementation details:** standing is decided per recording (`project::standings`); in a performance, an artist main on any recording is not also side. Main performers outside the credit (the fallback; none in the instance) follow the credited ones, ordered soloist, conductor, ensemble, performer. Suggestion ranking: an artist matches as main if it has a non-side credit on the result, or, for an album, on one of its performances (album `about` intersects performance artists, side ones included, so *Kind of Blue* is about Coltrane).
