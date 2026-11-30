# Search

## Search model

How search behaves, in the terms a user would understand. Walkthroughs must be consistent with it; if one is not, revise the model or the story.

1. **Pills and free-text words combine with AND.** Every result must match all pills and all free-text words.
2. **A result matches only if it is *entirely* about each pill.** An album appears for "The Beatles" because it is a Beatles album, not because it contains a Beatles track. A various-artists compilation with one Beatles track does not appear.
3. **"Entirely about" is decided by Kapellmeister's own credits, which are broader than MusicBrainz's.** A Chopin recital credits Chopin, even if MusicBrainz's album credit does not. A performance credits everyone who takes part in it, e.g. the soprano in Beethoven's 9th, even though she sings only in the last movement.
4. **The result type decides which kind of entity is listed** (performance, album, …). The same matching rule applies to each.
5. **Partial matches are reached explicitly via the *post-pivot*.** To find albums that merely *contain* matching performances, search performances, then pivot the result set to albums (not in MVP).
6. **Suggestions never lead to an empty result.** The suggestion list offers only entities consistent with the current pills and free-text words.
7. **Recordings and products are never pills.** Recordings are only results; a box set is selected as its compilation album.
8. **A free-text word is a pill for *any* matching entity.** A result matches the word if it is entirely about (rule 2) some entity with a name containing a word that starts with it, or if the result's own name does. Names are all names of the entity (aliases, credited-as; see *Names*), not just the displayed one. Names of an entity's parts do not count (a concerto performance does not match `finale`), nor do titles of the albums a performance is owned on. A word of digits only must match a whole word (`3` matches "No. 3", not "Op. 30").

## Names

An artist (or work) has one global display name: its primary alias for the first of the user's configured languages that has one (e.g. `de, en`), else the MusicBrainz name. All names Kapellmeister knows for an entity are equivalent for search and filtering; nothing is time-dependent. Choosing a historically correct name (e.g. *RSO Berlin* for a 1982 recording) is a later, display-only refinement.

