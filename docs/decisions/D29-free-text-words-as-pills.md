---
title: Free-text words are pills for any matching entity
area: search
status: accepted
summary: Each free word acts as a pill for any entity whose name matches.
---

**Context:** What words that were not turned into pills mean.

**Choice:** Each acts as a pill accepting any entity whose name matches it, with the same qualifying paths (D15): artist, work, album or, only as a word (D42), performance. Suggestions complete the trailing word(s).

**Rejected:** matching the displayed row text (one language only); completing only the last word (breaks multi-word names); album titles matching only as a pill or only the album (`octopus abbey` would find nothing). The noise (Préludes on an album titled "Piano Concerto") is ranked low instead (D41).

**Why:** One constraint model for pills and free text; the same paths apply to both.
