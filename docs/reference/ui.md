# UI concepts

Each term is a control or display element, not a data-model entity.

**Search field** — The single text input. Typing shows the suggestion list. Picking a suggestion is optional: words not turned into a pill are *free-text words* ([search model](search.md)), and the result list updates as they are typed.

**Suggestion list** — Contextual popup in the search field that completes the word being typed. It shows entities with a name matching the last word, or the last few words together (longer matches first), that are consistent with the current pills and the other free-text words (picking one never yields an empty result). Picking one replaces exactly the words it matched with a pill; earlier words stay free text. Each suggestion shows name and entity type; a work also its composer, unless that is a pill, an album its artist credit. Opens only after a short typing pause (about 250 ms), so fast typing is not interrupted by popups.

**Pill** — A constraint in the selection state, shown inside the search field. Created by picking a suggestion; removable.

**Result list** — The results for the current pills and free-text words, as a flat list or, with a grouping, as a tree of group headers and rows. Updates live as they change. Order, groups and subsumption: [search model](search.md). Its title counts the groups, the performances and the indirect results.

**Grouping switch** — Sets the list of group keys, outermost first. It and the direct-only toggle last for the session, whatever the pills and words; initially there is no grouping (D46).

**Group header** — One group in the result list: an album (title, credited artist, year), a work (title, composer) or an artist. An album of which only some performances match says "contains n of m", the others show their number of performances. Groups can be opened and closed, independently in each place where they appear; they start closed, except a single one at the top level. Changing the grouping keeps the selected entity and opens its parents.

**Divider** — Precedes the results of a level that lack its key and says so ("no work"; "no other performer", since pills are no keys).

**Direct-only toggle** — Hides indirect results; the number hidden is shown.

**Indirect result** — Looks weaker than a direct one, and not by colour alone. A row that matches a word only by the title of an album says "via album …".

**Result row** — One entry in the result list. Its layout depends on the kind of result:
- *performance row*: composer and work title, main performers in artist-credit order, side performers at most as a count "+N" (D32), year, total length, owned-on badge.
- *album row*: title, credited artist, year.

Rows do not repeat artists that are pills or enclosing groups: under an Argerich pill, her rows show only conductor and orchestra. Under its work, a row shows only the performers (the work if no performer is left); under the only album it is on, no owned-on badge. How many names fit is up to the client (screen size, configuration).

**Row expander** — Expands a result row or album header in place to show its details: tracks (for a performance: the movement recordings) and further metadata. On an album header it is independent of opening the group, which shows only the matches (D42).

**Owned-on badge** — On a performance row: the album(s) the performance is owned on. One performance owned on several albums still yields one row.

**Play action** — On a row: plays it. A stub in every client.
