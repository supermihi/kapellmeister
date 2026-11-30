---
title: "Name matching: FTS5 word prefixes, diacritic-insensitive"
area: search
status: accepted
summary: FTS5 word prefixes, case- and diacritic-insensitive; no typo tolerance.
---

Searchable names are indexed in FTS5 (`unicode61 remove_diacritics 2`). Each typed word must be a prefix of some word of the same name, in any order (`rachm serg`). Letters without a Unicode decomposition (`ł ß ø æ œ đ ð þ ı`) are folded in Rust, identically for names and input. Not covered: typos, transliteration beyond MB aliases.
**Rejected:** lowercase substring match (iteration 1): no diacritic folding, and mid-word fragments (`maninov`) matched.
**Why:** SQLite's own machinery; word-prefix is how a search field is typed.
