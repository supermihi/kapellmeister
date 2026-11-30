---
title: Albums contained in box sets
area: model
status: open
summary: Derive which albums a box set contains from Discogs plus explicit auxiliary records.
---

**Context:** MB does not record it, and recording overlap is unreliable ([case study](../case-study-box-sets.md)). Needed by BOX-ALBUM and BOX-ALBUMS.

**Candidate:** album ⊇ album as a derived relationship:
1. MB release → Discogs release, by URL relationship (fallback: barcode)
2. Discogs tracklist headings delimit album spans and usually name the original catalog number
3. catalog number (+ label) → MB release group, via `release_label`
4. recording overlap and AcoustID as supporting evidence only
5. *auxiliary records* fill the rest: non-personal, versioned facts (release, track span, release group) with evidence and a status (suggested / confirmed), dropped when public data makes them redundant

**Questions:** location and confirmation workflow of auxiliary records; coverage thresholds; Discogs licensing; how bonus tracks appear.
