---
title: "User truth is owned release MBIDs; `media:` is a test-data trim only"
area: ingestion
status: accepted
summary: The collection is a list of whole owned releases; partial ownership is not represented.
---

**Context:** What does a user own?

**Choice:** A list of release MBIDs, each owned as a whole; search and derivation never look below it. Partial ownership (missing downloads, lost discs) may become per-track *playability*, affecting only playback and display. `media:` in an instance only trims test data.

**Why:** The truth format should not represent states the product rules out. Releases are what users own, and their MBIDs are at least as stable as track MBIDs. The trim keeps the instance small (one disc of a 964-track box).
