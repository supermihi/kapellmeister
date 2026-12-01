# Search model v2: specification

Temporary handover for the implementation of D15, D29 and D41 (why, and what was rejected: there). Implementing it moves each part to its home (*Moving out* below) and deletes this file. Until then `docs/reference/` describes the model without it.

## Motivation

Stories BOX-RESTRICT, ALB-ARTIST and ARTIST-COMPOSER challenge the current data and search model: albums can't be search pills, and a performing artist has no immediate relation to a composer or their compositions: Rachmaninov isn't *entirely about* Martha Argerich, yet I want him to appear as composer when searching for her.

My feeling of the root cause of this is that the collection really *is* a graph, and our attempt to simplify this by essentially denormalizing the graph onto *performances* as atoms didn't quite work out. At the same time, the *performance* is still the ultimate truth that defines the entire musicbrainz projection and that contains the music a user wants to listen to: every other entity is in the collection because it has a well-defined close relationship to at least one performance (yes, technically the *release* is the source, but I'd argue conceptually it is the performance really).

## Matching

The collection is a graph of entities and relations. A pill stands for one entity, a free-text word for all entities with a matching name. A performance or album *matches* a term if a *qualifying path* leads to it from (one of) the term's entities. It is a result if it matches every term.

| Term entity | to a performance | to an album |
|---|---|---|
| artist | credited on it; composer or lyricist of its work or of a work its recordings perform | credited on it, by MB's album credit or derived (credited on all its performances) |
| work | is its root work or an ancestor of it | – |
| album | contains it | is it, or contains it |
| performance | is it | – |

- These are the only paths. In particular not *artist → album → performance* (an album credit holds for some performance on it, not for each), not *performance → album* (a compilation is not a result because of one track), and not *movement → performance* (`concerto finale` finds nothing).
- The edges are the projected ones: band members folded, composers inherited down `parts` (data model).
- Containment between albums is transitive, at any depth (D36). Until D36, a box is a flat album.
- Only performances and albums are results. Works and composers are grouping keys.
- Each term is tested independently of other terms and results, so adding one never adds a result.
- Suggestions offer an entity iff picking it leaves a result.

## Grouping

The result-type switch is replaced by a *grouping*: a list of keys (album, work, composer, performer, …), empty for none. A key is a path read backwards.

- Groups may overlap. A result appears in every group it belongs to, and once within the same parent (the results pane being the root).
- Grouped by album, the groups are the matching albums (*direct*) and the albums that contain matching performances (*indirect*, "contains 1 of 12"). With an album pill, only that album and those inside it are groups.
- *Performer* takes an optional role. Without one, a performance is listed under its main conductors, ensembles, soloists and performers, and under credited artists who did not merely write the work; if that leaves nobody, under all credited artists. Pilled artists are no keys. Only the plain key is needed for now. ("Soloist" implies an ensemble or conductor: solo pianists are `performer`; `side` hides the actual role.)
- Results without a key go flat to the end of the level, at each level (candidate), e.g. the album for the pills Rachmaninov and Tchaikovsky, grouped by composer.

## Presentation

Does not affect what matches. To be tuned on a larger collection.

- A performance *borrows* if for some free-text word all qualifying paths come from an album (its title). An album pill does not make it borrow.
- Direct results rank above indirect ones (borrowing performances; albums that only contain matches). Groups rank by their best member. Indirect results say why they are listed ("via album …") and can be hidden by one toggle (default: shown).
- *Subsumption*, ungrouped only: a matching album stands for a performance on it if (a) the performance borrows, or matches only thanks to a pill of that album, or (b) all the album's performances match and it is a single recording. Adding a word may therefore unfold a row out of a shown album, e.g. `beatles` → `beatles octopus`; the set of results still only shrinks.

## Examples (instance `mvp`)

| Query | Performances (borrowing) | Direct albums | Indirect albums | Ungrouped |
|---|---|---|---|---|
| Beatles (pill or text) | 32 | Abbey Road, Revolver | VA (1/12) | 2 albums, *Across the Universe* |
| Argerich | 6 | Rach 3 / Tch 1, Prokofiev / Ravel | Klavier Kaiser (3/87) | 2 albums, 6 performances |
| `abbey road` | 17 (17) | Abbey Road | – | 1 album |
| `octopus abbey` | 1 (1) | – | Abbey Road (1/17) | 1 performance |
| `rach 3 arge` | 2 (1) | Rach 3 / Tch 1 | Klavier Kaiser (1/87) | 1 album, Rach 3 |
| Rachmaninov, `concerto` | 5 (2, Préludes) | PC2 / 6 Préludes | 3 albums | 1 album, 3 concertos |
| Rachmaninov, Tchaikovsky (pills) | 0 | Rach 3 / Tch 1 | – | 1 album |
| `concerto 3 kondrashin` | 2 (1, Tchaikovsky 1) | – | 2 albums | Gilels, then Tchaikovsky 1 |
| Klavier Kaiser (pill), `concerto` | 11 | – | Klavier Kaiser (11/87) | 11 performances |

## Open

- API shape: grouping in the query, group nodes (match counts depend on the query and belong there, not in rows, D23/D30), the indirect flag and its reason.
- Grouped by album, free-text `klavier kaiser` also lists *Rachmaninoff 3 / Tchaikovsky 1* (Argerich's Rach 3 is on both); only the pill avoids it.
- A word matching a box's title matches everything in the box (ranked last).
- Whether suggestions offer performances.
- Sorting within groups (album: track order), default or automatic grouping.
- Later: an explicit path in the search field (`abbey > octopus`), perhaps as the only way to find borrowing results; performances of movements as nodes of their own, so that `finale` finds the movement; scope of the box pill once D36 exists.

## Moving out

- `reference/search.md`: rules 1–8 become *Matching*; rule 4 becomes *Grouping*; rule 5 goes. `reference/data-model.md`: `about` becomes the path table (album → performance and album → album are new, work → album and work results go). `reference/ui.md`: result type, result list, presentation.
- Stories: result type → grouping throughout. POP-ALB: the compilation is indirect. ALB-ARTIST: group by album. ARTIST-COMPOSER: group by composer. WORKS-COMPOSER: group by work, counts are group sizes. WP-ALL-FREE, WP-ONE: "only" and "nothing else" refer to direct results; WP-ONE's album row stays, work rows no longer exist. BOX-RESTRICT: box pill. CATALOG: unowned entries cannot be results, needs an entrypoint of its own. BOX-ALBUM: *Kind of Blue* is direct, the box is at most indirect (D36).
- Tests of the changed criteria, and the code comments citing search model rules.
