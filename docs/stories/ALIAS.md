---
title: Support different spellings of a name
status: complete
summary: Search works across languages, transliterations and without diacritics.
missing:
---

I want search to work in both English and German (e.g. _Klavierkonzert_ or _piano concerto_), and no matter which spelling / transliteration I use for e.g. Russian names (_Tschaikowski_ vs _Tchaikovsky_ vs _Чайковский_). I also don't want to type diacritics: _dvorak_ finds _Dvořák_, _wislocki_ finds _Wisłocki_.

**Related data**:
- MB artist `9ddd7abc-9e1b-471d-8031-583bc6bc8be9`, Tchaikovsky
- MB artist `661f4239-b745-4240-921b-10597af60519`, Stanisław Wisłocki (`ł` has no Unicode decomposition)
- MB work `5f7ded0a-9869-38e5-a9fd-8612919f1a94`, Chopin Piano Concerto No. 1, Op. 11 (English name, German aliases)

**Note**:

MusicBrainz supports aliases; users configure a list of languages whose aliases are supported in search (decisions D8, D9). Diacritics are ignored (D17).

Out of this story: tolerance for typos, and spelling conventions that are not MB aliases (_oe_ for _ö_). Both would need fuzzy matching; wait for a real case.

## Acceptance criteria

- `tschaikowski`, `tchaikovsky` and `чайковский` all suggest *Pjotr Iljitsch Tschaikowski* (display name for `de, en`).
- `wislocki` suggests *Stanisław Wisłocki*. Case and diacritics never matter, in either direction (`wisłocki`, `FRÉDÉRIC`).
- `klavierkonzert e-moll` and `piano concerto e minor` both suggest Chopin's PC1: every typed word starts a word of the same name, in any order.
