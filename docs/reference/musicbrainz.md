# MusicBrainz observations

How MB data behaves, where that matters for heuristics.

- MB has no entity for a performance, and does not record which albums a box set contains ([case study](../case-study-box-sets.md)).
- **Classical artist credits** name every main performer (soloist, orchestra, conductor), following MB's style guide. **Pop and jazz credits** name the band or leader; musicians are only in relationships.
- Pop band members are individual `instrument`/`vocal` relationships; the band itself appears only in artist credits.
- `guest` is applied inconsistently, and `solo` is set unreliably.
- `member of band` covers both bands and orchestras; string quartets have artist type `Group`, like bands.
- One movement is often split over several tracks linked to the same work (Klavier Kaiser: Schumann Humoreske, Mussorgsky Bilder).
- Works can nest below movements (Prokofiev PC3, movement II: variations). Fetch gets ancestors only, so they are in a snapshot only if a recording links them.
- Artists with non-Latin MB names may have aliases in only some languages (Gilels: `en`, no `de`).
- Historical names appear as credited-as names ("RSO Berlin").
- There is no canonical-recording flag, and genre tags are sparse on classical releases.
