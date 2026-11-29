# Kapellmeister — User Stories

## About the stories

All are written from the perspective of a user working on a typical Kapellmeister database: mixed classical and popular music, a classical nerd that knows soloists and conductors, but also collects pop, rock, metal, and jazz music. 

Where search and auto-complete are part of the story, it is clear that the exact behavior (how many auto-complete suggestions appear, how much needs to be typed before a name is unambiguous, etc.) depends on the specific collection. The story scenario is to be taken exemplary.

_Timeline_ defines a story's priority and how much it gets specified:
- **MVP**: Initial MVP of Kapellmeister should fully support the story (purely presentational aspects can be deferred). Gets a walkthrough in the [MVP description](./mvp.md).
- **Plan**: Story implementation out of MVP scope, but data model should support it from the beginning. No further design.
- **Defer**: OK to ignore the story's implied requirements for the time being. Consider only when obvious / cheap to support.

New stories should come from actual use, not theory.
  

### WP-ALL: All performances of a work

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

**Timeline**: MVP.

### WP-ALL-FREE: All performances of a work, free text

Like [WP-ALL](#wp-all-all-performances-of-a-work), but instead of selecting the concerto through auto-complete, I would just type `concerto` and `3` into the search as free-text terms and rely on the result set being sufficiently small. In particular, the result would still _not_ list individual movements of the concerto, because all search terms match the parent performance of the entire work.

**Timeline**: Plan.

### WP-ONE: One specific performance of a work

Like [WP-ALL](#wp-all-all-performances-of-a-work), but now I know beforehand that I look for Argerich's recording, and I want to select it as quickly as possible. So I just type `rach 3 arge` which should bring up only the desired result.

**Related data**:
- MB artist `3bb8b89e-5700-4d7a-aa0b-d48f8706831d`: Martha Argerich

**Timeline**: MVP.

### WP-ARTIST: All performances of a given performer / composer combination

I want to explore all owned Chopin recordings played by Martha Argerich. I expect to achieve that by selecting both _Frederic Chopin_ and _Martha Argerich_ in the usual way, and perhaps filtering explicitly for _works_ or _work performances_, not _albums_. With the releases listed below, it should list (as flat list, ordered by my criteria like alphabet, recording date, etc.)
- Scherzo op. 39 and Barcarole op. 60; tracks 1 and 6 of the _Debut recital_ album
- the 3rd piano sonata (tracks 1–4) as one performance, and the other pieces on _Frederic Chopin_, including a complete performance of the three Mazurkas Op. 59
- the piano concerto from the third release.


**Related data**:
- MB artist `3bb8b89e-5700-4d7a-aa0b-d48f8706831d`, pianist Martha Argerich
- MB artist `09ff1fe8-d61c-4b98-bb82-18487c74d7b7`, composer Frederic Chopin
- MB release `5598dd88-5a14-4661-a9cc-fe37a5246028`, Argerich's _Debut Recital_ that contains works by Chopin and other composers
- MB release `2f735b99-ab18-4440-8632-975a4b56f738`, _Frederic Chopin_ by Argerich, Chopin works only.
- MB release `5527cad6-f0da-3493-a772-3915cf3aa6cf`, _Chopin: Piano Concerto no. 1 / Liszt: Piano Concerto no. 1_ by Argerich.

**Timeline**: MVP.

### ALB-ARTIST: All albums featuring an artist

I want to list all owned albums that contain at least one recording with Martha Argerich in any role.

This is similar to [WP-ARTIST](#wp-artist-all-performances-of-a-given-performer--composer-combination), but the result type is now album, not performance.

With the sample data from that WP-ARTIST, I expect those three albums to show up.

**Timeline**: Defer.

### WORKS-COMPOSER: All works of a composer that I own performances of

I want to list all works by Rachmaninov of which I own at least one performance. Each result shows the number of corresponding performances, and allows to navigate to them. 

Only top-level performances appear explicitly: those of his 3rd piano concerto, not the second movement in isolation.

**Timeline**: MVP.

### BOX-ALBUM: An album I own only through a box set

I want to list all Miles Davis albums I own, which are _Quiet Nights_ and _Kind of Blue_. The first I own as album, the second only through the compilation *An Easy Introduction to Jazz*.

When searching for _Miles Davis_, result type _album_, I expect both to show up as results, not the compilation itself. The result item for _Kind of Blue_ should reveal, though, that the album is owned through the box set.

**Related data**:
- MB release `176f68e2-013a-40ae-8f40-df9ab574cc0e`, Quiet Nights
- MB release `8ca730e0-d658-461a-9557-938a8d0b6e6c`, the box set
- Discogs `10788158`, the same box set on Discogs
- MB release-group `8e8a594f-2175-38c7-a871-abb68ec363e7`, Kind of Blue
- MB release `607f2c9a-3ece-3a44-bbcf-030e3f62f936`, one "compatible" release of Kind of Blue

**Notes**: see the [box set case study](./case-study-box-sets.md)

**Timeline**: MVP (excluding ingestion / Discogs scraping).

### BOX-ALBUMS: Explore contents of multi-album box sets

I want to explore the contents of the box set _An easy introduction to Jazz: Top 18 Albums_. It contains 18 original Jazz albums, distributed on 10 CDs. 

To that end, I expect its view to list those 18 albums, _not_ the 10 CDs.

**Related data**:
- MB release `8ca730e0-d658-461a-9557-938a8d0b6e6c`, the box set

**Timeline**: Plan.


### SERIES: Performances of a series

I want to explore which performances of choral preludes from Bach's _Leipziger Choräle for Organ_ I I own. After having identified both the composer and the series through usual search, I want to be able to switch between two views:
- group by work; for each work, show all performances, sorted by organist name
- group by organist; for each, show all preludes in the series recorded by them.


**Related data**:
- MB series `ba537f4e-47c7-456f-9b82-415a37b6f376`, the _Leipzig-Choräle_
- MB artist `24f1766e-9635-4d58-a4d4-9413f9f98a4c`, the composer J. S. Bach

**Timeline**: Plan.

### POP-ALB: A plain pop album

I want to list all my Beatles albums. I want each to appear exactly once; for non-classical music, the distinction between a "performance" and an "owned product" should not be visible in the UI. This baseline case should work very similar to any other music player app.
**Related data**:

- MB artist `b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d`,The Beatles
- MB release group `9162580e-5df4-32de-80cc-f45a8d8a9b1d`, Abbey Road 
- MB release `d6010be3-98f8-422c-a6c9-787e2e491e58`, Abbey Road, the edition I own.

**Timeline**: MVP.

### POP-SNG: A single pop song

I want to find and play a single song I know to exist only once in my collection, say _Octopus's Garden_ by the Beatles. I expect that typing _Octopus_ and _Beatles_ into the search bar (without confirming any auto-completion) is sufficient to restrict the result set to this one item.

**Related data**:
- MB recording `15127932-c879-466e-b0f8-a1c5022d16e7`, the one I own
through release `e50d234a-3737-4f57-a363-0ce3b083d80f`.

**Timeline**: MVP.

### ALIAS: Support different spellings of a name

I want search to work in both English and German (e.g. _Klavierkonzert_ or _piano concerto_), and no matter which spelling / transliteration I use for e.g. Russian names (_Tschaikowski_ vs _Tchaikovsky_ vs _Чайковский_). I also don't want to type diacritics: _dvorak_ finds _Dvořák_, _wislocki_ finds _Wisłocki_.

**Related data**:
- MB artist `9ddd7abc-9e1b-471d-8031-583bc6bc8be9`, Tchaikovsky
- MB artist `661f4239-b745-4240-921b-10597af60519`, Stanisław Wisłocki (`ł` has no Unicode decomposition)
- MB work `5f7ded0a-9869-38e5-a9fd-8612919f1a94`, Chopin Piano Concerto No. 1, Op. 11 (English name, German aliases)

**Note**:

MusicBrainz supports aliases; users configure a list of languages whose aliases are supported in search (decisions D8, D9). Diacritics are ignored (D17).

Out of this story: tolerance for typos, and spelling conventions that are not MB aliases (_oe_ for _ö_). Both would need fuzzy matching; wait for a real case.

**Timeline**: MVP.

### ROLE: Restrict search to a specific role

I want to find all performances featuring Daniel Barenboim as pianist, not as conductor. 

How exactly I express that intent is open, as long as it doesn't require much clicking/typing and is discoverable from the UI. Perhaps a detail expander on the search pill for the artist? In any case the _default_ should be to _not_ specify the role.

**Related data**:
- MB artist `fac566b2-7a0e-4977-ad92-533f43420975`, Daniel Barenboim
- MB release-group `1d1d9225-c0fb-4280-a93d-a944f298e988`, Chopin Nocturnes played by him (as pianist),
- MB release `471d8187-aefb-451e-af25-082a73cffa59`, Schubert Symphonies 3&5 with him as conductor.

**Timeline**: Plan.

### ARRANGE: Arranged and transcribed works

I want to list all performances of Beethoven's Symphonies, by searching for _Beethoven_ and _Symphony_, result type performance. I expect the list to include Liszt's piano transcriptions of the symphonies.

**Related data**:
- MB work `a9bd7b66-2742-4714-8a99-a9e72563b46e`, Symphony 5 transcribed for piano.
- MB artist `2cd475bb-1abd-40c4-9904-6d4b691c752c`, Franz Liszt
- MB artist `1f9df192-a621-4f54-8850-2c5373b7eac9`, Beethoven

**Timeline**: Plan.

### WP-PARTIAL: Find and mark partial performances

I want to list all recordings of Wagner's opera _Tannhäuser_ that I own. Partial performances that only contain a subset of its pieces should appear in the list, marked as _partial_.

**Related data**:
- MB work `9b1bd955-8635-43e6-9711-f2b820ffe8b8`, the opera _Tannhäuser_
- MB release `cd113d99-2f8d-4a10-b891-d6a1d9a32410`, full recording of the opera
- MB release `aa5caaac-9f92-47c6-976f-1d9490615cb0`, collection of opera arias by singer Thomas Quasthoff, contains 2 Tannhäuser arias.

**Timeline**: Plan.

### CATALOG: Browse and search by catalog

I want to list the BWV catalog in order, showing number of performances for each item and allows to jump to those.

When searching for a catalog number, such as `Op. 30`, the auto-complete should suggest the corresponding work entity.

**Related data**:
- MB series `d977f7fd-96c9-4e3e-83b5-eb484a9e6582`: the BWV (Bach-Werke-Verzeichnis)
- see other stories for example works, recordings, and releases by Bach

**Timeline**: Defer.
