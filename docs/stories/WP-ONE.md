---
title: One specific performance of a work
status: complete
summary: Reach one performance by typing a few words that match composer, work and soloist.
missing:
---

Like [WP-ALL](WP-ALL.md), but now I know beforehand that I look for Argerich's recording, and I want to select it as quickly as possible. So I just type `rach 3 arge` which should bring up only the desired result.

**Related data**:
- MB artist `3bb8b89e-5700-4d7a-aa0b-d48f8706831d`: Martha Argerich

## Acceptance criteria

`rach 3 arge` with no pills and all result types:

- Each word may match a different entity: `rach` the composer, `3` the work, `arge` the soloist. Within one name, words need not be adjacent or ordered.
- The only performance is Argerich's Rach 3: not Gilels's (no `arge`), nor her Prokofiev PC3 or Tchaikovsky op. 23 (no `rach`; `3` does not match "23").
- The album *Rachmaninoff 3 / Tchaikovsky 1* follows it. This is a correct result, not noise: it is entirely about Rachmaninov and Argerich, and its title has a "3".
- There are no work rows: a work is not about its performers.
- *Martha Argerich* is suggested; picking her replaces only `arge` and leaves the results unchanged.
