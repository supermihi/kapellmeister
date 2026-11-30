---
title: One credit table, closed roles
area: model
status: accepted
summary: One credit table with a closed role set.
---

**Context:** MB has many relationship types, at different entities.

**Choice:** One credit table for all grains, with a small closed role set enforced by a Rust enum and a CHECK. Producer, engineer etc. are dropped.

**Why:** One uniform join path.
