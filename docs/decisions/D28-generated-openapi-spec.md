---
title: OpenAPI spec generated from the server, committed, single source of truth
area: api
status: accepted
summary: OpenAPI spec generated from the server, committed, the only API reference.
---

utoipa 6 + utoipa-axum: `ToSchema` on the wire types (feature `openapi` of `kapellmeister-api`, so the TUI does not build it), `#[utoipa::path]` on the handlers; router and spec come from the same `routes!` list, so they cannot diverge. Doc comments are the schema descriptions; the API-wide description is the spec's `info`. `Option` fields of response types are marked required (and nullable), since the server always sends them; request fields stay optional (`{}` is the empty query). The spec is committed as `crates/api/openapi.json` (OpenAPI 3.1, pretty JSON), written by `km openapi`, checked by a staleness test, and served at `GET /api/openapi.json`. It is the only API reference: docs and module docs point to it instead of listing endpoints or formats. The web frontend's TypeScript types will come from it (e.g. openapi-typescript).
**Rejected:** aide (only 0.16 alpha releases); a hand-written spec (drifts); YAML (one more dependency, JSON suits jq); an endpoint table in the api crate's module doc (the previous reference, redundant with the spec).
