# `mb` — MusicBrainz mirror CLI

Developer tooling for direct inspection of a MusicBrainz database, providing more
flexibility than the official `ws/2` API.

```
mb list link_type
mb list work_attribute_type
mb tables _type
```

## Setup

You need direct access to a MusicBrainz PostgreSQL database. The recommended
way is to use [musicbrainz-docker](https://github.com/metabrainz/musicbrainz-docker).
After cloning the repo, configure it to actually expose the database port:

```sh
cd .../musicbrainz-docker
admin/configure add publishing-db-port
podman compose down && podman compose up -d
```

Then point the tool at it. Credentials come from `default/postgres.env` in that
repo:

```sh
export MUSICBRAINZ_DATABASE_URL=postgres://musicbrainz:musicbrainz@127.0.0.1:5432/musicbrainz_db
```

Omit the password to fall back to `~/.pgpass`. `--database-url` overrides the
environment variable for a single invocation.

```sh
cargo build --release
install -m755 target/release/mb ~/.local/bin/mb
```

## Commands

### `mb list <table>`

Dumps a table. Unqualified names are resolved against the connection's
`search_path` and then against the `musicbrainz` schema, so `link_type` and
`musicbrainz.link_type` both work.

| flag | meaning |
| --- | --- |
| `-c, --columns a,b,c` | only these columns, in this order |
| `-o, --order a,b` | order by these columns (default: primary key) |
| `--desc` | reverse the ordering |
| `-l, --limit N` | max rows, default 200; `0` for all |
| `-f, --format` | `table` (default), `json`, `jsonl`, `tsv` |
| `--wide` | do not truncate long values in table output |

```sh
# the columns that actually matter on link_type
mb list link_type -c entity_type0,entity_type1,name,is_deprecated -l 0

# feed a seed file
mb list work_type -c gid,name -f jsonl > work_types.jsonl

# every relationship type touching works
mb list link_type -c name,link_phrase -o entity_type0,child_order -f tsv \
  | rg '\bwork\b'
```

### `mb tables [pattern]`

Lists tables in the `musicbrainz` schema (`--schema` to change), optionally
filtered by substring, with row-count estimates from `pg_class.reltuples`.
Estimates are `NULL` for relations that have never been analyzed.

## Notes

- Rows are fetched as `to_json(row)`, so the tool needs no Rust type mapping for
  the ~40 Postgres types these tables use and works on any table without
  changes.
- Table and column names cannot be bound as query parameters. Tables are
  resolved through `to_regclass` and re-emitted in Postgres' own quoted form;
  columns are checked against `pg_attribute` before being quoted and
  interpolated. Nothing user-supplied reaches the SQL text unvalidated.
- `NULL` is printed as the word `NULL` in table and TSV output, because several
  MusicBrainz columns use the empty string as a real value and the two need to
  stay distinguishable.
- Row counts are written to stderr, so `mb list ... | head` stays clean.
