---
title: "API first: every user interaction goes through the HTTP API"
area: api
status: accepted
summary: All clients and acceptance tests use only the HTTP API.
---

All clients (`km`, `km repl`, `km-tui`, the web frontend) and the walkthrough tests use only the HTTP API; only the server calls `Engine`. A new use case therefore starts as an endpoint, and a use case the API cannot serve is an API gap to close, not a client feature (so `km repl --pill` led to `GET /api/artists/{id}` and `/api/works/{id}`, which `km-tui --pill` uses too). The batch CLI and TUI keep their UX: without `--server <url>` they serve `--db` / `KM_DB` in-process on a random port (`serve::connect`), still real HTTP; `--server` wins over `KM_DB`. Principle stated in mvp.md; working rule in AGENTS.md.
**Rejected:** the CLI calling `Engine` in-process (D7's starting point): two paths into the engine, and the API was not guaranteed to cover what the CLI could do; walkthroughs against `Engine` (they would not prove the API fulfils the use cases; `tests/api.rs` keeps an HTTP-equals-engine check); a separate CLI crate (the boundary would still be convention, since it needs `serve` for the in-process server).
**Why:** the web frontend can only do what the API offers; with every client on the API, the API is complete for every existing use case by construction.
