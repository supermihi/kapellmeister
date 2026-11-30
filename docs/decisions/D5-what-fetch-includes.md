---
title: What fetch includes
area: ingestion
status: accepted
summary: Fetch owned releases, their works with ancestors, and referenced artists; broad and raw.
---

**Context:** How far does fetch walk the MB graph?

**Choice:** Owned releases, recordings, works and their ancestors via `parts`, all referenced artists. Everything else stays a reference.

**Why:** Raw and broad, so projection can evolve without re-fetching; `parts` is the only work-work link that defines structure.
