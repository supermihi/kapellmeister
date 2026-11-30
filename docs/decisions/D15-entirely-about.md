---
title: "'Entirely about': credit derivation and the `about` bridge"
area: model
status: accepted
summary: "A materialized `about` bridge answers both results and suggestions."
---

**Context:** Search model rules 2 and 6 need one notion of "entirely about".

**Choice:** Materialize it in a bridge table. Results have an entry for every pill; suggestions are the entities co-occurring with a matching result, so rule 6 holds by construction. Album credits are a strict intersection of their performances', plus the MB credit; nothing is inherited downward (open: D35).

**Why:** One table answers results and suggestions consistently; heuristics stay in projection.
