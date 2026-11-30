---
title: Rust, single workspace
area: architecture
status: accepted
summary: Rust workspace with bundled SQLite.
---

Crates `kapellmeister` (lib + `km`), `harness` (instance tooling + tests), `api` (D23) and `tui` (D24). SQLite via `rusqlite`, bundled. The CLI called the core in-process until the HTTP API existed (D23); since D27 it is an API client.
**Why:** a strict model with closed enums benefits from the type system; HTTP from day one would have taxed every early increment.
