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
