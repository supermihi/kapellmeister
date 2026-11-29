# Kapellmeister – The music organizer for classical nerds

Kapellmeister lets you search and explore your digital music collection through a data model built around the *music* (works, performances, albums, recordings) rather than the products you bought. MusicBrainz is its data source; you don't edit tags.

It is in an early implementation phase: a query engine, an HTTP API, a CLI and a TUI work on a test collection. Ingesting your own collection is not implemented yet.

**Read [docs/index.md](docs/index.md)** for what the project is about. Developer docs:

- [docs/status.md](docs/status.md): current state and next steps
- [docs/mvp.md](docs/mvp.md): MVP scope, search model, walkthroughs
- [docs/decisions.md](docs/decisions.md): decision log

## Running the CLI and TUI

You need a Rust toolchain (edition 2024, Rust ≥ 1.85). [direnv](https://direnv.net/) is optional but recommended.

### 1. Build a database

The test collection `mvp` (`testdata/mvp/instance.yaml`) comes with a committed MusicBrainz snapshot, so you don't need a MusicBrainz mirror:

```sh
cargo harness rebuild      # → target/instances/mvp/km.sqlite
```

Run it again after schema changes. A stale database fails with SQL errors such as `no such column`.

### 2. Point the binaries at it

Both binaries read the database from `--db <path>` or the `KM_DB` environment variable. `.envrc` sets `KM_DB` to the `mvp` database, so with direnv (`direnv allow`) there's nothing more to do. Without direnv:

```sh
export KM_DB=$PWD/target/instances/mvp/km.sqlite
```

For local overrides, such as another instance, create an untracked `.envrc.local`.

### 3. Run

The cargo aliases `cargo km` and `cargo tui` build and run the binaries from source.

**TUI** (`km-tui`):

```sh
cargo tui                                  # in-process server on the database
cargo tui --server http://127.0.0.1:7878   # or against a running `km serve`
```

Type to get suggestions. ↑/↓ moves through them and Enter turns one into a pill. Tab moves into the results, →/← expands and collapses a row, and Esc goes back to the search field. Ctrl-T switches the result type and Ctrl-Q quits. For example: Ctrl-T to `performance`, type `rachma`, Enter, `concerto`, ↓ to No. 3, Enter.

**CLI** (`km`):

```sh
cargo km repl                                  # interactive: type `rachma`, `1`, `concerto`, `1`, `e 2`; `help`
cargo km suggest --type performance rachma     # suggestions for typed text
cargo km results --type album --pill artist:b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d
cargo km performance <id>                      # an entity's contents; also `album <id>`
cargo km --json results --type work            # JSON output
cargo km serve                                 # HTTP API on 127.0.0.1:7878
cargo km --help
```

The HTTP API, e.g.:

```sh
curl -s localhost:7878/api/suggest -H 'content-type: application/json' \
  -d '{"query":{"result_types":["performance"]},"text":"rachma"}' | jq
```

To get plain `km` / `km-tui` commands, install them with `cargo install --path crates/kapellmeister` and `cargo install --path crates/tui`.

## Development

```sh
cargo test -p harness       # walkthroughs from docs/mvp.md as acceptance tests
cargo harness fetch         # re-fetch the snapshot from a local MusicBrainz mirror
                            # (needs MUSICBRAINZ_DATABASE_URL; only on purpose)
```

`cargo harness` takes `--instance <name>` for test instances other than `mvp` (`testdata/<name>/`).
