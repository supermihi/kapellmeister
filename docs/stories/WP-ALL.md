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
- MB recordings `dfefbce4…` and `3389fda9…`, its other two movements; all are marked `live` on the work link
- MB recording `18671197-f63e-48a4-8788-499142e98c24`, 1st movement of the Gilels recording. See above.

## Acceptance criteria

- After the pill "Sergei Rachmaninow", `concerto` suggests only his concertos, not the Préludes; work suggestions name their composer unless it is a pill.
- The Rach 3 pill yields exactly the two owned performances. Rows show the global display name of an orchestra, not the historical one ("RSO Berlin").
- The Argerich row names both albums it is owned on; expanding it shows three movement recordings and both albums with track positions.

## Walkthrough

1. Select *performance* as *result type*, type `rachma` into the *search field*.
2. Pick *Sergei Rachmaninow — artist* from the *suggestion list*. A *pill* appears, the text is cleared, the *result list* shows all his performances.
3. Type `concerto` and pick No. 3. The list shows one *performance row* each for Argerich and Gilels.
4. Open the *row expander* on the Argerich row, trigger the *play action*.
