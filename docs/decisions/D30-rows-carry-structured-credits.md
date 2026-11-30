---
title: Rows carry structured credits; clients choose whom to show
area: api
status: accepted
summary: Rows carry structured credits; clients choose whom to show.
---

Rows and suggestions carry artists with ids and roles; the server makes no display selection. Which artists to show, how many, and omitting those that are pills is up to the client.
**Rejected:** server-picked key performers (former D18): space depends on the client, and dropping minor performers belongs to relationship filtering in projection; preformatted suggestion detail text (cannot omit a pill composer).
**Why:** a row must not depend on the query (D23), but what is worth showing does.
