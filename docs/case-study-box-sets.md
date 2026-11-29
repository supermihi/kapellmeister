# Case study: box sets

Investigated on 2026-11-08 against the local MB mirror and the Discogs API, using _An Easy Introduction to Jazz:
Top 18 Albums_ (MB release `8ca730e0-d658-461a-9557-938a8d0b6e6c`, Discogs release `10788158`): 18 albums on
10 CDs. This case motivated the [album containment](./archive/data-model.md#album-containment) design.

## Requirement

Both levels must be discoverable and explorable: the _Kind of Blue_ album inside the box (as the same entity as a
standalone copy), and the box as a whole (as a good starting point for jazz listening). Other examples from the
collection: _Complete Bach Works_ (a huge set of performances, no inner albums), _Deutsche Grammophon 111_
(bundles many existing releases).

## What MusicBrainz says

- **No structured containment.** The only relationship on the release is a Discogs URL. Its release group
  (type _Album + Compilation_) has no relationships at all.
- **Disc titles are the only mention of the albums**, as free text: disc 2 is titled "Kind of Blue", disc 1
  "Somethin' Else / Groove Yard", and so on.
- **Recording reuse is incomplete**: 138 of 161 tracks reuse a recording that also appears elsewhere (86%). It
  fails where it matters most:

| #   | track                                             | recording used by                      |
| --- | ------------------------------------------------- | -------------------------------------- |
| 2-1 | So What                                           | this box only                          |
| 2-2 | Freddie Freeloader                                | this box only                          |
| 2-3 | Blue in Green                                     | this box only                          |
| 2-4 | All Blues                                         | 58 release groups, incl. Kind of Blue  |
| 2-5 | Flamenco Sketches                                 | 34, incl. Kind of Blue                 |
| 2-6..8 | Green Dolphin St, Fran-Dance, Stella by Starlight | 19–36, incl. Kind of Blue              |
| 2-9 | So What                                           | this box only                          |

  The box-only recordings are bare stubs: no work links, no performer credits, no relationships at all.

Conclusion: MB does not state that the box contains _Kind of Blue_. A coverage heuristic over recordings would
score this disc 5/9 and likely reject its most famous album.

## What Discogs says

- 18 `heading` entries in the tracklist delimit the album spans exactly, e.g.
  `3. Miles Davis - Kind Of Blue (Columbia CS 8163) + Bonus Tracks` → tracks 2-1..2-9.
- The headings are free text (an editor convention), with no links to Discogs master releases.
- MB's Discogs URL relationship points to the correct release; the barcode also matches
  (`8436563181399` in both).

## Resolving catalog numbers in MB

8 of the 18 original catalog numbers were checked against MB `release_label` (normalized: lowercase,
alphanumerics only). Each resolved to exactly one release group:

| catalog number | release group      |
| -------------- | ------------------ |
| BST 81595      | Somethin' Else     |
| CS 8163        | Kind of Blue       |
| CS 8192        | Time Out           |
| LP 7027        | Thelonious Monk Trio |
| MGV-4003       | Ella and Louis     |
| PJ-1222        | Chet Baker Sings   |
| RLP9399        | Waltz for Debby    |
| SD1311         | Giant Steps        |

## Takeaways

- MB is release-centric: the musical unit "album" exists there only implicitly, through shared recordings, and
  for this box even that is broken.
- MB → Discogs (URL) → headings → catalog number → MB release group resolves containment from public data, with
  exact lookups only.
- Free-text parsing will fail for less carefully edited boxes, which leaves room for a small set of explicit
  [auxiliary records](./archive/data-model.md#auxiliary-data).
- AcoustID fingerprints of the owned files are the most promising way to unify the stub recordings with the
  originals (not yet tested).
