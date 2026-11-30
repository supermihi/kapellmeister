---
title: "Main and side performers: the recording's artist credit decides"
area: model
status: accepted
summary: The recording artist credit decides main and side performers; band members are folded.
---

**Context:** Rows listed session players and band members like the main artists.

**Choice:** The recording's artist credit decides: named performers are main, members of a named group are folded into it, others are side performers. If it names none of them, all are main. Side performers stay searchable but rank lower, and rows show at most their number. An album suggestion ranks as main if the artist has a non-side credit on one of its performances (*Kind of Blue* is about Coltrane). Membership dates are ignored, as for names (D8). No configuration: a changed heuristic costs a rebuild, and the right knob is unknown until a counterexample, which becomes a noise entry plus a test.

**Rejected:** MB's `guest` attribute (inconsistent: the Revolver horns and Billy Preston lack it); dropping non-credited performers (loses jazz sidemen such as Coltrane on *Kind of Blue*); client role order (put the band after all its members); promoting a folded group to `ensemble` (unnecessary with credit order); separating band from orchestra membership (MB uses `member of band` for both); a genre or canonical-performance classification (no MB data to base it on).

**Why:** MB's classical style guide puts every main performer in the credit, while pop and jazz credit the band or leader: in the test instance, 1 of 376 performer links on classical releases points outside the credit, against all 147 on Abbey Road and Revolver. The rule is genre-neutral and needs no classification.
