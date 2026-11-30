-- Kapellmeister database, rebuilt from scratch by every projection
-- (D3). Data model: docs/reference/data-model.md.

CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);

-- Source layer -------------------------------------------------------------

CREATE TABLE artist (
    id           TEXT PRIMARY KEY,
    kind         TEXT NOT NULL CHECK (kind IN ('person', 'group', 'orchestra', 'choir', 'other')),
    display_name TEXT NOT NULL
);

CREATE TABLE work (
    id           TEXT PRIMARY KEY,
    display_name TEXT NOT NULL
);

-- Every searchable name of an artist or work (D9), and the own names of
-- results that are not pill entities (search model rule 8): album and
-- owned release titles, recording names of work-less performances.
CREATE TABLE name (
    entity_kind TEXT NOT NULL CHECK (entity_kind IN ('artist', 'work', 'album', 'performance')),
    entity_id   TEXT NOT NULL,
    name        TEXT NOT NULL,
    PRIMARY KEY (entity_kind, entity_id, name)
);

-- Full-text index over `name` (D17): word-prefix matching, case- and
-- diacritic-insensitive. `norm` is the name after `project::fold`.
CREATE VIRTUAL TABLE name_fts USING fts5(
    norm,
    entity_kind UNINDEXED,
    entity_id UNINDEXED,
    tokenize = 'unicode61 remove_diacritics 2'
);

-- MB `parts` links between works in the snapshot.
CREATE TABLE work_part (
    parent TEXT NOT NULL REFERENCES work(id),
    child  TEXT NOT NULL REFERENCES work(id),
    kind   TEXT NOT NULL CHECK (kind IN ('movement', 'collection', 'plain')),
    PRIMARY KEY (parent, child)
);

-- Reflexive-transitive closure over all `parts` links. `relative_name` is
-- the descendant's display name as seen from the ancestor ("I. Allegro ma
-- non tanto" under the concerto, D21); NULL for the work itself.
CREATE TABLE work_closure (
    ancestor      TEXT NOT NULL REFERENCES work(id),
    descendant    TEXT NOT NULL REFERENCES work(id),
    depth         INTEGER NOT NULL,
    relative_name TEXT,
    PRIMARY KEY (ancestor, descendant)
);

-- Album = MB release group of an owned release (D10).
CREATE TABLE album (
    id            TEXT PRIMARY KEY,
    title         TEXT NOT NULL,
    year          INTEGER,
    artist_credit TEXT NOT NULL
);

-- Product = owned MB release, always owned as a whole (D4).
CREATE TABLE release (
    id    TEXT PRIMARY KEY,
    album TEXT NOT NULL REFERENCES album(id),
    title TEXT NOT NULL,
    date  TEXT
);

CREATE TABLE recording (
    id        TEXT PRIMARY KEY,
    name      TEXT NOT NULL,
    length_ms INTEGER,
    year      INTEGER
);

CREATE TABLE recording_work (
    recording TEXT NOT NULL REFERENCES recording(id),
    work      TEXT NOT NULL REFERENCES work(id),
    partial   INTEGER NOT NULL,
    live      INTEGER NOT NULL,
    PRIMARY KEY (recording, work)
);

CREATE TABLE track (
    id        TEXT PRIMARY KEY,
    release   TEXT NOT NULL REFERENCES release(id),
    disc      INTEGER NOT NULL,
    position  INTEGER NOT NULL,
    recording TEXT NOT NULL REFERENCES recording(id),
    title     TEXT NOT NULL,
    length_ms INTEGER
);

-- Derived layer --------------------------------------------------------------

-- Every recording belongs to exactly one performance (D14). `work` is the
-- root work; NULL for recordings without (a single) work.
CREATE TABLE performance (
    id        TEXT PRIMARY KEY,
    work      TEXT REFERENCES work(id),
    year      INTEGER,
    length_ms INTEGER
);

CREATE TABLE performance_recording (
    performance TEXT NOT NULL REFERENCES performance(id),
    recording   TEXT NOT NULL UNIQUE REFERENCES recording(id),
    ord         INTEGER NOT NULL,
    PRIMARY KEY (performance, recording)
);

-- One credit table for all grains (D13); roles are a closed set. A
-- performance's credits are inserted in display order (D32): main performers
-- in artist-credit order, then side performers, then composers/lyricists;
-- readers order by rowid. UNIQUE does not deduplicate rows with a NULL
-- instrument (NULLs are distinct), so readers deduplicate.
CREATE TABLE credit (
    subject_kind TEXT NOT NULL CHECK (subject_kind IN ('work', 'performance', 'album')),
    subject_id   TEXT NOT NULL,
    artist       TEXT NOT NULL REFERENCES artist(id),
    role         TEXT NOT NULL CHECK (role IN
                   ('composer', 'lyricist', 'conductor', 'ensemble', 'soloist', 'performer', 'side', 'credited')),
    instrument   TEXT,
    UNIQUE (subject_kind, subject_id, artist, role, instrument)
);

-- Query bridge ---------------------------------------------------------------

-- "result is entirely about pill" (search model rule 2; D15).
CREATE TABLE about (
    result_kind TEXT NOT NULL CHECK (result_kind IN ('performance', 'album', 'work')),
    result_id   TEXT NOT NULL,
    pill_kind   TEXT NOT NULL CHECK (pill_kind IN ('artist', 'work')),
    pill_id     TEXT NOT NULL,
    PRIMARY KEY (result_kind, result_id, pill_kind, pill_id)
);
CREATE INDEX about_by_pill ON about (pill_kind, pill_id, result_kind);

-- All results, whether or not they are about anything.
CREATE VIEW result (kind, id) AS
    SELECT 'performance', id FROM performance
    UNION ALL SELECT 'album', id FROM album
    UNION ALL SELECT DISTINCT 'work', work FROM performance WHERE work IS NOT NULL;
