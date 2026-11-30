---
title: "Free words in the API: query text, own names, suggestions say what remains"
area: api
status: accepted
summary: Query text is one field; the server splits words and suggestions say what text remains.
---

`Query.text` is the search field's whole text; the server splits it into words (runs of letters and digits) and applies each as in D29. `POST /api/suggest` takes a plain `Query` and completes the trailing words of its text: for k from all words down to one, entities whose name matches the last k words together and that co-occur with a result of the query with those words removed; an entity is listed once, for its largest k. Each suggestion carries `remaining_text`, the field's text after picking it, so clients never tokenize. Results' *own names* (rule 8) are indexed with the entity names: album = release-group title plus owned release titles; a work-less performance (D14) = its recording name; a work is its own name through `about`. Digit-only words are whole-word FTS terms. Clients: results follow every keystroke, the TUI opens suggestions after a 250 ms pause; the REPL treats a typed line as the field's text.
**Rejected:** a separate suggest `text` beside the free words (the client would decide what is being completed and could not offer multi-word matches); a matched-word count (clients would have to split words exactly like the server); committing free text on Enter (no longer needed: a half-typed `rachma` matches as a prefix, so live filtering does not empty the list).
**Why:** one text field, one request shape; the server owns word splitting.
