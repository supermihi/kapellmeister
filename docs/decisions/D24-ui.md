---
title: "UI: a TUI, then a web frontend, both only over HTTP"
area: clients
status: accepted
summary: A TUI first, then a web frontend, both only over HTTP.
---

Two clients, both using only the HTTP API (D27): a keyboard-driven TUI (ratatui, crate `crates/tui`, binary `km-tui`), then a web frontend (TypeScript, types generated from the OpenAPI spec, D28). No throwaway UI code. Its keyboard model is documented in `crates/tui/src/app.rs`.
**Rejected:** `km tui` as a subcommand (dependency cycle: the TUI needs `serve::spawn` from `kapellmeister`); web first (more work unless the TUI needed mouse support; the TUI exercises the API with a real client before committing to type generation and a framework).
