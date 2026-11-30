---
title: "HTTP API: stateless queries POSTed, entities GET by kind; shared types crate"
area: api
status: accepted
summary: Stateless queries are POSTed, entities are GET by kind; shared wire types crate.
---

**Context:** The shape of the HTTP API.

**Choice:** Stateless. Queries are `POST` with the whole selection state; entities are `GET` by kind and id, with a response type per kind whose `summary` equals its row. Wire types live in their own crate, shared by server, clients and tests.

**Rejected:** `POST /api/expand {row_id}`: it put a UI concept into the API, guessed the entity kind from a bare id, and forced tracks and recordings into one type with optional fields.

**Why:** Entity contents do not depend on the query, so they are cacheable resources; queries stay POST because pills nest.
