---
title: One credit table, closed roles
area: model
status: accepted
summary: One credit table with a closed role set.
---

`credit(subject_kind ∈ {work, performance, album}, subject, artist, role, instrument?)`. Roles: `composer` (composer, writer; inherited down `parts`), `lyricist` (lyricist, librettist), `conductor`, `ensemble` (performing orchestra; instrument/vocal/performer on a group), `soloist` (instrument/vocal/performer on a person, if there is a conductor or ensemble), `performer` (otherwise), `credited` (artist credits, minus Various Artists / [unknown]). Producer, engineer etc. are dropped. Enforced by a Rust enum and a CHECK.
**Why:** one uniform join path.
