---
title: "Free words in the API: query text, own names, suggestions say what remains"
area: api
status: accepted
summary: Query text is one field; the server splits words and suggestions say what text remains.
---

**Context:** How free text travels in the API.

**Choice:** `Query.text` is the search field's whole text; the server splits it into words. Suggestions take the same query and return `remaining_text`, the field's text after picking them. Results follow every keystroke.

**Rejected:** a separate suggest `text` (the client would decide what is being completed and could not offer multi-word matches); a matched-word count (clients would have to split words exactly like the server); committing free text on Enter (unnecessary: a half-typed word matches as a prefix, so live filtering does not empty the list).

**Why:** One text field, one request shape; the server owns word splitting.
