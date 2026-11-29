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
- [WP-ALL-FREE](./user-stories.md#wp-all-free-all-performances-of-a-work-free-text)
- [WP-ONE](./user-stories.md#wp-one-one-specific-performance-of-a-work)
- [WP-ARTIST](./user-stories.md#wp-artist-all-performances-of-a-given-performer--composer-combination)
- [WORKS-COMPOSER](./user-stories.md#works-composer-all-works-of-a-composer-that-i-own-performances-of)
- [BOX-ALBUM](./user-stories.md#box-album-an-album-i-own-only-through-a-box-set) (excluding Discogs ingestion)
- [POP-ALB](./user-stories.md#pop-alb-a-plain-pop-album)
- [POP-SNG](./user-stories.md#pop-sng-a-single-pop-song)
- [ALIAS](./user-stories.md#alias-support-different-spellings-of-a-name) (excluding typo tolerance)

## 3. Search model

How search behaves, in the terms a user would understand. Walkthroughs must be consistent with it; if one is not, revise the model or the story.

1. **Pills and free-text words combine with AND.** Every result must match all pills and all free-text words.
2. **A result matches only if it is *entirely* about each pill.** An album appears for "The Beatles" because it is a Beatles album, not because it contains a Beatles track. A various-artists compilation with one Beatles track does not appear.
3. **"Entirely about" is decided by Kapellmeister's own credits, which are broader than MusicBrainz's.** A Chopin recital credits Chopin, even if MusicBrainz's album credit does not. A performance credits everyone who takes part in it, e.g. the soprano in Beethoven's 9th, even though she sings only in the last movement.
4. **The result type decides which kind of entity is listed** (performance, album, …). The same matching rule applies to each.
5. **Partial matches are reached explicitly via the *post-pivot*.** To find albums that merely *contain* matching performances, search performances, then pivot the result set to albums (not in MVP).
6. **Suggestions never lead to an empty result.** The suggestion list offers only entities consistent with the current pills and free-text words.
7. **Recordings and products are never pills.** Recordings are only results; a box set is selected as its compilation album.
8. **A free-text word is a pill for *any* matching entity.** A result matches the word if it is entirely about (rule 2) some entity with a name containing a word that starts with it, or if the result's own name does. Names are all names of the entity (aliases, credited-as; see *Names*), not just the displayed one. Names of an entity's parts do not count (a concerto performance does not match `finale`), nor do titles of the albums a performance is owned on. A word of digits only must match a whole word (`3` matches "No. 3", not "Op. 30").

### Parking lot: credit derivation

The following open questions will be decided based on real data durch MVP or later iteration.

- **Upward (children → container):** a container is credited with what its children share. MVP: strict intersection plus the MB release-group credit ([D15](./decisions.md)). How tolerant is "share"? E.g. does a Chopin recital with one Liszt encore still credit Chopin?
- **Recordings → performance:** a performance's credits are the union of its recordings' credits (decided). Role mapping: [D13](./decisions.md). Main vs. side performers: the recording's artist credit decides; band members are folded into their credited group ([D32](./decisions.md)). Still open: e.g. Domingo in a *Tannhäuser* recording, if not credited.
- **Downward (container → children):** performance credits may inherit album credits "in some way". Limits needed: an album "Argerich and Friends" must not make Argerich soloist on tracks she does not play. Candidate: inherit only where the child has no credit in that role.
- **Children without a value** (applause tracks, spoken intros, missing dates): ignore them when deriving container properties, but require at least one child with a value. Deferred.
- **Partially owned albums:** not a feature.
- **Subsumption:** should a performance get its own row when an album in the same results consists entirely of matching performances? Deferred ([D32](./decisions.md)).

## 4. Glossary of UI concepts

Terms are added and refined as walkthroughs need them. Each term is a control or display element, not a data-model entity.

**Search field** — The single text input. Typing shows the suggestion list. Picking a suggestion is optional: words not turned into a pill are *free-text words* (search model, rule 8), and the result list updates as they are typed.

**Suggestion list** — Contextual popup in the search field that completes the word being typed. It shows entities with a name matching the last word, or the last few words together (longer matches first), that are consistent with the current pills and the other free-text words (picking one never yields an empty result). Picking one replaces exactly the words it matched with a pill; earlier words stay free text. Each suggestion shows name and entity type; a work also its composer, unless that is a pill. Opens only after a short typing pause (about 250 ms), so fast typing is not interrupted by popups.

**Pill** — A constraint in the selection state, shown inside the search field. Created by picking a suggestion; removable with ×.

**Result type** — Which kind of entity the result list shows (multiple choice): *performance*, *album*, *work*. Default: all.

**Result-type switch** — Control to change the result type. Visible near the result list.

**Result list** — The flat list of results for the current pills, free-text words and result type. Updates live as they change. With several result types, rows are ordered by type: works, then performances, then albums. Sortable within a type.

**Result row** — One entry in the result list. Its layout depends on the result type:
- *performance row*: composer and work title, main performers in artist-credit order, side performers at most as a count "+N" ([D32](./decisions.md)), year, total length, owned-on badge.
- *album row*: title, credited artist, year, owned-via badge if applicable.
- *work row*: title, composer.

Rows do not repeat artists that are pills: under an Argerich pill, her rows show only conductor and orchestra. How many names fit is up to the client (screen size, configuration).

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

### WP-ALL-FREE: All performances of a work, free text

1. As WP-ALL steps 1–4: *result type* *performance*, *pill* "Sergei Rachmaninow".
2. User types `concerto`. The *suggestion list* offers Rachmaninov's concertos (No. 2, No. 3); the user ignores it.
   - `concerto` is a free-text word: the *result list* shows the performances of PC2 and PC3. Richter's Preludes do not appear, although the album they are owned on is titled "Piano Concerto no. 2 / 6 Préludes" (album titles do not count for performances, rule 8).
3. User types ` 3`, the search field reads `concerto 3`. The suggestion list offers PC3 (matched by both words or by `3` alone); the user ignores it again.
4. *Result list* shows the same two *performance rows* as WP-ALL step 7 (Argerich 1982, Gilels 1949), and nothing else:
   - Both match `concerto` through the work's English name, although the rows display the German one (all names count).
   - `3` matches "No. 3" but not "Op. 30" or PC2's "op. 18"; digit words match whole words only.
   - No rows for individual movements: results are performances of the whole concerto, and `concerto` and `3` match the concerto itself.

Decisions surfaced:
- Free-text words are matched against names, not against the displayed row text: displayed names are one language only (D8), and albums a performance is owned on are not what it is about.
- Names of parts do not match: `concerto finale` finds nothing, although movement III of the Rach 3 is titled "Finale".

REPL equivalent: `rachma` → `pick 1` → `concerto 3` (text without `pick` stays free text) → result list.

### WP-ONE: One specific performance of a work

1. With no pills and the default *result type* (all), user types `rach 3 arge`, without pausing for the *suggestion list*.
2. *Result list* shows:
   - one *performance row*: *Konzert für Klavier und Orchester Nr. 3 D-Moll, Op. 30* — Argerich / Chailly / Deutsches Symphonie-Orchester Berlin — 1982. Each word matches a different entity it is about: `rach` the composer, `3` the work, `arge` the soloist.
   - after it (performances before albums, see *Result list*), the *album row* *Rachmaninoff 3 / Tchaikovsky 1*: an album that is entirely about Rachmaninov and Argerich, whose title has a "3".
   - No other performances: not Gilels's Rach 3 (no `arge`), not Argerich's Prokofiev Piano Concerto No. 3 or Tchaikovsky's Op. 23 (no `rach`; `3` does not match "23"). No work rows: a work is not about its performers.
3. Had the user paused after `arge`, the *suggestion list* would have offered *Martha Argerich — artist*. Picking her replaces `arge` with a pill and leaves `rach 3` as free text, with the same result list.
4. User triggers the *play action* on the performance row.

Decisions surfaced:
- Every word may match through a different entity; within one entity's name, words are not required to be adjacent or ordered.
- The album row is a correct result, not noise: users looking for one performance and getting its album too lose nothing.

REPL equivalent: `rach 3 arge` → result list → `play 1`.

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
3. User types `klavierkonzert e-moll` or `piano concerto e minor`. Both show Chopin's *Klavierkonzert Nr. 1 e-Moll, op. 11 — work*. Every typed word must start a word of the same name, in any order (here all typed words together match the name; see *Suggestion list*).

Decisions surfaced:
- Mid-word fragments (`maninov`) do not match; typos are not tolerated (out of MVP).

### Names

An artist (or work) has one global display name: its primary alias for the first of the user's configured languages that has one (e.g. `de, en`), else the MusicBrainz name. All names Kapellmeister knows for an entity are equivalent for search and filtering; nothing is time-dependent. Choosing a historically correct name (e.g. *RSO Berlin* for a 1982 recording) is a later, display-only refinement.

### Remaining walkthroughs

- WP-ARTIST — **TODO**
- WORKS-COMPOSER — **TODO**
- BOX-ALBUM — **TODO**
- POP-SNG — **TODO**
