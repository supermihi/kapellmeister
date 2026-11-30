---
title: "UI: a TUI, then a web frontend, both only over HTTP"
area: clients
status: accepted
summary: A TUI first, then a web frontend, both only over HTTP.
---

**Context:** Which UI to build.

**Choice:** A keyboard-driven TUI (ratatui) first, then a web frontend (TypeScript), both only over HTTP. No throwaway UI code.

**Rejected:** `km tui` as a subcommand (dependency cycle: the TUI needs `serve::spawn` from `kapellmeister`); web first (more work unless the TUI needed mouse support).

**Why:** The TUI exercises the API with a real client before committing to type generation and a framework.
