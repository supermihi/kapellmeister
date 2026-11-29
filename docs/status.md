# Status / handoff

Rewritten at the end of every iteration. A fresh session starts here (after AGENTS.md).

## Current state: iteration 0 done (2026-11-29)

**Works**
- Test instance `mvp` (`testdata/mvp/instance.yaml`): 11 releases, 356 owned tracks — see each entry's `why`.
- `cargo harness fetch` writes the snapshot (11 releases, 353 recordings, 363 works, 226 artists, ~4.6 MB); output is byte-identical across runs. Snapshot is committed.
- `cargo harness rebuild` creates `target/instances/mvp/km.sqlite` (stub: only a `meta` table).
- `km` CLI (`suggest`, `results`, `expand`; `--type`, `--pill artist:<mbid>|work:<mbid>`, `--term`, `--json`) over a stub query engine (`crates/kapellmeister/src/query.rs`) that returns empty results.
- `cargo test -p harness`: 7 walkthrough tests, **all failing by design** (stubs).

**MB data audit** of the instance: the walkthrough data is complete (Rach 3: recording→movement→Op. 30 `parts` links, soloist/conductor/orchestra rels with dates; Beatles: works and performers). Only gaps are in noise: Klavier Kaiser commentary tracks without works, some pop tracks without work/performer rels. No MB edits needed.

## Next increment

1. **Propose a working-draft data model** (entities, relationships, credit roles) to the user — *before* writing projection code. Must support at least: performance rows (work, key performers, year, length, owned-on albums), album rows, suggestions consistent with pills, row expansion.
2. After approval: projection + query logic for **WP-ALL**, then POP-ALB, until the walkthrough tests pass.

## Open questions for the user
- D9 (searchable names) proposed, not confirmed — see [decisions.md](./decisions.md).
- Which performers a performance row shows when roles differ (concerto vs. solo vs. opera) — from mvp.md WP-ALL.
- What an "album" is in the model (release group? per box-set disc?) — the Klavier Kaiser discs also exist as standalone releases in the box's release group; Russian Legends contains nested sub-boxes. Not needed for WP-ALL / POP-ALB beyond "owned on N albums".

## Known facts worth remembering
- Argerich Rach 3 recordings: `c2f6529a…`, `dfefbce4…`, `3389fda9…` (on Philips CD `a0bd7f76…` and Klavier Kaiser disc 5); marked `live` on the work link; recording credit says "RSO Berlin".
- Gilels Rach 3: Russian Legends disc 20; artists have Cyrillic MB names, `en` aliases only (no `de`).
- Prokofiev PC3 mvt II has nested variation sub-parts (multi-level `parts`).
- Key MBIDs are constants at the top of `crates/harness/tests/walkthroughs.rs`.
