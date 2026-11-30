# Kapellmeister – The music organizer for classical nerds

## Overview

Kapellmeister is a music organizer that lets you search and explore your digital music collection. Its unique feature is a complex relationship-based data model that goes beyond the usual artist/album/track hierarchy. 

The data model is built around the *music*, not around the products you bought. Its *musical* entities are:
- works (compositions, like a symphony, and their parts)
- performances (e.g. Argerich/Abbado's Prokofiev 3, spanning three movement recordings)
- albums (like *Kind of Blue*, the same entity whether you own the standalone CD or a box set containing it)
- recordings (the audio behind a track)

Its *physical* entities, describing what you own, are products (a CD, a box set) and their tracks.

Artists are connected to these by a small set of *roles*:
- an artist is *composer* of a work
- an artist is the *piano soloist* or *conductor* of a performance
- an artist is the *credited* artist of an album

and works are connected among themselves: a work is *a part of* another work (e.g., a movement of a symphony).

Kapellmeister uses MusicBrainz as its primary data source, planned to be later complemented by Discogs and AcoustID where MusicBrainz falls short. You do not manually edit metadata ("tags"). MusicBrainz is the source, not the schema: Kapellmeister's own, stricter model is a deterministic projection of these sources, induced by the tracks in your collection and a set of inclusion rules. See [data model](./reference/data-model.md).

With powerful yet intuitive UIs, Kapellmeister enables you to search, navigate, and explore that network. You can easily answer questions such as:
- list all my recordings of Beethoven's 9th Symphony
- show all works composed by Sergej Rachmaninow that I have recordings of
- list all my "Beatles" albums
- show performances on which Martha Argerich plays solo piano
- explore the albums contained in a jazz box set

## Onboarding your collection

Before you can explore your collection, Kapellmeister needs to ingest your audio files and map each to a particular Musicbrainz track.

