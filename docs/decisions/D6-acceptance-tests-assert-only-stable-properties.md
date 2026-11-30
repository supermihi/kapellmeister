---
title: Acceptance tests assert only stable properties
area: process
status: accepted
summary: Tests assert stable properties, no golden files.
---

**Context:** Data, noise and heuristics change rapidly.

**Choice:** Acceptance tests check e.g. "Rachmaninov is among the suggestions", never exact lists or formatting. No golden files; no shell scripts unless trivial.

**Why:** Tests should fail when a story breaks, not when data changes.
