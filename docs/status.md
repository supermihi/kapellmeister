# Status / handoff

Rewritten at the end of every iteration. A fresh session starts here (after AGENTS.md).

## Current state: iteration 1 done (2026-11-29)

**Works**
- Data model D10–D16 implemented as a projection (`crates/kapellmeister/src/project.rs`, schema in `schema.sql`, typed snapshot view in `mb.rs`). Layers: source (artist, work, album = release group, release, track, recording), derived (work closure, performance, credit), query bridge (`about`).
- `cargo harness rebuild` on `mvp`: 11 albums, 165 performances (≈ 120 single-recording, incl. 29 work-less).
- Query engine (`query.rs`): `suggest`, `results`, `expand` for performance / album / work rows over `about`; free-text `--term` is a naive substring filter on the row text.
- Name search: FTS5 index, word prefixes, case/diacritic-insensitive (D17).
- `cargo test -p harness`: all WP-ALL, POP-ALB and ALIAS walkthrough tests pass (11), plus 4 ALIAS walkthrough tests.

**Try it**
- `cargo harness km -- repl` — interactive session (D19): type `rachma`, `1`, `concerto`, `1`, `e 2`; `help` lists commands; a bare number acts on the last list (pick a suggestion / expand a row, D22)
- `cargo harness km -- suggest --type performance rachma`
- `cargo harness km -- results --type performance --pill artist:44b16e44-da77-4580-b851-0d765904573e --pill work:21b5596b-5b70-320c-bf3f-c7285f770783`
- `cargo harness km -- expand <performance id from the row>`
- `cargo harness km -- results --type album --pill artist:b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d`

## Next increment
For the user to name. Candidates: write the remaining walkthroughs (WP-ONE, WP-ARTIST, WORKS-COMPOSER, BOX-ALBUM, POP-SNG are TODO in mvp.md), or the HTTP adapter.

## Known limitations / observations
- Excerpts are performances of the root work: a single Chopin étude row is titled "Études, Op. 10". Coverage / excerpt display is not modelled yet.
- Work display names follow D8, so with `de, en` the Rach 3 row reads "Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30".
- Name matching (D17) is word-prefix and diacritic-insensitive, but not typo-tolerant; `oe` for `ö` only works where MB has such an alias.
- Album expansion shows the earliest owned product only (D10).
- Work rows cannot be expanded yet (`e <n>` on one errors); what a work expander shows is undefined in mvp.md.
- After schema changes, `cargo harness rebuild` is needed: a stale `km.sqlite` fails with SQL errors such as `no such column`.
- Pre-existing: 3 clippy `collapsible_if` warnings in `fetch.rs`; the repo is not `cargo fmt`-clean (no rustfmt.toml), so nothing has been reformatted.

## Known facts worth remembering
- Argerich Rach 3 recordings: `c2f6529a…`, `dfefbce4…`, `3389fda9…` (on Philips CD `a0bd7f76…` and Klavier Kaiser disc 5); marked `live` on the work link; recording credit says "RSO Berlin".
- Gilels Rach 3: Russian Legends disc 20; artists have Cyrillic MB names, `en` aliases only (no `de`).
- Prokofiev PC3 mvt II has nested variation sub-parts in MB, but they are not in the snapshot (recordings link the movement; D5 fetches ancestors only). Detection yields one 3-movement performance.
- MB often splits one movement over several tracks linked to the same work (Klavier Kaiser: Schumann Humoreske, Mussorgsky Bilder) — D12 handles it.
- Pop band members are individual `instrument`/`vocal` relationships; the band itself appears only in artist credits.
- Key MBIDs are constants at the top of `crates/harness/tests/walkthroughs.rs`.
