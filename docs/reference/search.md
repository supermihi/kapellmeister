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

A performance *borrows* if for some word all qualifying paths come from an album (its title). An album pill does not make it borrow. Borrowing performances are *indirect* results: they are listed last and can be hidden (D41).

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
