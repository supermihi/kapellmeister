---
title: "User truth is owned release MBIDs; `media:` is a test-data trim only"
area: ingestion
status: accepted
summary: The collection is a list of whole owned releases; partial ownership is not represented.
---

The collection is a list of owned release MBIDs. Ownership is always the whole release; search and derivation never look below it. Partial ownership (missing downloads, lost discs) may later become per-track *playability*, affecting only playback and display. The instance file's `media: [n…]` only trims what fetch writes; projection treats every snapshot release as wholly owned.
**Why:** the truth format should not represent states the product rules out; releases are what users own, and their MBIDs are at least as stable as track MBIDs. The trim keeps the instance small (one disc of a 964-track box).
