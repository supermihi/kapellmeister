---
title: A plain pop album
status: partial
summary: Albums of a pop artist, each once, as in any other music player.
missing: grouping by album in the clients, where the compilation with one Beatles track appears as indirect (the API has it)
---

I want to list all my Beatles albums. I want each to appear exactly once; for non-classical music, the distinction between a "performance" and an "owned product" should not be visible in the UI. This baseline case should work very similar to any other music player app.
**Related data**:

- MB artist `b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d`,The Beatles
- MB release group `9162580e-5df4-32de-80cc-f45a8d8a9b1d`, Abbey Road 
- MB release `d6010be3-98f8-422c-a6c9-787e2e491e58`, Abbey Road, the edition I own.

## Acceptance criteria

- `beat` suggests *The Beatles — artist*.
- With that pill, each owned Beatles album appears once. There are no rows for songs on them, and no visible distinction between album and product.
- A various-artists compilation with one Beatles track appears but ranked lower and/or visually separated.
- Expanding *Abbey Road* shows its track list.
