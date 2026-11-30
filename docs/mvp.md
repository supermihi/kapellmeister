# Kapellmeister — MVP Description

This document defines what the MVP is: its scope, which [user stories](./stories/) it covers, the search model, the UI concepts, and a walkthrough per included story.

Principles:
- Prefer simple, revisable choices: the model is a deterministic projection of the sources, so a changed heuristic means re-running the projection, not migrating data.
- Acceptance tests run on real data: the stories' related data first, then a curated subset of my own collection.
- **API first:** every user interaction goes through the HTTP API, so the API fulfils every use case by construction. A use case starts as an endpoint in the API's spec; clients (CLI, TUI, web) and the walkthrough tests use only the API ([D27](./decisions/)).
- Gaps in MusicBrainz data are not blockers. Users are assumed to complete MusicBrainz data (e.g. missing work types or `parts` attributes like *movement* / *part of collection*) *before* ingesting it. Heuristics may rely on such data being present; fallbacks for missing data are optional.

## 1. Scope

### Backend

HTTP API exposing the query engine, stateless (no "session" concept or similar). Each request contains all query parameters and returns all results. No pagination. Its OpenAPI spec, `crates/api/openapi.json`, is the API reference ([D28](./decisions/)).

### Clients

Developer clients:
- a CLI
- plain HTTP requests for one-shot tests;
- a lightweight client library for acceptance tests

Clients keep session state to allow multi-step stories. The CLI needs to support all (sub)requests in batch mode: all context / "session state" (e.g. resolved artist pills) can be supplied as options to make the CLI call stateless and self-contained.

On top, an interactive model with some color theming allows developers to walk through use cases in a flow that closely resembles the later UI. Implemented as `km repl` ([D19](./decisions/)).

UI clients over the HTTP API: a keyboard-driven TUI first, then a web frontend project ([D24](./decisions/)). The HTTP API is `km serve` ([D23](./decisions/)); the CLI is a client of it too ([D27](./decisions/)).

### Devices

Developer desktop only.

### Ingestion

**TODO** — which parts of onboarding are MVP (matching files to MB tracks; manual resolution of ambiguous matches?).

### Explicitly out
- Graphical UI beyond the TUI and web clients of [D24](./decisions/)
- Discogs and AcoustID as sources
- all stories with timelines != `MVP`
- performance and security considerations
- playback (scope ends where a story's final result set is returned).

## Credit derivation parking lot

The following open questions will be decided based on real data durch MVP or later iteration.

- **Upward (children → container):** a container is credited with what its children share. MVP: strict intersection plus the MB release-group credit ([D15](./decisions/)). How tolerant is "share"? E.g. does a Chopin recital with one Liszt encore still credit Chopin?
- **Recordings → performance:** a performance's credits are the union of its recordings' credits (decided). Role mapping: [D13](./decisions/). Main vs. side performers: the recording's artist credit decides; band members are folded into their credited group ([D32](./decisions/)). Still open: e.g. Domingo in a *Tannhäuser* recording, if not credited.
- **Downward (container → children):** performance credits may inherit album credits "in some way". Limits needed: an album "Argerich and Friends" must not make Argerich soloist on tracks she does not play. Candidate: inherit only where the child has no credit in that role.
- **Children without a value** (applause tracks, spoken intros, missing dates): ignore them when deriving container properties, but require at least one child with a value. Deferred.
- **Partially owned albums:** not a feature.
- **Subsumption:** should a performance get its own row when an album in the same results consists entirely of matching performances? Deferred ([D32](./decisions/)).

