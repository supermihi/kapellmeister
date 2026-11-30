---
title: "Ingestion is two stages: fetch → snapshot, project → database"
area: ingestion
status: accepted
summary: Fetch MB into a committed snapshot; project the snapshot to SQLite from scratch.
---

**Context:** The mirror replicates and the user edits MB, so the same release list is not reproducible over time.

**Choice:** Two stages: *fetch* writes a raw, committed snapshot, refreshed only on purpose; *project* builds SQLite from it from scratch and holds all model logic.

**Why:** Reproducible, offline, fast rebuilds; snapshot diffs show MB changes.
