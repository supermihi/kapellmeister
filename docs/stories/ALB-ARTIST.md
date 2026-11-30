---
title: All albums featuring an artist
status: idea
summary: Albums containing at least one recording with an artist in any role.
missing:
---

I want to list all owned albums that contain at least one recording with Martha Argerich in any role.

This is similar to [WP-ARTIST](WP-ARTIST.md), but the result type is now album, not performance.

With the sample data from that WP-ARTIST, I expect those three albums to show up.

**Note**: search model rule 2 excludes such albums. Candidate: a *post-pivot* that turns a result set (the artist's performances) into the albums containing it.
