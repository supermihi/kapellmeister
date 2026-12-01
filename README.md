# Kapellmeister – The music organizer for classical nerds

Kapellmeister lets you search and explore your digital music collection through a data model built around the *music* (works, performances, albums, recordings) rather than the products you bought. MusicBrainz is its data source; you don't edit tags.

It is in an early implementation phase: a query engine, an HTTP API, a CLI and a TUI work on a test collection. Ingesting your own collection is not implemented yet.

**Read [docs/index.md](docs/index.md)** for what the project is about. Developer docs:

- [docs/stories/](docs/stories/): user stories and their status
- [docs/reference/](docs/reference/): how it works (search, data model, architecture)
- [docs/decisions/](docs/decisions/): why it works that way, and open questions
- [AGENTS.md](AGENTS.md): how we work, and what is documented where

## Running the CLI and TUI

You need a Rust toolchain (edition 2024, Rust ≥ 1.85). [mise](https://mise.jdx.dev/) is optional but recommended: `mise trust && mise install` installs the tools of `mise.toml`, and with mise [activated](https://mise.jdx.dev/getting-started.html) in your shell, they and the environment are set up in this directory.

### 1. Build a database

The test collection `mvp` (`testdata/mvp/instance.yaml`) comes with a committed MusicBrainz snapshot, so you don't need a MusicBrainz mirror:

```sh
cargo harness rebuild      # → target/instances/mvp/km.sqlite
```

Run it again after schema changes. A stale database fails with SQL errors such as `no such column`.

### 2. Point the binaries at it

Both binaries read the database from `--db <path>` or the `KM_DB` environment variable. `mise.toml` sets `KM_DB` to the `mvp` database, so with mise there's nothing more to do. Without it:

```sh
export KM_DB=$PWD/target/instances/mvp/km.sqlite
```

For local overrides, such as another instance, create an untracked `mise.local.toml`.

### 3. Run

The cargo aliases `cargo km` and `cargo tui` build and run the binaries from source.

**TUI** (`km-tui`):

```sh
cargo tui                                  # in-process server on the database
cargo tui --server http://127.0.0.1:7878   # or against a running `km serve`
cargo tui --pill artist:44b16e44-da77-4580-b851-0d765904573e   # start with pills (repeatable)
cargo tui --group composer,work            # start grouped; --hide-indirect: direct results only
```

Type to get suggestions. ↑/↓ moves through them and Enter turns one into a pill. Tab moves into the results, →/← opens and closes a group or row, Enter shows an album's tracklist or a performance's movements, and Esc goes back to the search field. Ctrl-G sets the grouping (`a`lbum, `w`ork, `c`omposer, `p`erformer, `n`one; several letters nest), Ctrl-D hides indirect results. Ctrl-Q quits. For example: type `rachma`, Enter, `concerto`, ↓ to No. 3, Enter.

**CLI** (`km`):

```sh
cargo km repl                                  # interactive: type `rachma`, `1`, `concerto`, `1`, `e 2`; `help`
cargo km suggest rachma                        # suggestions for typed text
cargo km results --pill artist:b10bbbfc-cf9e-42e0-be17-e2c3e1d2600d
cargo km results --text concerto --group composer,work   # as a tree
cargo km performance <id>                      # an entity's contents; also album, artist, work
cargo km --json results --text concerto        # JSON output
cargo km serve                                 # HTTP API on 127.0.0.1:7878
cargo km openapi                               # its OpenAPI spec
cargo km --help
```

Both binaries are clients of the HTTP API (`km serve`). By default they start a server in-process; `--server <url>` uses a running one instead, e.g. `cargo km --server http://127.0.0.1:7878 results`.

The API is specified by [crates/api/openapi.json](crates/api/openapi.json) (OpenAPI 3.1), which a running server also serves:

```sh
curl -s localhost:7878/api/openapi.json | jq '.paths | keys'
```

To get plain `km` / `km-tui` commands, install them with `cargo install --path crates/kapellmeister` and `cargo install --path crates/tui`.

## Development

```sh
cargo test -p harness       # the stories as acceptance tests (over HTTP)
cargo km openapi > crates/api/openapi.json   # after API changes (a test checks it)
cargo harness fetch         # re-fetch the snapshot from a local MusicBrainz mirror; diff the result
                            # (needs MUSICBRAINZ_DATABASE_URL, e.g. in mise.local.toml; only on purpose)
```

`cargo harness` takes `--instance <name>` for test instances other than `mvp` (`testdata/<name>/`).
