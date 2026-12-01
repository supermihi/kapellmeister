# Search

How search behaves, in terms a user would understand. Stories must be consistent with it; if one is not, revise the model or the story.

## Search model

The collection is a graph of entities and relations. A *term* is a pill or a free-text word. A pill stands for one entity (an artist, work or album), a word for all entities with a matching name (see *Names*; D29), including performances, which are no pills (D42).

A performance or album *matches* a term if a *qualifying path* leads to it from (one of) the term's entities. It is a result if it matches every term (D15).

| Term entity | to a performance | to an album |
|---|---|---|
| artist | credited on it; composer or lyricist of its work or of a work its recordings perform | credited on it, by MB's album credit or derived (credited on all its performances) |
| work | is its root work or an ancestor of it | – |
| album | contains it | is it |
| performance | is it | – |

- These are the only paths. In particular not *artist → album → performance* (an album credit holds for some performance on it, not for each), not *performance → album* (a compilation is not a result because of one track), and not *movement → performance* (`concerto finale` finds nothing).
- The edges are the projected ones: band members folded, composers inherited down `parts` ([data model](data-model.md)).
- Only performances and albums are results.
- Each term is tested independently of other terms and results, so adding one never adds a result.
- Suggestions offer an entity iff picking it leaves a result.

A performance *borrows* if for some word all qualifying paths come from an album (its title). An album pill does not make it borrow. Borrowing performances are *indirect* results: see *Grouping*.

## Grouping

Results are grouped by a list of keys, empty for none (D41). Groups may overlap: a result appears in every group it belongs to, and once within the same parent.

| Key | Groups of a performance |
|---|---|
| album | the albums containing it; with an album pill, only that album |
| work | its root work |
| composer | its composers |
| performer | main conductors, ensembles, soloists and performers, and credited artists who did not merely write the work; if that leaves nobody, the artist credit. Pills are no keys. |

- Grouped by album, the groups are the matching albums (*direct*) and the albums that only contain matching performances (*indirect*). The header is the album result: it is not listed inside itself. Whether it is direct depends on the query only, not on enclosing groups (D42).
- Results without a key follow at the end of the level, grouped by the remaining keys.
- An album has only the album key. Without it in the grouping, an album is listed only if none of its performances is listed as a direct result.
- Within an album group, performances of the same rank are in track order, as in the tracklist the album shows.
- Direct results rank above indirect ones; a group ranks by its best member, an indirect album below direct results, and lower still if it contains only borrowing ones.
- Hidden indirect albums are no keys, so hiding never loses a direct performance.

**Subsumption**, ungrouped only: a matching album stands for a performance on it if (a) the performance borrows, or the album is a pill, or (b) all the album's performances match and it is a single recording. Adding a word may therefore unfold a row out of a shown album, e.g. `beatles` → `beatles octopus`; the set of results still only shrinks.

## Names

An artist or work has one global *display name*: its primary alias for the first of the configured languages that has one (e.g. `de, en`), else the MusicBrainz name. Nothing is time-dependent: an orchestra has the same name on every recording (D8).

*Searchable names* are the MB name, the aliases in the configured languages and all credited-as names, from relationships and artist credits. Locale-less aliases and sort names are not included (D9). All of an entity's searchable names are equivalent.

Albums are named by their release-group title and the titles of their owned releases, performances without a work by their recording. A performance of a work has no name of its own.

## Matching

- The text is split into words: maximal runs of letters and digits.
- Each word must be a prefix of some word of the name, in any order (D17). A word of digits must equal it.
- Case and diacritics never matter, in either direction. Letters that Unicode does not decompose (`ł`, `ß`, `ø`, …) are folded too.
- Mid-word fragments (`maninov`) do not match, typos are not tolerated, and spelling conventions such as `oe` for `ö` work only where MB has such an alias.

## Suggestions

Suggestions complete the *trailing* words of the text: for k from all words down to one, the artists, works and albums with a name that matches the last k words together and that co-occur with a result of the query without those words. An entity is listed once, for its largest k. Words under a cursor elsewhere are not completed.

Within one k, artists that match only as side performers rank below the rest; then by number of results, then by name (D32).
