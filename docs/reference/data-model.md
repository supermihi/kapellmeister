# Data model

Kapellmeister's model is a deterministic projection of owned releases and MusicBrainz, rebuilt from scratch (D3). MusicBrainz is the source, not the schema. Tables: `crates/kapellmeister/src/schema.sql`; derivation: `project.rs`.

## Entities

| Entity | Is |
|---|---|
| artist | an MB artist |
| work | an MB work; works form a hierarchy through `parts` links |
| album | an MB release group of an owned release (D10) |
| release (*product*) | an owned MB release, always owned as a whole (D4) |
| track, recording | as in MB |
| performance | derived: the recordings that together perform one work |

Two owned editions of one album are one album. Its name, artist credit and year are the release group's; its tracklist is that of the earliest owned release. A box set is an album like any other.

## Works

The *work closure* contains all ancestors-or-self over all `parts` links. A work's *root* climbs `parts`, except `part of collection` (D11): a movement's root is the concerto, a single prélude's root is "10 Preludes, Op. 23". Composers and lyricists are inherited down `parts`.

A part's *relative name* is its display name without a leading name of the ancestor ("I. Allegro ma non tanto" under the concerto); intermediate levels stay (D21).

## Performances

Every recording belongs to exactly one performance (D14). Detection (D12) walks each owned release in (disc, position) order. A track continues the current run iff

- its recording has exactly one root work, the same as the previous track's, and
- it has the same *key performers*: conductors and ensembles, or all performers if there are none (before any distinction of main and side), and
- none of its works occurred earlier in the run, except on the previous track (one movement split over several tracks).

Runs that share a recording are merged, so a performance owned on several albums is one. A recording with no work, or with several roots (a medley), is a performance of its own without a work.

Identity is a hash of the sorted recording MBIDs. Year is the earliest date of a performance relationship, length the sum of the recordings'.

An excerpt is a performance of the root work and is titled as such.

## Credits

One table for works, performances and albums with a closed set of roles (D13):

| Role | From |
|---|---|
| `composer` | work: composer, writer |
| `lyricist` | work: lyricist, librettist |
| `conductor` | recording: conductor |
| `ensemble` | recording: performing orchestra; instrument, vocal or performer on a group, orchestra or choir |
| `soloist` | recording: instrument, vocal or performer on a person, if the performance has a main conductor or ensemble |
| `performer` | the same, if it has none |
| `side` | a performer who is not *main* |
| `credited` | artist credit of a recording or album, except Various Artists and [unknown] |

Other relationships (producer, engineer, …) are dropped.

**Main and side performers** are decided per recording by its artist credit (D32). A performer named in the credit is *main*. A `member of band` of a group named in it is *folded*: no credit of their own. Anyone else is *side*. If the credit names none of the performers, directly or by membership, all are main. An artist who is main on any recording of a performance is not also side.

A performance has the union of its recordings' credits, plus composers and lyricists of its works. Their order is the display order: main performers in artist-credit order, main performers outside the credit (soloist, conductor, ensemble, performer), side performers, then composers and lyricists.

Clients decide whom to show (D30). An artist credited on a performance who only wrote the work, without a performing relationship, does not count as a performer.

## The `about` bridge

`about(result, pill)` materializes rule 2 of the [search model](search.md) (D15):

- **performance:** every artist it credits, side performers included; every ancestor-or-self of its root work.
- **album:** its artist credit, plus the artists credited on *every* performance on it; the works that are ancestor-or-self of every performance's root (none if one has no work).
- **work** (roots of owned performances): its composers and lyricists; its ancestors-or-self.

Albums do not pass credits down to their performances.
