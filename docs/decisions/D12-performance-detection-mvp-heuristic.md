---
title: Performance detection (MVP heuristic)
area: model
status: accepted
summary: Runs of adjacent tracks with the same root work and key performers form a performance.
---

Walk each owned release in (disc, position) order. A track continues the current run iff its recording has exactly one root work, the same as the previous track's, the same *key performers* (conductor + ensemble, else the individual performers), and none of its works occurred earlier in the run except on the immediately preceding track (a movement split over tracks). Runs sharing a recording are merged (union-find). Identity: FNV-1a hash of the sorted recording MBIDs. Year = earliest performance-relationship year; length = sum of recording lengths.
**Why:** simplest rule that gets the instance right (Argerich on 2 albums = 1 performance; split movements stay whole; Rubinstein's interleaved études stay separate excerpts).
