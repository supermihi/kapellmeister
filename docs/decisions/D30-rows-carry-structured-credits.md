---
title: Rows carry structured credits; clients choose whom to show
area: api
status: accepted
summary: Rows carry structured credits; clients choose whom to show.
---

**Context:** Who decides which artists a row shows.

**Choice:** Rows and suggestions carry artists with ids and roles; the client chooses whom to show, how many, and omits those that are pills.

**Rejected:** server-picked key performers (space depends on the client, and dropping minor performers belongs to projection); preformatted suggestion text (cannot omit a pill composer).

**Why:** A row must not depend on the query (D23), but what is worth showing does.
