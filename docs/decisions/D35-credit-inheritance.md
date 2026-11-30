---
title: Tolerance and direction of credit inheritance
area: model
status: open
summary: How tolerant is an album credit, and do performances inherit from albums?
---

**Context:** D15 uses a strict intersection upward and nothing downward. To be decided on real data.

**Questions:**
- **Upward:** how tolerant is "shared"? Does a Chopin recital with one Liszt encore still credit Chopin?
- **Downward:** may performances inherit album credits? "Argerich and Friends" must not make Argerich soloist on tracks she does not play. Candidate: inherit only where the child has no credit in that role.
- **Children without a value** (applause, spoken intros, missing dates): ignore them when deriving container properties, but require at least one child with a value?
- **Performers outside the credit** (D32): is e.g. Domingo in a *Tannhäuser* recording main if not credited?
