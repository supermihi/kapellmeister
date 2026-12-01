# Search model v2: what is left

Temporary handover for the implementation of D15, D29, D41 and D42 (why, and what was rejected: there). Implemented: matching and grouping in the API ([search model](reference/search.md)). Each remaining part moves to its home when implemented (*Moving out* below); then this file is deleted.

## Next: the clients

`km`, `km repl` and `km-tui` send no grouping and flatten the result tree (`Results::rows()`), so group headers, match counts and `via` are lost. They need, after the TUI design (keys, tree layout, default grouping) is agreed with the user:

- a grouping switch and a tree view, with "contains n of m" on album headers
- the reason of indirect results ("via album …")
- a toggle for `hide_indirect` with the number hidden (so far only `km results --hide-indirect`)

## Motivation

Stories BOX-RESTRICT, ALB-ARTIST and ARTIST-COMPOSER challenge the current data and search model: albums can't be search pills, and a performing artist has no immediate relation to a composer or their compositions: Rachmaninov isn't *entirely about* Martha Argerich, yet I want him to appear as composer when searching for her.

My feeling of the root cause of this is that the collection really *is* a graph, and our attempt to simplify this by essentially denormalizing the graph onto *performances* as atoms didn't quite work out. At the same time, the *performance* is still the ultimate truth that defines the entire musicbrainz projection and that contains the music a user wants to listen to: every other entity is in the collection because it has a well-defined close relationship to at least one performance (yes, technically the *release* is the source, but I'd argue conceptually it is the performance really).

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

- Grouped by album, free-text `klavier kaiser` also lists *Rachmaninoff 3 / Tchaikovsky 1* (Argerich's Rach 3 is on both); only the pill avoids it.
- A word matching a box's title matches everything in the box (ranked last).
- Sorting within groups: currently composer, then title. Candidate for album groups: track order.
- Default or automatic grouping. Ungrouped works well for pop (`beatles`: 2 albums, 1 song), where nobody groups by composer.
- Album rows repeat pilled artists: an album's artist credit is a plain string.
- Chosen in the implementation, not confirmed by the user: an album pill alone lists just the album (subsumption); "all credited artists" as performer key means the artist credit; the work key is the root work only (SERIES has no group); indirect albums with a direct performance rank above those with only borrowing ones.
- Later: an explicit path in the search field (`abbey > octopus`), perhaps as the only way to find borrowing results; performances of movements as nodes of their own, so that `finale` finds the movement; scope of the box pill once D36 exists.

## Moving out

- `reference/ui.md`: grouping switch, tree, indirect results.
- Stories: the clients' grouping completes POP-ALB, ALB-ARTIST, ARTIST-COMPOSER and WORKS-COMPOSER. ARRANGE and BOX-ALBUM still mention result types. CATALOG: unowned entries cannot be results, needs an entrypoint of its own. BOX-ALBUM: *Kind of Blue* is direct, the box is at most indirect (D36).
