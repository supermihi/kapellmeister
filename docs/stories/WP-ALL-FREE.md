---
title: All performances of a work, free text
status: complete
summary: Same as WP-ALL with free-text words instead of picking the work; still no individual movements.
missing:
---

Like [WP-ALL](WP-ALL.md), but instead of selecting the concerto through auto-complete, I would just type `concerto` and `3` into the search as free-text terms and rely on the result set being sufficiently small. In particular, the result would still _not_ list individual movements of the concerto, because all search terms match the parent performance of the entire work.

## Acceptance criteria

With result type *performance* and the pill "Sergei Rachmaninow":

- `concerto` lists the performances of PC2 and PC3. Richter's Préludes do not appear, although their album is titled "Piano Concerto no. 2 / 6 Préludes": album titles do not count for performances.
- `concerto 3` lists the same two performances as WP-ALL and nothing else. It matches the English work name although rows display the German one; `3` matches "No. 3", but not "Op. 30" or "op. 18".
- `concerto 3` suggests PC3, matched by both words. Ignoring suggestions leaves the words as free text.
- `concerto finale` finds nothing, although movement III is titled "Finale": names of parts do not match.
