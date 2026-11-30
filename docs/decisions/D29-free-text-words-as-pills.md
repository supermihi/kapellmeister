---
title: Free-text words are pills for any matching entity
area: search
status: accepted
summary: Each free word acts as a pill for any entity whose name matches.
---

Each unresolved word constrains results like a pill accepting any entity whose name matches it, through `about` (D15), or the result's own name (search model rule 8). Suggestions complete the trailing word(s).
**Rejected:** matching the displayed row text (one language only, and owned-on album titles matched); completing only the last word (breaks multi-word names).
**Why:** one constraint model for pills and free text; "entirely about" applies to both.
