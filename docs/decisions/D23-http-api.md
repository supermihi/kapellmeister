---
title: "HTTP API: stateless queries POSTed, entities GET by kind; shared types crate"
area: api
status: accepted
summary: Stateless queries are POSTed, entities are GET by kind; shared wire types crate.
---

`km serve` (axum). Queries are `POST` with the whole selection state in the body; nothing is kept between requests. Entities are `GET` by kind and id, each kind with its own response type; where the kind has result rows, its `summary` equals its row. A *row* is not an entity, only a result's summary addressing one. The wire types live in `kapellmeister-api` (serde; features `clap`, `client` for a blocking ureq client, `openapi`), shared by engine, server, clients and tests. Reference: the OpenAPI spec (D28).
**Rejected:** `POST /api/expand {row_id}`: it put a UI concept into the API, guessed the entity kind from a bare id, and forced tracks and recordings into one type with optional fields. Entity contents do not depend on the query, so they are cacheable resources; queries stay POST because pills nest.
