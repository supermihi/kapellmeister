# Search

How search behaves, in terms a user would understand. Stories must be consistent with it; if one is not, revise the model or the story.

## Search model

1. **Pills and free-text words combine with AND.** Every result must match all pills and all free-text words.
2. **A result matches only if it is *entirely* about each pill.** An album appears for "The Beatles" because it is a Beatles album, not because it contains a Beatles track. A various-artists compilation with one Beatles track does not appear.
3. **"Entirely about" is decided by Kapellmeister's own credits, which are broader than MusicBrainz's.** A Chopin recital credits Chopin, even if MusicBrainz's album credit does not. A performance credits everyone who takes part in it, e.g. the soprano in Beethoven's 9th, even though she sings only in the last movement. How credits are derived: [data model](data-model.md).
4. **The result type decides which kind of entity is listed** (performance, album, …). The same matching rule applies to each.
5. **Partial matches are not results.** An album that merely *contains* matching performances does not match; search performances instead, whose rows name the albums.
6. **Suggestions never lead to an empty result.** The suggestion list offers only entities consistent with the current pills and free-text words.
7. **Recordings and products are never pills.** Recordings are only results; a box set is selected as its compilation album.
8. **A free-text word is a pill for *any* matching entity.** A result matches the word if it is entirely about (rule 2) some entity with a name containing a word that starts with it, or if the result's own name does. Names are all names of the entity (see *Names*), not just the displayed one. Names of an entity's parts do not count (a concerto performance does not match `finale`), nor do titles of the albums a performance is owned on. A word of digits only must match a whole word (`3` matches "No. 3", not "Op. 30").

Why: D15 (entirely about), D29 and D31 (free text).

## Names

An artist or work has one global *display name*: its primary alias for the first of the configured languages that has one (e.g. `de, en`), else the MusicBrainz name. Nothing is time-dependent: an orchestra has the same name on every recording (D8).

*Searchable names* are the MB name, the aliases in the configured languages and all credited-as names, from relationships and artist credits. Locale-less aliases and sort names are not included (D9). All of an entity's searchable names are equivalent.

A result's *own names* (rule 8): an album's release-group title and the titles of its owned releases; the recording name of a performance without a work. A performance of a work is named only by what it is about.

## Matching

- The text is split into words: maximal runs of letters and digits.
- Each word must be a prefix of some word of the name, in any order (D17). A word of digits must equal it.
- Case and diacritics never matter, in either direction. Letters that Unicode does not decompose (`ł`, `ß`, `ø`, …) are folded too.
- Mid-word fragments (`maninov`) do not match, typos are not tolerated, and spelling conventions such as `oe` for `ö` work only where MB has such an alias.

## Suggestions

Suggestions complete the *trailing* words of the text: for k from all words down to one, the entities with a name that matches the last k words together and that co-occur with a result of the query without those words. An entity is listed once, for its largest k. Words under a cursor elsewhere are not completed.

Within one k, artists that match only as side performers rank below the rest; then by number of results, then by name (D32).
