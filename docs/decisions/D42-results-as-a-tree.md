---
title: "Results are a tree built by the server"
area: api
status: accepted
summary: Results are a tree of groups and rows, with everything query-dependent on the nodes; pills are artists, works and albums.
---

**Context:** The API shape for grouped, direct and indirect results (D41).

**Choice:** A query carries a list of group keys. The response is a tree: group nodes with an entity as key, result nodes with a row. Whatever depends on the query (match counts, indirect, the albums borrowed from) is on the nodes, so rows stay equal to their entity's summary (D23, D30).
- An album's group header is the album result; the album is not listed inside itself. Expanding the album to its contents is independent of the tree.
- Whether an album is indirect depends on the query only, not on the enclosing groups.
- Hiding indirect results is part of the query: a hidden album is no key, so direct performances on it stay listed (Argerich's Scherzo, owned only on *Klavier Kaiser*).
- A group says which key it is by: composers and performers are both artists, so nested groups would not show where the results without a key begin.
- Suggestions and group keys share one type, an entity summary.
- Performances are no pills and not suggested.

**Rejected:**
- *A flat list with keys, grouped by the client:* every client would reimplement overlap, ranking and subsumption.
- *Rows in a map, the tree holding ids:* few rows are repeated (1.4 main performers on average).
- *Filtering indirect results in the client:* dropping an indirect album would lose direct performances.
- *Performance pills:* a performance is named like its work, so the work's suggestion is enough. The exception, recordings without a work, are found by free text.
