---
title: "Grouping in the clients: chosen by hand, off by default"
area: clients
status: accepted
summary: The user chooses the grouping, initially none; opening a group and showing an album's contents are separate actions.
---

**Context:** How clients present the result tree (D42). What they show: [UI concepts](../reference/ui.md).

**Choice:**
- No grouping by default; it lasts for the session.
- Groups start closed: grouped by album, the test instance has 11 groups with 166 rows.
- Two actions on an album header: open the group (its matches) and show details (its whole tracklist).
- A group with a single member looks like any other.
- TUI: Ctrl keys for grouping and hiding, since letters typed in the results go to the search field.

**Rejected:** grouping by album by default (a shorter start screen, but every performance one level down, against WP-ALL and WP-ONE); automatic grouping (the layout would jump while typing); one key for matches and tracklist, with the tracklist as a last child (an extra line in every album); merging a single member into its header (a list of works would mix two kinds of lines, against WORKS-COMPOSER); composer order within albums (*Abbey Road* would start with *Reprise*).

**Why:** Finding one performance stays flat and quick; exploring is one key away.
