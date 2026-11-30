---
title: "`km repl`: line-based in-process developer tool"
area: clients
status: accepted
summary: A line-based REPL as developer tool; bare numbers act on the last list.
---

**Context:** Developers need to walk through stories interactively.

**Choice:** `km repl`: line-based, stateful, scriptable via stdin. A bare number acts on the list printed last.

**Rejected:** a bare number always meaning a suggestion (after `term 30`, `3` against the result list gave "no suggestion 3").

**Why:** Stays useful as a developer tool beside the TUI (D24).
