---
title: "`km repl`: line-based in-process developer tool"
area: clients
status: accepted
summary: A line-based REPL as developer tool; bare numbers act on the last list.
---

A session-stateful REPL (rustyline) over the HTTP API client like the batch CLI (D27), scriptable via stdin. A bare number acts on the list printed last (pick a suggestion, else expand a row). Commands: `help`.
**Rejected:** a full-screen TUI at that stage (now D24, which keeps the REPL as a developer tool); a bare number always meaning a suggestion (after `term 30`, `3` against the result list gave "no suggestion 3").
