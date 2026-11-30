---
title: Acceptance tests assert only stable properties
area: process
status: accepted
summary: Tests assert stable properties, no golden files.
---

Walkthrough tests check e.g. "Rachmaninov is among the suggestions", never exact lists or formatting. No golden files; no shell scripts unless trivial.
**Why:** data, noise and heuristics change rapidly in early iterations.
