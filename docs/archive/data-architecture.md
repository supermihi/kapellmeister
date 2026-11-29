> **Archived (2026-11-29).** Background only, partly outdated. Where it differs from [mvp.md](../mvp.md) or [decisions.md](../decisions.md), those win.

# Kapellmeister — Data Architecture (v1 draft)

**outdated**


Status: draft, decided by interview on 2026-08-11. Assumes the entity/
relationship scope in `entity-relationship-model.md` and powers the
selection-state engine described in `browsing-model.md`.

## Scope of v1

Collection management + search only. **No playback.** The deliverable of a
search/browse session is a list of selected Track and/or Recording IDs —
handing those off to something that actually plays audio is a separate,
later component.

## Data source access: cost is a non-issue

*Revised 2026-11-08*: MB is the primary source, complemented by Discogs
(API, or a local copy of its monthly dumps) and AcoustID, see
`data-model.md`. The assumption below applies to all of them; for Discogs
it holds only with a local dump, since the API is rate-limited (25 req/min
unauthenticated).

v1 assumes MB lookups are effectively free and instant — either a local MB
mirror, or the public API with an unrate-limited premium key; architecture
doesn't care which. This removes any need for request batching, backoff, or
async queuing when talking to MB. It does **not** remove the need for our
own local subset store (see below) — that's motivated by curation quality
and query shape, not by avoiding round-trips.

## Client/server topology

Single machine, single user for v1 — no auth, no remote access, no
multi-device sync. v1 may run as a **single process**. What matters is a
clean internal boundary, not physical process separation:

- A **core engine** (ingestion, the selection-state query engine, and the
  data stores below) is a plain library with no transport opinions.
- The v0 **CLI** is a thin adapter over the core engine, calling it
  in-process.
- A future **HTTP API** is another thin adapter over the same core engine —
  whether it runs in the same process as the CLI or a separate one is a
  deployment detail, decided later without touching the core.

## Collection membership: Track ID, not path

The user-provided input that defines "what's in the collection" is a list
of **MusicBrainz Track IDs** — not Recording IDs, and not file paths.
Track ID was chosen over Recording ID because it disambiguates both things
we need simultaneously without needing a file path at all:

- Track → Recording gives the piece/performance identity.
- Track's ancestry (its Product, i.e. MB release) gives the exact product
  the copy came from — needed for browsing products and for deriving
  which albums a box set contains.

Mapping a Track ID to a playable location (local file path today; remote
path, streaming URI, etc. later) is a fully separate, deferred component,
out of scope for v1 since there's no player yet.

## Data separation: user data vs. derived data

- **User data** (source of truth, never rederived, must be backed up):
  - The Track-ID collection membership list.
  - Relevance include/exclude decisions (see `entity-relationship-model.md`
    — instance-level relevance filtering).
- **Auxiliary data** (not personal, versioned, shareable across users):
  small, evidence-backed records for facts no public source states, e.g.
  box set contents Discogs can't resolve. Kept minimal; see
  `data-model.md`.
- **Derived data** (fully rebuildable from user data + auxiliary data +
  public sources, at any time):
  - Everything in the Lookup store below — populated by ingestion's graph
    walk from the collection's Track IDs.
  - Everything in the Search index below — itself derived *from Lookup*,
    not from MB or user data directly (second-order derivation).

## Two storage interfaces: Lookup and Search

The core engine depends on two clean interfaces, each independently
swappable later without touching application code or each other:

### Lookup

Entity/edge storage and retrieval by ID and one-hop relation traversal
(e.g. "get this Work," "get Recordings related to this Work via
`performance`"). This is ingestion's write target, and the store that user
data ultimately gets joined against.

v1 implementation: SQLite. *Revised 2026-11-08*: the schema is **strict
rather than generic**: entity tables, structural relationship tables, and
credit tables per grain (work, performance, album) with a closed role
enum, as described in `data-model.md`. Uniform query-building for the
selection-state engine, the original motivation for a generic typed-edge
table, comes instead from the derived **query bridge**: one row per
performance linking work root, albums, products and credits, so every
filter combination is one join plus a group-by.

### Search

Given the current selection state (+ optional free text), returns
candidate entities per type (powers contextual autocomplete) and matching
Works/Releases/Recordings (the live result list) — see
`browsing-model.md`.

v1 implementation: also SQLite, same physical file as Lookup, but a
logically separate module behind its own interface — FTS5 virtual tables +
facet queries. Physical co-location is a v1 convenience, not a design
commitment; the interface boundary is what makes Lookup and Search
independently replaceable later (e.g. swapping in a dedicated search
engine, or a graph engine for Lookup, without touching the other).

**Build order**: ingestion writes only to Lookup. A separate (re)index step
reads Lookup and rebuilds Search — run at the end of ingestion, or on
demand. This keeps Search strictly derived and freely rebuildable, and
additionally allows iterating on search schema/logic by manually rebuilding
the Search index without re-running ingestion against MB at all.

## Open items not yet decided

- Resync mechanics: trigger (manual command vs. scheduled), and whether a
  resync fully re-walks the graph or does something incremental. Deferred
  to ingestion component design, along with the instance-level relevance
  declaration UX (see `entity-relationship-model.md`).
- Where auxiliary records live (repo, shared file) and how suggested
  records get confirmed.
- Broader tech stack (language, frameworks) — deferred, as originally
  scoped; SQLite is the one storage decision settled so far, as part of
  architecture rather than stack choice.
