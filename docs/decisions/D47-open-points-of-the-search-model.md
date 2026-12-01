---
title: Open points of the search model
area: search
status: open
summary: Album-title matches, artists repeated on album rows, unconfirmed grouping details, explicit paths.
---

**Context:** Left over from D15, D29, D41 and D42, to be decided on a larger collection.

**Questions:**
- A word matching a box's title matches everything in the box (ranked last). Grouped by album, `klavier kaiser` as free text also lists *Rachmaninoff 3 / Tchaikovsky 1* (Argerich's Rach 3 is on both); only the pill avoids it.
- Album rows repeat pilled artists: an album's artist credit is a plain string.
- Implemented but not confirmed: an album pill alone lists just the album (subsumption); the artist credit as performer key if there are no main performers; the work key is the root work only (SERIES has no group); indirect albums with a direct performance rank above those with only borrowing ones.
- An explicit path in the search field (`abbey > octopus`), perhaps as the only way to find borrowing results?
- Performances of movements as nodes of their own, so that `finale` finds the movement?
- The scope of a box pill once D36 exists.
