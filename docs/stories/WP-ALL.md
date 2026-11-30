---
title: All performances of a work
status: complete
summary: Pick composer and work through suggestions; list whole performances of the work, each once however many albums it is on.
missing:
---

I want list all my performances of Rachmaninov's 3rd piano concerto, so that I can select one for playback.

I expect to express this intent by typing into a free-form auto-completed search field, starting with `rachma` which should auto-complete to the composer Sergei Rachmaninov, then adding terms `concerto` which should auto-complete to the desired concerto.

**Expected result**:

- A list of **performances of the entire concerto**, not of movement recordings: one entry per performance, e.g. "Argerich / Chailly / RSO Berlin (1982)" and "Gilels / Kondrashin / USSR State Symphony Orchestra (1949)"
- Each entry shows key distinguishing data: soloist, conductor, ensemble, recording date, the album(s) it is owned on, recording length, etc.
- The 1982 Argerich performance appears **once**, even if it is owned on several albums.
- each result can be expanded to show the track list (movements), and additional metadata

**Related data**:

- MB recording `c2f6529a-bb42-41e6-b98a-a0431c19f24a`, 1st movement of the Argerich recording. Provided as entry point, because "the performance" does not have a corresponding MB entity.
- MB releases `abff3193-46a4-422c-a0c7-2ebd214f1953` 
and `b3203db0-659b-47ca-a463-d4101029f1eb`, two albums I own that contains the same Argerich recording; the second is a compilation box set
- MB recording `18671197-f63e-48a4-8788-499142e98c24`, 1st movement of the Gilels recording. See above.

## Walkthrough

1. User select *performance* as *result type* through the *result-type switch*.
2. User types `rachma` into the *search field*
3. *Suggestion list* shows *Sergei Rachmaninow — artist* (display name for user languages `de, en`; see *Names* below). (Possibly further entries, depending on the collection.)
4. User picks it. A *pill* "Sergei Rachmaninow" appears; the text is cleared.
   - The *result list* now shows all performances credited to Rachmaninov.
5. User types `concerto`. *Suggestion list* shows only works consistent with the pill, e.g. *Piano Concerto No. 3 in D minor, Op. 30 — work*, *Piano Concerto No. 2 …*.
6. User picks No. 3. A second *pill* appears.
7. *Result list* shows performances (result type *performance*), one *performance row* each:
   - Argerich / Chailly / Deutsches Symphonie-Orchester Berlin — 1982 — 40:38 — *owned-on badge*: 2 albums
   - Gilels / Kondrashin / State Academic Symphony Orchestra of Russia … — 1949 — … — *owned-on badge*: 1 album
   - (Orchestra names are the artist's global display name, not the historical name at recording time; see *Names*.)
8. User clicks the *row expander* on the Argerich row: the three movement recordings appear, plus the two albums with track positions.
9. User triggers the *play action* (stub) on the row.

Decisions surfaced:
- Which performers a performance row shows when roles differ (concerto vs. solo piano vs. opera).
- Which album is played from when the performance is owned on several.

REPL equivalent: `rachma` → numbered candidates → `pick 1` → `concerto` → `pick 1` → result list reprinted → `expand 1` → `play 1`.
