> **Archived (2026-11-29).** Background only, partly outdated. Where it differs from [mvp.md](../mvp.md) or [decisions.md](../decisions.md), those win.

# Kapellmeister data model

This document describes the shape and semantics of Kapellmeister's core collection data, and how that data is
generated from which data sources.

## Design principles

- **MusicBrainz is the primary _source_, not the primary _schema_.** MusicBrainz (MB) organizes its data around
  the release, the product you buy. Its only musical entities are works and recordings, and many musically
  meaningful units (a performance of a symphony, an album inside a box set) exist there only implicitly, if at
  all. Kapellmeister has its own model built around the music, which it projects deterministically from MB and
  a few other sources.
- **Strict and opinionated rather than general.** A small, closed set of entity types and credit roles. This
  gives up some of MB's generality in exchange for more expressive querying and exploration. Anything outside
  the model stays reachable through MB ids for detail views.
- **Minimal explicit data beyond personal data.** Wherever possible, data is derived from public sources.
  Where public sources lack a fact (see [box sets](../case-study-box-sets.md)), Kapellmeister stores a small,
  explicit, evidence-backed [auxiliary record](#auxiliary-data), never an ad-hoc local override.

MB was chosen as the backbone because it is the only open database that gives recordings and works their own
identity. Discogs has neither entity, and Wikidata has almost no tracklists. MB is also CC0, can be mirrored
locally, and is what Picard/AcoustID map audio files to.

## Data sources

The collection is a deterministic projection of the following sources.

| source            | type                     | personal | trusted for                                                |
| ----------------- | ------------------------ | -------- | ---------------------------------------------------------- |
| tracks            | list of MB track ids     | yes      | what the collection consists of                            |
| inclusion rules   | tbd                      | yes      | which entities/relationships are relevant                  |
| MusicBrainz       | local mirror             | no       | backbone: identity, entities, relationships                |
| Discogs           | API / monthly dump       | no       | box set contents: album spans and original catalog numbers |
| AcoustID          | fingerprints of own files | no      | recording identity where MB has duplicate/stub recordings  |
| auxiliary records | versioned file           | no       | facts that no public source states                         |

Each source is trusted only for the fields listed. This keeps the projection deterministic and makes conflicts
between sources visible instead of silently resolved.

### The user's tracks

The single source of information that determines what actually _comprises_ a Kapellmeister collection is a list
of MusicBrainz track IDs. In practice, that list is the result of [ingesting](../ingestion.md) a collection of
audio files.

Open decision: most likely, Kapellmeister won't support partial products, so the practical granularity of
"what is in the collection" might turn out to be a _product_ (MB release). This doesn't prevent you from adding
only a subset of a product's tracks: the missing tracks will simply not point to actual local audio files.

### User-provided inclusion / exclusion rules

Importing _all_ available MB data about a given track can be overwhelming and pollute the collection with
irrelevant entities and relationships. User-defined rules decide which kinds of data are included (details to
be specified).

### Possible extension: user-provided data

Personal recordings, "playlists", and similar items can be an important part of a collection. The data model
does not require every track to exist in MB, but implementing another source for them is not a priority.

## Two layers: musical and physical

| Layer    | Entities                                 | Answers                       |
| -------- | ---------------------------------------- | ----------------------------- |
| musical  | Work, Performance, Album, Recording      | what music is this?           |
| physical | Product, Track                           | what do I own, in which form? |

**Ownership** connects the layers: you own a recording if any product you own has a track of it. You own an
album or performance if you own its recordings, through _any_ product. As a result, a musical entity is the same
entity whatever packaging it came in: _Kind of Blue_ is one album, whether you own the standalone CD, a box set
containing it, or both ("2 copies").

**Products are hidden unless they matter.** Browsing always works on albums. A product's details (edition, year,
label, disc layout) are shown inside the album view. A product only surfaces on its own when an album is owned
in several editions ("2 copies"), or when your copy differs from the album's canonical edition (bonus tracks).
In the common case (one owned edition of one album, typical for pop/rock) the product/album split is not visible
at all. Box sets need no exception: a box is browsed as its compilation album, which contains other albums.

Discs (MB media) are not part of the hierarchy. They are packaging metadata on the track: a performance
may span two discs, and a box disc may hold two albums, so neither is bounded by a disc.

## Entities

| Entity      | Layer    | Based on (MB)        | Included in collection if                                      |
| ----------- | -------- | -------------------- | -------------------------------------------------------------- |
| track       | physical | track (+ medium)     | explicit                                                       |
| product     | physical | release              | at least one track included                                    |
| recording   | musical  | recording            | linked by a track                                              |
| album       | musical  | release group        | a product of it is owned, or it is contained in an owned album |
| performance | musical  | — (derived)          | at least one of its recordings is owned                        |
| work        | musical  | work                 | an owned recording performs it, or it is parent of such a work |
| artist      | —        | artist               | credited by an included entity                                 |

Supporting entities: **Series** (catalogues like BWV, Köchel, Op.; the number sits on the work–series link) and
**Instrument** (attribute of performer credits).

### Track

A copy of a recording inside a product.

- `id` (MB track id)
- `product` (references `Product`)
- `recording` (references `Recording`)
- `disc` (int): MB medium position
- `position` (int): position on that disc. `(disc, position)` is the total order within the product.
- `disc_title` (optional string): MB medium name, e.g. _Bonus Disc_, or the album names on a box set disc
- `length` (timespan)

Name and artist credit are taken from the recording. Non-audio media (DVD, Blu-ray) are out of scope and not
ingested.

### Product

What you own and can browse as a whole. One MB release.

- `id` (MB release id)
- `name`, `artist_credit` (verbatim string), `date`, `barcode`
- `album` (references `Album`): every MB release belongs to exactly one release group, so every product is a copy
  of exactly one album. A box set's own album is typically of type _compilation_.

### Album

The editorial unit, like _Kind of Blue_. One MB release group.

- `id` (MB release group id)
- `name`, `original_date` (1959, not the date of the box set reissue)
- `primary_type`, `secondary_types` (album, compilation, live, …)
- credits: `credited` (see [credits](#credits-and-roles))

**Containment** (album ⊇ album) is a derived relationship: _An Easy Introduction to Jazz_ ⊇ _Kind of Blue_,
_DG 111_ ⊇ dozens of original LPs. A box set is therefore just an album that contains other albums. You can browse it
as a whole, and expand it into its contents. MB does not record containment. It comes from Discogs plus
auxiliary records (see [derived data](#album-containment)).

**Editions.** MB release groups have no tracklist of their own; each edition (release) has one, sharing
recordings where the audio is identical. So containment and ownership are checked per edition and then lifted to
the album: a product contains an album if it covers some edition of it. Recordings outside that edition (bonus
tracks) show up as extras on your copy.

### Recording

Same semantics as an [MB recording](https://musicbrainz.org/doc/Recording): the audio unit that albums and
performances are made of.

- `id` (MB recording id)
- `name`
- `artist_credit` (verbatim string; the credited artists become `credited` credits)

MB sometimes has several stub recordings for the same audio (observed in box sets). Where AcoustID shows two
recordings to be the same audio, the derivation treats them as one.

### Performance

A first-class entity, at least for classical music: e.g. Argerich/Abbado's Prokofiev 3, made up of three
movement recordings. MB has no such entity: four movement recordings of one performance are indistinguishable
from four unrelated ones.

- `id` (derived, stable): from the ordered recording set, so one performance is the same entity across all
  editions and products that contain it
- `work`: the topmost ancestor work the recordings map into
- `recordings` (ordered)
- `coverage`: fraction of the work's leaf parts touched. Keeps a single aria on a recital disc from posing as a
  performance of the whole opera.
- `complete`: coverage = 1. Means "all parts represented", not "nothing missing": `partial` recordings tell us
  which parts are touched, never whether they tile.
- credits: soloist, conductor, ensemble, …

Performances are the grain at which work and product meet: each links one work (root) and appears on one or more
products. This makes both main views (by work, by album/product) a plain group-by. A pop album track
is a performance of a work, or of no work at all.

Detection is a derivation heuristic; see [derived data](#performance-detection).

### Work

See [MB Work](https://musicbrainz.org/doc/Work).

- `id` (MB work id)
- `name` (localized)
- credits: composer, arranger, lyricist, librettist

Composer credits are inherited down the part-of hierarchy, because MB often credits only the parent work or only
the movements.

**Deferred**: work types (use case: "list all piano concertos"; MB data is very incomplete), work attributes
(key, etc.).

### Artist

An identity record and nothing more. It only exists so that "Barenboim the pianist" and "Barenboim the
conductor" are the same person. Queries and browsing work on _credits_ (artist + role), not on artists.

- `id` (MB artist id)
- `name`, `sort_name` (localized)

## Credits and roles

A credit is `(artist, role, target, instrument?)`. Role is a **closed enum owned by Kapellmeister**, mapped from MB
by normalization rules in the derivation. Each role lives at the grain where it is a fact:

| Role        | Grain                    | MB source / normalization                                             |
| ----------- | ------------------------ | --------------------------------------------------------------------- |
| `composer`  | work                     | `composer`, inherited through the part-of hierarchy                   |
| `arranger`  | work or performance      | `arranger`, `orchestrator`                                            |
| `lyricist`  | work                     | `lyricist`, `librettist`                                              |
| `soloist`   | performance              | `instrument` / `vocal` with `solo`, plus heuristics (see below)       |
| `conductor` | performance              | `conductor`                                                           |
| `ensemble`  | performance              | `orchestra`, choirs, group-type performers                            |
| `credited`  | album, product, recording | artist credit (not a relationship in MB)                              |
| `other`     | performance              | remaining performer types; detail views only, not queryable roles     |

Notes:

- Role and instrument are **orthogonal**: "Argerich plays solo piano" is role `soloist` + instrument `piano`, not
  a role of its own. The instrument (or voice type, from the vocal tree) applies mainly to `soloist` and `other`.
  Queries can filter on role, instrument, or both, including rollups via the instrument hierarchy ("any keyboard
  soloist").
- `credited` is about **attribution** (whose name is on the spine), unlike the other roles, which describe a
  **contribution**. For pop the two coincide; for classical, artist credits are messy. A derived **`headline`**
  credit (prefer soloist, then conductor, then ensemble, then the raw credit) is used for display and sorting.
- The MB `solo` attribute is set unreliably, so `soloist` needs inference in some cases, e.g. a single
  instrumentalist on a concerto.
- Credits are stored per grain (work credits, performance credits, album credits) in strict tables with an enum
  check, not as a generic edge table. The derived [query bridge](#query-bridge) gives the query engine one
  uniform join path across grains.
- The role set should be validated against the [user stories](#open-items) before it is frozen.

## Structural relationships

- **work → work** (`part_of`, ordered by position): the part hierarchy is a main structural feature of the work
  collection.
- **work → work** (`arrangement_of`): e.g. Liszt's piano transcription of a Beethoven symphony. In scope, but
  skipped in v0.
- **recording → work** (MB `performance`): many-to-many in _both_ directions. Per the classical style guide:
  - a recording containing several works links to all of them
  - a recording containing only part of a work carries the `partial` attribute
  - a work spread over several tracks remains one work, with all those recordings linked to it
  - a multi-part work presented as a single recording may be linked to the container work instead of its parts
- **work → series** (with catalogue number)
- **product → album**: from MB release → release group
- **album ⊇ album**: derived containment, see below

MB relationship structures intentionally skipped: `link` (interned bundle of type, dates and attributes), dates
(begin/end/ended; no planned query needs them), and the `link_*_attribute_type` editor validation tables.

## Derived data

Rebuilt from scratch on every load, referenced by nothing else. Heuristics live here and nowhere else.

### Work closure

Transitive closure of the part-of hierarchy (ancestor, descendant; each work included as its own descendant), so
that subtree queries ("products with recordings of Beethoven 9") are a join instead of a recursive query. Also
used for inheriting composer credits.

### Performance detection

Groups the owned recordings into performances. Heuristics, to be decided deliberately:

- runs are detected in product order `(disc, position)`, across disc boundaries
- split runs on discontinuity and on a change of the primary performer credit (several performances of one
  work in a box set)
- performance identity comes from the recording set, so editions and box sets collapse into one performance;
  AcoustID-unified recordings count as the same recording

### Album containment

Which spans of a product belong to which contained album. Resolved from public data first, then from auxiliary
records:

1. MB release → Discogs release, via MB's Discogs URL relationship (barcode as fallback)
2. Discogs tracklist `heading` entries delimit album spans and usually name the original catalog number
3. catalog number (+ label) → MB release group, via MB `release_label`
4. recording overlap and AcoustID matches as supporting evidence, never as the sole basis
5. auxiliary records fill whatever the above cannot resolve

The Discogs headings are free text following an editor convention, not a schema, so parsing can fail. Those
cases are left to auxiliary records.

### Ownership

Owned recordings, and from them the albums and performances you own, with copy counts and the products they
were obtained through ("owned via: _An Easy Introduction to Jazz_, disc 2").

### Headline credit

See [credits](#credits-and-roles).

### Query bridge

The associative query engine (see [browsing model](./browsing-model.md)) filters across grains: "Prokofiev works
_with Argerich_" filters on a performance credit and returns works. Nobody queries for this table directly. It
materializes one row per performance with the ids of everything it connects (work root, album(s), product(s),
credits), so that any filter combination is a single join followed by a group-by on the requested result
entity, as with a fact table in a star schema.

## Auxiliary data

Non-personal facts that no public source states, e.g. "box tracks 2-1..2-9 are _Kind of Blue_" when Discogs
headings can't be parsed. They are kept minimal and explicit:

```yaml
- release: 8ca730e0-d658-461a-9557-938a8d0b6e6c
  tracks: 2-1..2-9
  album: <MB release group id>
  evidence: [discogs:10788158 heading "Columbia CS 8163", catno → MB release_label, acoustid 2/3 match]
  status: suggested | confirmed
```

- Not personal: they can live in a shared, versioned file or repository rather than in the user's data.
- Each record carries its evidence and status. Records can be **suggested** by tooling, possibly an LLM with
  access to MB and Discogs, and are **confirmed** by a human.
- A record that public data has since made redundant (e.g. MB merged the stub recordings) can be detected and
  dropped.
- Where the fix belongs upstream (wrong or missing MB data), contributing it to MB is preferred.

## Vocabularies

Imported from MB as static lookup data.

### Relationship types

From `link_type`. Hierarchical (`parent`), but without a `root` column. Used only by the normalization rules that
map MB relationships to Kapellmeister roles; not exposed to queries.

Skipped: `link_phrase`, `reverse_link_phrase`, `long_link_phrase` (the UI provides its own labels),
`entity_type0`/`entity_type1`, cardinality and deprecation flags.

### Attribute types

From `link_attribute_type`, **including the hierarchy** (`parent`, `root`): the tree exists only here, since
MB's `instrument` entity table has no parent/child structure. Two trees matter (instruments, vocals); the rest
are flat (`solo`, `guest`, `additional`, `live`, `partial`, `number`, …).

Stored with a materialized path, so that rollups at any level ("any keyboard instrument") are a containment test
rather than a recursive query.

## Open items

- **User stories first** (started in [user-stories.md](../user-stories.md)): 20–30 concrete queries against the real collection, each with the expected answer and
  the entities/roles involved, checked against the MB mirror. Include awkward cases: conductor who is also the
  soloist, a Liszt transcription of a Beethoven symphony, a jazz trio playing Bach, "feat." credits, an opera
  recital disc, a box set with several performances of one work, a singer-songwriter. These stories decide the
  final role set and which heuristics are unavoidable.
- Deferred: redefine Recording as a **canonical recording**, a cluster of MB recording ids judged to be the same
  audio (normally one; AcoustID merges stub duplicates). Recording would then be an internal identity key rather
  than a browsable entity; track keeps everything specific to one copy.
- Whether Performance also covers non-classical music, or whether album tracks there stay plain recordings.
- Coverage thresholds for album containment and performance completeness.
- Format and location of auxiliary records, and the suggestion/confirmation workflow.
- Whether a box set album additionally needs the _compilation_ type to be useful, or containment alone suffices.
- Discogs licensing details: check that the monthly dumps are CC0 and what the API terms allow.
