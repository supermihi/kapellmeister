---
title: What fetch includes
area: ingestion
status: accepted
summary: Fetch owned releases, their works with ancestors, and referenced artists; broad and raw.
---

Owned releases (after the trim), their recordings, linked works and their ancestors via `parts` only, all referenced artists with all aliases. Other relationships are kept as references without fetching the target.
**Why:** raw and broad, so projection can evolve without re-fetching; `parts` is the only work-work link that defines structure.
