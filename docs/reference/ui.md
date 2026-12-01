# UI concepts

Each term is a control or display element, not a data-model entity.

**Search field** — The single text input. Typing shows the suggestion list. Picking a suggestion is optional: words not turned into a pill are *free-text words* ([search model](search.md)), and the result list updates as they are typed.

**Suggestion list** — Contextual popup in the search field that completes the word being typed. It shows entities with a name matching the last word, or the last few words together (longer matches first), that are consistent with the current pills and the other free-text words (picking one never yields an empty result). Picking one replaces exactly the words it matched with a pill; earlier words stay free text. Each suggestion shows name and entity type; a work also its composer, unless that is a pill, an album its artist credit. Opens only after a short typing pause (about 250 ms), so fast typing is not interrupted by popups.

**Pill** — A constraint in the selection state, shown inside the search field. Created by picking a suggestion; removable.

**Result list** — The flat list of results for the current pills and free-text words. Updates live as they change. Direct results come before indirect ones; within each, performances before albums.

**Result row** — One entry in the result list. Its layout depends on the kind of result:
- *performance row*: composer and work title, main performers in artist-credit order, side performers at most as a count "+N" (D32), year, total length, owned-on badge.
- *album row*: title, credited artist, year.

Rows do not repeat artists that are pills: under an Argerich pill, her rows show only conductor and orchestra. How many names fit is up to the client (screen size, configuration).

**Row expander** — Expands a result row in place to show its tracks (for a performance: the movement recordings) and further metadata.

**Owned-on badge** — On a performance row: the album(s) the performance is owned on. One performance owned on several albums still yields one row.

**Play action** — On a row: plays it. A stub in every client.
