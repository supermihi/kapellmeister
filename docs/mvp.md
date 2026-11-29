# Kapellmeister — MVP Description

This document defines what the MVP is: its scope, which [user stories](./user-stories.md) it covers, the search model, the UI concepts, and a walkthrough per included story.

Principles:
- Prefer simple, revisable choices: the model is a deterministic projection of the sources, so a changed heuristic means re-running the projection, not migrating data.
- Acceptance tests run on real data: the stories' related data first, then a curated subset of my own collection.
- **API first:** every user interaction goes through the HTTP API, so the API fulfils every use case by construction. A use case starts as an endpoint in the API's spec; clients (CLI, TUI, web) and the walkthrough tests use only the API ([D27](./decisions.md)).
- Gaps in MusicBrainz data are not blockers. Users are assumed to complete MusicBrainz data (e.g. missing work types or `parts` attributes like *movement* / *part of collection*) *before* ingesting it. Heuristics may rely on such data being present; fallbacks for missing data are optional.

## 1. Scope

### Backend

HTTP API exposing the query engine, stateless (no "session" concept or similar). Each request contains all query parameters and returns all results. No pagination. Its OpenAPI spec, `crates/api/openapi.json`, is the API reference ([D28](./decisions.md)).

### Clients

Developer clients:
- a CLI
- plain HTTP requests for one-shot tests;
- a lightweight client library for acceptance tests

Clients keep session state to allow multi-step stories. The CLI needs to support all (sub)requests in batch mode: all context / "session state" (e.g. resolved artist pills) can be supplied as options to make the CLI call stateless and self-contained.

On top, an interactive model with some color theming allows developers to walk through use cases in a flow that closely resembles the later UI. Implemented as `km repl` ([D19](./decisions.md)).

UI clients over the HTTP API: a keyboard-driven TUI first, then a web frontend project ([D24](./decisions.md)). The HTTP API is `km serve` ([D23](./decisions.md)); the CLI is a client of it too ([D27](./decisions.md)).

### Devices

Developer desktop only.

### Ingestion

**TODO** — which parts of onboarding are MVP (matching files to MB tracks; manual resolution of ambiguous matches?).

### Explicitly out
- Graphical UI beyond the TUI and web clients of [D24](./decisions.md)
- Discogs and AcoustID as sources
- all stories with timelines != `MVP`
- performance and security considerations
- playback (scope ends where a story's final result set is returned).

## 2. Included stories

This list is authoritative for MVP scope; the `Timeline` field in the user stories is a priority hint.

- [WP-ALL](./user-stories.md#wp-all-all-performances-of-a-work)
- [WP-ONE](./user-stories.md#wp-one-one-specific-performance-of-a-work)
- [WP-ARTIST](./user-stories.md#wp-artist-all-performances-of-a-given-performer--composer-combination)
- [WORKS-COMPOSER](./user-stories.md#works-composer-all-works-of-a-composer-that-i-own-performances-of)
- [BOX-ALBUM](./user-stories.md#box-album-an-album-i-own-only-through-a-box-set) (excluding Discogs ingestion)
- [POP-ALB](./user-stories.md#pop-alb-a-plain-pop-album)
- [POP-SNG](./user-stories.md#pop-sng-a-single-pop-song)
- [ALIAS](./user-stories.md#alias-support-different-spellings-of-a-name) (excluding typo tolerance)

## 3. Search model

How search behaves, in the terms a user would understand. Walkthroughs must be consistent with it; if one is not, revise the model or the story.

1. **Pills combine with AND.** Every result must match all pills.
2. **A result matches only if it is *entirely* about each pill.** An album appears for "The Beatles" because it is a Beatles album, not because it contains a Beatles track. A various-artists compilation with one Beatles track does not appear.
3. **"Entirely about" is decided by Kapellmeister's own credits, which are broader than MusicBrainz's.** A Chopin recital credits Chopin, even if MusicBrainz's album credit does not. A performance credits everyone who takes part in it, e.g. the soprano in Beethoven's 9th, even though she sings only in the last movement.
4. **The result type decides which kind of entity is listed** (performance, album, …). The same matching rule applies to each.
5. **Partial matches are reached explicitly via the *post-pivot*.** To find albums that merely *contain* matching performances, search performances, then pivot the result set to albums (not in MVP).
6. **Suggestions never lead to an empty result.** The suggestion list offers only entities consistent with the current pills.
7. **Recordings and products are never pills.** Recordings are only results; a box set is selected as its compilation album.

### Parking lot: credit derivation

The following open questions will be decided based on real data durch MVP or later iteration.

- **Upward (children → container):** a container is credited with what its children share. MVP: strict intersection plus the MB release-group credit ([D15](./decisions.md)). How tolerant is "share"? E.g. does a Chopin recital with one Liszt encore still credit Chopin?
- **Recordings → performance:** a performance's credits are the union of its recordings' credits (decided). Role mapping: [D13](./decisions.md). Needs heuristics to identify performers reliably, e.g. Domingo in a *Tannhäuser* recording.
- **Downward (container → children):** performance credits may inherit album credits "in some way". Limits needed: an album "Argerich and Friends" must not make Argerich soloist on tracks she does not play. Candidate: inherit only where the child has no credit in that role.
- **Children without a value** (applause tracks, spoken intros, missing dates): ignore them when deriving container properties, but require at least one child with a value. Deferred.
- **Partially owned albums:** not a feature.

## 4. Glossary of UI concepts

Terms are added and refined as walkthroughs need them. Each term is a control or display element, not a data-model entity.

**Search field** — The single text input. Typing shows the suggestion list. Picking a suggestion is optional: text not turned into a pill is a free-text term.

**Suggestion list** — Contextual popup in the search field, showing entities that match the typed text *and* are consistent with the current pills (picking one never yields an empty result). Each suggestion shows name and entity type.

**Pill** — A constraint in the selection state, shown inside the search field. Created by picking a suggestion; removable with ×.

**Result type** — Which kind of entity the result list shows (multiple choice): *performance*, *album*, *work*. Default: all.

**Result-type switch** — Control to change the result type. Visible near the result list.

**Result list** — The flat list of results for the current pills and result type. Updates live as pills change. Sortable.

**Result row** — One entry in the result list. Its layout depends on the result type:
- *performance row*: work title, key performers (soloist / conductor / ensemble), year, total length, owned-on badge.
- *album row*: title, credited artist, year, owned-via badge if applicable.

**Row expander** — Expands a result row in place to show its tracks (for a performance: the movement recordings) and further metadata.

**Owned-on badge** — On a performance row: the album(s) the performance is owned on. One performance owned on several albums still yields one row.

**Owned-via badge** — On an album row: shown when the album is owned only as part of a box set; names the box set.

## 5. Walkthroughs

Notation: *italics* name glossary concepts; `code` is typed text.

### WP-ALL: All performances of a work

1. User select *performance* as *result type* through the *result-type switch*.
2. User types `rachma` into the *search field*
3. *Suggestion list* shows *Sergei Rachmaninow — artist* (display name for user languages `de, en`; see *Names* below). (Possibly further entries, depending on the collection.)
4. User picks it. A *pill* "Sergei Rachmaninow" appears; the text is cleared.
   - The *result list* now shows all performances credited to Rachmaninov.
5. User types `concerto`. *Suggestion list* shows only works consistent with the pill, e.g. *Piano Concerto No. 3 in D minor, Op. 30 — work*, *Piano Concerto No. 2 …*.
6. User picks No. 3. A second *pill* appears.
7. *Result list* shows performances (result type *performance*), one *performance row* each:
   - Argerich / Chailly / Deutsches Symphonie-Orchester Berlin — 1982 — 40:38 — *owned-on badge*: 2 albums
   - Gilels / Kondrashin / State Academic Symphony Orchestra of Russia … — 1949 — … — *owned-on badge*: 1 album
   - (Orchestra names are the artist's global display name, not the historical name at recording time; see *Names*.)
8. User clicks the *row expander* on the Argerich row: the three movement recordings appear, plus the two albums with track positions.
9. User triggers the *play action* (stub) on the row.

Decisions surfaced:
- Which performers a performance row shows when roles differ (concerto vs. solo piano vs. opera).
- Which album is played from when the performance is owned on several.

REPL equivalent: `rachma` → numbered candidates → `pick 1` → `concerto` → `pick 1` → result list reprinted → `expand 1` → `play 1`.

### POP-ALB: A plain pop album

0. User selects *album* as result type through the *result type switch*
1. User types `beat` into the *search field*.
2. *Suggestion list* shows *The Beatles — artist*.
3. User picks it. A *pill* "The Beatles" appears.
4. *Result list* shows albums (result type *album*), one *album row* each: *Abbey Road* — The Beatles — 1969, and every other owned Beatles album, each once.
   - No performance rows for the individual songs, and no visible distinction between album and owned product.
5. User clicks the *row expander* on *Abbey Road*: the track list appears, like in any music player.
6. User triggers the *play action* on the row.

Decisions surfaced:
- A various-artists compilation with one Beatles track does not appear (see [search model](#3-search-model), rule 2). It is reachable via the *post-pivot*: Beatles performances → albums.

### ALIAS: Different spellings of a name

1. User types `tschaikowski`, `tchaikovsky` or `чайковский` into the *search field*. Each time the *suggestion list* shows *Pjotr Iljitsch Tschaikowski — artist* (the display name for `de, en`).
2. User types `wislocki`. *Suggestion list* shows *Stanisław Wisłocki — artist*. Case and diacritics never matter, in either direction (`wisłocki`, `FRÉDÉRIC`).
3. User types `klavierkonzert e-moll` or `piano concerto e minor`. Both show Chopin's *Klavierkonzert Nr. 1 e-Moll, op. 11 — work*. Every typed word must start a word of the same name, in any order.

Decisions surfaced:
- Mid-word fragments (`maninov`) do not match; typos are not tolerated (out of MVP).

### Names

An artist (or work) has one global display name: its primary alias for the first of the user's configured languages that has one (e.g. `de, en`), else the MusicBrainz name. All names Kapellmeister knows for an entity are equivalent for search and filtering; nothing is time-dependent. Choosing a historically correct name (e.g. *RSO Berlin* for a 1982 recording) is a later, display-only refinement.

### Remaining walkthroughs

- WP-ONE — **TODO**
- WP-ARTIST — **TODO**
- WORKS-COMPOSER — **TODO**
- BOX-ALBUM — **TODO**
- POP-SNG — **TODO**
