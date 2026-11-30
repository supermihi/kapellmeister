---
title: "Name matching: FTS5 word prefixes, diacritic-insensitive"
area: search
status: accepted
summary: FTS5 word prefixes, case- and diacritic-insensitive; no typo tolerance.
---

**Context:** How typed text matches names.

**Choice:** FTS5 word prefixes with diacritics removed, any order; letters without a decomposition are folded in Rust, identically for names and input.

**Rejected:** lowercase substring match: no diacritic folding, and mid-word fragments (`maninov`) matched.

**Why:** SQLite's own machinery; word-prefix is how a search field is typed.
