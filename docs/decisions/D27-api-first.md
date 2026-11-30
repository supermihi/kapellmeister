---
title: "API first: every user interaction goes through the HTTP API"
area: api
status: accepted
summary: All clients and acceptance tests use only the HTTP API.
---

**Context:** Clients could call the engine directly.

**Choice:** Only the server calls `Engine`; all clients and the acceptance tests use the HTTP API. Without `--server`, clients serve the database in-process (`serve::connect`), still over real HTTP; `--server` wins over `KM_DB`.

**Rejected:** the CLI calling `Engine` (two paths into the engine, and no guarantee that the API covers what the CLI can do); acceptance tests against `Engine` (would not prove the API fulfils the stories; `tests/api.rs` keeps an HTTP-equals-engine check); a separate CLI crate (the boundary would still be convention, since it needs `serve`).

**Why:** The web frontend can only do what the API offers.
