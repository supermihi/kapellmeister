---
title: "Results are grouped by keys; indirect results rank low"
area: search
status: accepted
summary: Results are grouped by any list of keys; indirect results rank below direct ones; albums stand for their songs.
---

**Context:** The same matches should be listable as performances, works, albums or composers (ALB-ARTIST, ARTIST-COMPOSER, SERIES), without weak matches or an album's individual songs drowning what the user looks for.

**Choice:** Results are grouped by a list of keys; works and composers are keys, not results. Albums that only contain matches, and performances matching only through an album's title, are *indirect*: ranked low, labelled, hideable. Ungrouped, a matching album stands for the performances it covers (subsumption). Rules: [search model](../reference/search.md). Ranking and subsumption are presentation, to be tuned on a larger collection.

**Rejected:** a result type per query (cannot list the albums containing an artist's performances, nor their composers); a coverage threshold for direct albums (cannot tell a two-composer album, 1 of 2, from a compilation); a separate pane for indirect results (sometimes the only results, e.g. `octopus abbey`); deriving indirect results by projecting matches up and down (performances of an album could not be grouped, breaking BOX-RESTRICT); subsuming all performances (under Argerich her concertos vanish while box-set tracks remain); composers and performers as keys of albums (a credit holds for some performance only, and the performances already stand for the album); no subsumption (`beatles` lists every song).

**Why:** One matching rule with independent presentation, which can change without changing what is found.
