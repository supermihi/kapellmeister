---
title: One specific performance of a work
status: complete
summary: Reach one performance by typing a few words that match composer, work and soloist.
missing:
---

Like [WP-ALL](WP-ALL.md), but now I know beforehand that I look for Argerich's recording, and I want to select it as quickly as possible. So I just type `rach 3 arge` which should bring up only the desired result.

**Related data**:
- MB artist `3bb8b89e-5700-4d7a-aa0b-d48f8706831d`: Martha Argerich

## Walkthrough

1. With no pills and the default *result type* (all), user types `rach 3 arge`, without pausing for the *suggestion list*.
2. *Result list* shows:
   - one *performance row*: *Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30* — Argerich / Chailly / Deutsches Symphonie-Orchester Berlin — 1982. Each word matches a different entity it is about: `rach` the composer, `3` the work, `arge` the soloist.
   - after it (performances before albums, see *Result list*), the *album row* *Rachmaninoff 3 / Tchaikovsky 1*: an album that is entirely about Rachmaninov and Argerich, whose title has a "3".
   - No other performances: not Gilels's Rach 3 (no `arge`), not Argerich's Prokofiev Piano Concerto No. 3 or Tchaikovsky's Op. 23 (no `rach`; `3` does not match "23"). No work rows: a work is not about its performers.
3. Had the user paused after `arge`, the *suggestion list* would have offered *Martha Argerich — artist*. Picking her replaces `arge` with a pill and leaves `rach 3` as free text, with the same result list.
4. User triggers the *play action* on the performance row.

Decisions surfaced:
- Every word may match through a different entity; within one entity's name, words are not required to be adjacent or ordered.
- The album row is a correct result, not noise: users looking for one performance and getting its album too lose nothing.

REPL equivalent: `rach 3 arge` → result list → `play 1`.
