---
title: "Search as graph reachability: a fixed list of qualifying paths"
area: search
status: accepted
summary: A result has a qualifying path from every term; the paths are a fixed list per entity type.
---

**Context:** Artists, works, albums and performances are related in many ways. Which of these relations make something a result for a search term? Following none but direct ones finds too little, following all of them connects nearly everything.

**Choice:** The collection is a graph. A performance or album is a result iff a qualifying path leads to it from every term. Paths: [specification](../search-model-v2.md). Album credits are MB's plus those shared by all performances (tolerance: D35). Paths are materialized in a bridge table, which answers results and suggestions alike.

**Rejected:**
- *A result matches a term only if all of it does, with only artists and works as terms:* excludes searching within an album (BOX-RESTRICT).
- *Arbitrary graph search:* unintuitive, and hard to implement.
- *Album credits match the album's performances:* all 10 matches this adds in the test instance are wrong (Chailly for a concerto conducted by Kondrashin). A credit holds for some performance, membership for all.
- *Only performances match:* albums would not be findable by their credits.
- *Flags on each performance telling how it matched:* a performance on two albums makes the wrong one look direct.
- *Drop borrowed matches if a neighbour on the album matches by itself:* adding a word could add results.
- *Work → album path* (all performances are of the work): unused in the test instance; the performances match.

**Why:** Monotone by construction, and suggestions and grouping keys are the same paths read backwards. New stories add edges, not rules.
