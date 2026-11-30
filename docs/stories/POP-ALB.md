---
title: A plain pop album
status: complete
summary: Albums of a pop artist, each once, as in any other music player.
missing:
---

I want to list all my Beatles albums. I want each to appear exactly once; for non-classical music, the distinction between a "performance" and an "owned product" should not be visible in the UI. This baseline case should work very similar to any other music player app.
**Related data**:

- MB artist `b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d`,The Beatles
- MB release group `9162580e-5df4-32de-80cc-f45a8d8a9b1d`, Abbey Road 
- MB release `d6010be3-98f8-422c-a6c9-787e2e491e58`, Abbey Road, the edition I own.

## Walkthrough

0. User selects *album* as result type through the *result type switch*
1. User types `beat` into the *search field*.
2. *Suggestion list* shows *The Beatles — artist*.
3. User picks it. A *pill* "The Beatles" appears.
4. *Result list* shows albums (result type *album*), one *album row* each: *Abbey Road* — The Beatles — 1969, and every other owned Beatles album, each once.
   - No performance rows for the individual songs, and no visible distinction between album and owned product.
5. User clicks the *row expander* on *Abbey Road*: the track list appears, like in any music player.
6. User triggers the *play action* on the row.

Decisions surfaced:
- A various-artists compilation with one Beatles track does not appear (see [search model](../reference/search.md), rule 2). It is reachable via the *post-pivot*: Beatles performances → albums.
