# kora-library

The podcast library's rules for kora: shows, episodes, refresh, Up Next, played
state, resume and search ([spec 004](../../specs/004-podcast-library/spec.md),
[ADR-017](../../docs/adr/017-library-core-and-storage-boundary.md)).

## What it owns

- **Rules, not storage or I/O.** The crate does no file, network or process
  access, reads no clock, plays nothing and logs nothing. Callers hand it feed
  and OPML bytes they retrieved, and the positions a player reports.
  `scripts/check-boundaries.py` rejects file, network and process access in its
  sources.
- **IDs from the caller.** New shows and episodes take 16-byte IDs from the
  caller's `IdSource` ([ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md));
  the library never makes one, and refuses an ID already in use.
- **One storage trait.** `LibraryStore` is the only way library data is read or
  changed. Every action reads and plans, then commits one batch: an error leaves
  the library unchanged, and an action that would change nothing commits
  nothing. Listener actions become
  [ADR-013](../../docs/adr/013-merge-rules-tombstones-and-deletion.md)
  operations numbered by a local counter; Up Next positions are fractional index
  strings, so a move changes one entry.
- **Shared parsing.** Feed parsing, episode matching (ADR-009) and the OPML
  reader and writer come from `kora-feed`.

## Stores

`MemoryStore` keeps everything in memory and nothing after it's dropped: the
reference the conformance suite and the sequence model check against, and the
store of `kora-ffi`'s fault test. No unencrypted saving may exist, including in
tests (FR-010). A fault while committing closes it, and every later call
reports `Unavailable`; a fault while planning changes nothing. The apps keep
their library in the encrypted store, `kora-store` (spec 006), which passes the
same conformance suite; no app build links the in-memory store as a backend.

## Contracts and tests

- [Library rules](../../specs/004-podcast-library/contracts/library-rules.md):
  `tests/rules.rs`, `tests/refresh.rs`, `tests/subscriptions.rs`,
  `tests/search.rs`.
- [Storage boundary](../../specs/004-podcast-library/contracts/storage.md): the
  suite lives in the `conformance` module, behind the opt-in `conformance`
  feature, so every store runs it; only dev-dependencies enable it, including
  this crate's own, so every test run keeps it. `tests/store_conformance.rs`
  runs it over `MemoryStore` and, as a test of the wrapper itself, a test-only
  wrapper that fails or panics on request. Each store
  supplies its own fault for the closed-failure test: `MemoryStore`'s comes from
  the `fault-injection` feature, which tests enable
  (`cargo test --all-features`) and apps must not, so without it that one test
  is reported as ignored.
- `tests/sequences.rs` compares 10,000 seeded sequences of actions with a
  separate model in the `conformance` module after every action, and prints a
  failing seed. Every tenth seed runs up to 200 actions and the others up to
  50, to keep a debug run to seconds.

`kora-ffi`'s `Library` exposes the library to the apps, over the encrypted
store.
