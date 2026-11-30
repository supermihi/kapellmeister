---
title: "Expanding a performance: recordings once, titled relative to the work"
area: model
status: accepted
summary: A performance lists each recording once, titled relative to the work.
---

A performance's expander lists each recording once, however many copies are owned, plus the albums it is on with track positions. Titles come from `work_closure.relative_name`, derived in projection: the descendant's display name without a leading name of the ancestor (any of its names, case-insensitive, word boundary, never to nothing), so "I. Allegro ma non tanto" under the concerto; nested parts keep the intermediate level. Recordings without a work show their recording name.
**Rejected:** track titles (they differ per album, while a performance is the same music everywhere, D12); stripping the work name in the client (a property of the work hierarchy, needed identically by every client).
