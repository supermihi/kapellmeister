> **Archived (2026-11-29).** Background only, partly outdated. Where it differs from [mvp.md](../mvp.md) or [decisions.md](../decisions.md), those win.

# Kapellmeister — Entity/Relationship Model (v1 draft)

> **Status (2026-11-08):** the entity shape, credit roles, and data sources are now defined in
> [data-model.md](./data-model.md), which takes precedence where the two differ. This document remains the
> reference for the ingestion design principle (graph walk, type- and instance-level filters). The tables
> below were updated to match, see the notes marked *revised*.


## Design principle: local DB is exactly the wanted subset, decided once, at ingestion time

The app's local database is not a cache or a mirror — it is deliberately a
**curated subset** of the MusicBrainz (MB) graph, containing only what's worth browsing.
Everything not in it is simply not pulled in; there is no intermediate
"cached for detail view but not indexed" state. If a detail view needs
something outside the subset (e.g. a label/catalog number), it queries a
MusicBrainz data source directly (local mirror or API — architecture
deferred) at that moment, same as looking anything else up on
musicbrainz.org. No separate local schema/cache is needed for that case, so
no tier for it either.

This means the **entire filtering/exclusion mechanism lives in one place:
the ingestion component**, and only runs when pulling data from MB, never
at browse/query time. Concretely, ingestion is a graph walk:

1. Start from every (path, track-id) tuple the user has — i.e. every
   Recording actually in the collection.
2. Walk outward through the MB relationship graph from each of those
   Recordings.
3. At each step, only follow/pull in entities and relationships that pass
   two filters:
   - **Type-level**: is this kind of entity/relationship in scope at all?
     Decided once, statically, in this document (the Entities/Relationships
     tables below). E.g. Label relationships are never followed.
   - **Instance-level**: is this *specific* entity/relationship instance
     relevant, given it's of an in-scope type? Decided by the user, stored
     explicitly as local data separate from anything MB reports, and must
     survive resyncs (a resync re-walks the graph but respects prior
     relevance decisions rather than re-admitting previously-excluded
     clutter). This is the mechanism needed for cases like "don't pull in
     every individually-credited orchestra member." Declaration UX
     (probably template/rule-based, e.g. a "pop album" vs. "favorite
     classical piece" template) and default/tri-state handling for newly
     discovered instances are deferred to when the ingestion component
     itself is designed — but the fact that this data must be stored,
     locally, independent of MB, and consulted on every resync, is settled
     now.

Once ingestion has run, the local DB *is* the browsable set — no runtime
component ever needs to re-apply either filter, and nothing in the schema
needs to represent "included but not indexed."

## Entities

Entities below are marked **In scope** (walked/persisted by ingestion,
subject to the instance-level relevance filter too) or **Out of scope
(v1)** (never walked/persisted; a detail view wanting this data queries MB
directly instead).

| Entity | Scope | Notes |
|---|---|---|
| Release | In scope, as **Product** | *Revised*: the purchased item. Container: Product → Track → Recording. |
| Release Group | In scope, as **Album** | *Revised*: the editorial unit (e.g. *Kind of Blue*), one entity across editions and box sets. Box set contents are derived as album containment (see [case study](../case-study-box-sets.md)). |
| Medium | Folded into Track | *Revised*: disc number and title are packaging metadata on the track. Performances and albums cross disc boundaries. Non-audio media are out of scope. |
| Track | In scope | Structural, inherited from clsfy. |
| Performance | In scope, derived | *Revised*: new first-class entity, see data-model.md. |
| Recording | In scope | The central unit, and the seed of the graph walk (every Recording the user owns a track for). See Recording↔Work below for the v1 fix over clsfy. |
| Work | In scope | Includes self-referencing "part of" hierarchy (movement → symphony), inherited from clsfy. |
| Artist | In scope | Composers and performers. Instance-level relevance filtering matters most here (see design principle above) — e.g. individual orchestra members. |
| Label | Out of scope (v1) | Never persisted. *Revised*: catalog numbers are used *during derivation* to resolve box set contents (Discogs heading → MB `release_label` → release group). |
| Area / Place | Out of scope (v1) | Recording location not modeled in v1, despite being one of the original motivating "distinguish two recordings" criteria (orchestra/conductor/date/location). Revisit later. |
| Instrument | In scope, flat | MB's instrument attribute on a performer relationship always points to a controlled Instrument entity (~2000-entry MB hierarchy), never free text. v1 stores only the flat/leaf value (e.g. "violin") attached to a performer relationship — the parent hierarchy (Violin → String instrument → String section) is not walked, so no "browse by instrument family" view in v1. |
| Series | In scope, full entity | For catalogue/opus numbering (BWV, Köchel, Op., etc.). Modeled as its own entity with the ordering number carried on the Work↔Series relationship — matches MB's actual model, supports browsing a catalogue in order as a first-class view. Chosen over the simpler "flatten to a string on Work" alternative. |

## Relationships

| Relationship | Scope | Roles / notes | MB relationship-type GUID (from clsfy, unverified against current MB schema) |
|---|---|---|---|
| Album/Product ↔ Artist | In scope | Artist credit, as role `credited`. | — |
| Product → Track → Recording | In scope | *Revised*: structural container chain, without Medium. | — |
| Product → Album | In scope | MB release → release group. | — |
| Album ⊇ Album | In scope, derived | *Revised*: box set containment, from Discogs + auxiliary records. Not modeled in MB. | — |
| Work ↔ Work | In scope: "part of", "arrangement of" | Self-referencing, e.g. movement is part of a symphony. *Revised*: "arrangement of" is in scope but skipped in v0. Other MB work-work relation types (based-on, other-version) are **out of scope in v1**. | `parts` (backward) = `ca8d3642-ce5f-49f8-91f2-125d72524e6a` |
| Work ↔ Artist | In scope | Composer only. | `composer` (backward) |
| Recording ↔ Work | In scope | **Fixed vs. clsfy**: a Recording may link to multiple Works (e.g. medleys), and each link carries a `partial` flag (e.g. a recording of only the 2nd movement of a symphony). clsfy only kept the first linked work — known bug, fixed here. | `performance` = `a3005666-a872-32c3-ad06-98af558e99b0` |
| Performance ↔ Artist | In scope | *Revised*: MB performer relationships are normalized into the closed role set **soloist, conductor, ensemble** (plus `other` for detail views); see data-model.md. Originally: performer roles kept at clsfy's original granularity: **Conductor, Orchestra, Instrument(ist)** only — no soloist/ensemble-member distinction, no Chorus, chorus master, or concertmaster role in v1. Each Instrument-type relation carries a flat Instrument value (see above). This is the relationship type where instance-level relevance filtering matters most (e.g. excluding individual desk players while keeping the conductor/soloist). | `conductor` = `234670ce-5f22-4fd0-921b-ef1662695c5d`; `orchestra` = `3b6616c5-88ba-4341-b4ee-81ce1e6d7ebb`; `instrument` = `59054b12-01ac-43ee-a618-285fd397e461` |
| Work ↔ Series | In scope | Carries the ordering number (e.g. "1046" within the BWV series). New in v1, not present in clsfy. | not yet identified — look up in current MB relationship-type list |
| Recording/Work ↔ Artist (arranger, orchestrator, librettist, lyricist) | In scope | *Revised*: mapped to roles `arranger` and `lyricist`. | — |
| Recording ↔ Area/Place ("recorded at") | Out of scope (v1) | Falls out along with Area/Place being out of scope. This is how MB actually models recording location and date (as attributes on this relationship, not fields on Recording) — worth remembering if/when Area/Place is revisited. | — |

## Explicit non-goals carried over from clsfy's own choices

clsfy's `GetWorkAsync` deliberately ignored (rather than silently dropped)
several MB relation types when fetching a Work: `lyricist`, `parts`
(forward direction), `arrangement` (forward), `based on` (forward),
`medley` (backward), `other version`, `dedication`. Kapellmeister inherits
that same "known-and-intentionally-excluded, not simply unhandled" posture
for anything Out of scope above — the whitelist-and-throw-on-unrecognized-
relation pattern from clsfy is worth carrying forward structurally into the
ingestion component, not just as a list of decisions in this document.

## Open items not yet decided

- Alias/locale preference for display names (which language variant of a
  title/name to show when MB offers several) — clsfy had de/en preference
  logic; not revisited in this pass.
- Exact current MB relationship-type GUID for the Series↔Work numbered
  relationship.
- Instance-level relevance: declaration UX (likely template/rule-based) and
  default/tri-state handling for newly-discovered entities on
  import/resync. Deferred to ingestion component design; see "Design
  principle" above for what's already settled (that it must exist, be
  locally-owned, and survive resyncs).
- Inconsistency with data-model.md, not yet resolved: Instrument (flat
  here, hierarchical with materialized path there).
- Whether every Recording should be required to belong to a Release
  locally, including modeling **partial releases** (a Release known/
  persisted even though not all of its tracks are owned) — raised during
  browsing-model discussion (see `browsing-model.md`), explicitly deferred.
