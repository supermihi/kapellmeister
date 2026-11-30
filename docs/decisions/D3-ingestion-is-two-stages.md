---
title: "Ingestion is two stages: fetch → snapshot, project → database"
area: ingestion
status: accepted
summary: Fetch MB into a committed snapshot; project the snapshot to SQLite from scratch.
---

- **fetch:** user truth + MB mirror → raw MB subgraph as JSON (`testdata/<instance>/snapshot/`, one file per entity, committed). Refreshed only on purpose; diffs show MB changes.
- **project:** snapshot + settings → SQLite, rebuilt from scratch every time. All data-model / ingestion logic lives here.
**Why:** the mirror replicates and the user edits MB, so the same release list is not reproducible over time; rebuilds are fast and offline.
