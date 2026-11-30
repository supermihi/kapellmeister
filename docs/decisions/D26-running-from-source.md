---
title: "Running from source: cargo aliases + `KM_DB`; harness is test-data tooling"
area: process
status: accepted
summary: Run from source via cargo aliases and KM_DB; harness is test-data tooling only.
---

`cargo km …` / `cargo tui …` run the binaries from source; the committed `.envrc` sets `KM_DB` to the `mvp` instance and sources the untracked `.envrc.local` for overrides; `--db` wins per call. `cargo harness` only does `fetch` and `rebuild`.
**Rejected:** `cargo harness km|tui` wrappers: a third entry point that only injected a `--db` path.
**Why:** the default database lives in the environment: the dev checkout defaults to the test instance, installed binaries will default to the personal collection (data dir, decided with ingestion), never the test data.
