---
title: "'Entirely about': credit derivation and the `about` bridge"
area: model
status: accepted
summary: "A materialized `about` bridge answers both results and suggestions."
---

`about(result_kind, result, pill_kind, pill)` materializes search-model rule 2:
- performance: credits = union of its recordings' credits ∪ composer/lyricist of its works; about every ancestor-or-self of its root work.
- album: about its release-group artist credit ∪ the artists credited on *every* performance on it (strict intersection); about the works that are ancestor-or-self of every performance's root (none if any is work-less).
- work (roots of owned performances): about its composers/lyricists and ancestors-or-self.

Results = rows with an `about` entry for every pill; suggestions = pill entities co-occurring in `about` with a matching result, so rule 6 holds by construction. No downward inheritance (album → performance) yet.
**Why:** one table answers results and suggestions consistently; heuristics stay in projection.
