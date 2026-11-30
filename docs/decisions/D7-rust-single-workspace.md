---
title: Rust, single workspace
area: architecture
status: accepted
summary: Rust workspace with bundled SQLite.
---

**Context:** Technology.

**Choice:** Rust, one workspace, SQLite via bundled `rusqlite`.

**Why:** A strict model with closed enums benefits from the type system.
