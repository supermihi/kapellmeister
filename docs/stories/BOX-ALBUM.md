---
title: An album I own only through a box set
status: planned
summary: An album owned only inside a box set appears as that album, marked with the box.
missing:
---

I want to list all Miles Davis albums I own, which are _Quiet Nights_ and _Kind of Blue_. The first I own as album, the second only through the compilation *An Easy Introduction to Jazz*.

When searching for _Miles Davis_, grouped by album, I expect both to show up as direct results, the compilation at most as an indirect one. The result item for _Kind of Blue_ should reveal, though, that the album is owned through the box set.

**Related data**:
- MB release `176f68e2-013a-40ae-8f40-df9ab574cc0e`, Quiet Nights
- MB release `8ca730e0-d658-461a-9557-938a8d0b6e6c`, the box set
- Discogs `10788158`, the same box set on Discogs
- MB release-group `8e8a594f-2175-38c7-a871-abb68ec363e7`, Kind of Blue
- MB release `607f2c9a-3ece-3a44-bbcf-030e3f62f936`, one "compatible" release of Kind of Blue

**Notes**: see the [box set case study](../case-study-box-sets.md)

**UI**: an *owned-via badge* on the album row names the box set; shown only when the album is owned just as part of a box set. The row field `owned_via` exists and is always null.

**Open**: [D36](../decisions/D36-box-set-containment.md). Until then a box set is an album of its own.
