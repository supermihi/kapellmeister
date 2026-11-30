---
title: All performances of a work, free text
status: complete
summary: Same as WP-ALL with free-text words instead of picking the work; still no individual movements.
missing:
---

Like [WP-ALL](WP-ALL.md), but instead of selecting the concerto through auto-complete, I would just type `concerto` and `3` into the search as free-text terms and rely on the result set being sufficiently small. In particular, the result would still _not_ list individual movements of the concerto, because all search terms match the parent performance of the entire work.

## Walkthrough

1. As WP-ALL steps 1–4: *result type* *performance*, *pill* "Sergei Rachmaninow".
2. User types `concerto`. The *suggestion list* offers Rachmaninov's concertos (No. 2, No. 3); the user ignores it.
   - `concerto` is a free-text word: the *result list* shows the performances of PC2 and PC3. Richter's Preludes do not appear, although the album they are owned on is titled "Piano Concerto no. 2 / 6 Préludes" (album titles do not count for performances, rule 8).
3. User types ` 3`, the search field reads `concerto 3`. The suggestion list offers PC3 (matched by both words or by `3` alone); the user ignores it again.
4. *Result list* shows the same two *performance rows* as WP-ALL step 7 (Argerich 1982, Gilels 1949), and nothing else:
   - Both match `concerto` through the work's English name, although the rows display the German one (all names count).
   - `3` matches "No. 3" but not "Op. 30" or PC2's "op. 18"; digit words match whole words only.
   - No rows for individual movements: results are performances of the whole concerto, and `concerto` and `3` match the concerto itself.

Decisions surfaced:
- Free-text words are matched against names, not against the displayed row text: displayed names are one language only (D8), and albums a performance is owned on are not what it is about.
- Names of parts do not match: `concerto finale` finds nothing, although movement III of the Rach 3 is titled "Finale".

REPL equivalent: `rachma` → `pick 1` → `concerto 3` (text without `pick` stays free text) → result list.
