# ADR-018: Encrypted library store on kafkade-core

## Status

Accepted 2026-12-29 by the maintainer, with the
[spec 006 plan](../../specs/006-encrypted-library-storage/plan.md) and its
Revision 2, which moves it to kafkade-core v0.3.0; proposed 2026-12-29 and
revised after an independent review (the plan's Revision 1, rounds 1 to 5).
Builds on [ADR-016](016-shared-vault-format.md) and
[ADR-017](017-library-core-and-storage-boundary.md) (accepted on `main`).
Amended 2026-12-31 by [spec 008](../../specs/008-kafkade-core-v0-4/spec.md)
(accepted 2026-12-31): kora is on kafkade-core v0.4.0, by tag as below; inside
its own lock it also holds the library's lease, and it decides a library that
needed a rollback in the same open. The v0.3.0 named below is the release this
decision was made on.

## Context

Spec 006 keeps kora's library on the device, always encrypted, through
kafkade-core's shared code at v0.3.0: `kafkade-crypt` for library ids and keys,
`kafkade-store` for inspecting a library's path without changing it, creating a
SQLCipher library that appears only once migrated, safely opening one and running
migrations, and `KafkadeKit` for the Keychain, file protection and the app
switcher cover. kora must contain no encryption, key derivation or key storage
code of its own, and no unencrypted way to save.

ADR-017 kept the library rules free of I/O, behind one storage trait, and said
the guard would be relaxed only for the encrypted store. Three choices outlast
this feature: where that store lives, which SQLCipher build kora links, and how
kora finds its library at launch, since Keychain items are named by a library id
the app must already know.

## Decision

- **A new crate, `kora-store`**, implements `LibraryStore` over
  `kafkade-store`, with kora's schema as a `kafkade-store` migration set. Its own
  sources reach no file, network or process: every file operation is
  kafkade-store's. `kora-library` stays free of I/O, and the conformance suite
  moves into an opt-in `conformance` module of `kora-library`, used only by tests,
  so both stores run the same suite.
- **kafkade-core by release tag**, `v0.3.0`, for Rust and Swift alike, until its
  crates are on crates.io.
- **SQLCipher from `rusqlite`'s `bundled-sqlcipher`**, on Apple's CommonCrypto in
  the apps. Linux tests link the system OpenSSL, as ADR-011 already allows; no
  OpenSSL ships in an app, and a Release check proves it.
- **Rust decides, Swift moves bytes**: Rust makes ids and keys and decides every
  launch step: a pure planner over facts Swift gathers without a key, then, with
  the key, an inspection of the library's path; Swift reads and
  writes the Keychain through `KafkadeKeychain`, the folder through
  `KafkadeProtection`, and one small plain pointer file that names the library
  and whether creating it finished.
- **Fail closed, one at a time**: kora creates a library only when there is no
  pointer and nothing in its libraries folder, or when a pointer's library has
  left no file and no key item; any other evidence of a library is opened or
  refused. A process holds an exclusive lock on a lock file from its first read
  for as long as it has the library, so two processes never create or open it
  at once; this is how kora meets the vault format's rule that the app
  serializes its launch. kora knows the library's file names only through
  kafkade-store's `LibraryPaths`, and never opens a library file outside SQLite.
- **Reusing a saved key**: after an interrupted first creation, kora reuses the
  key it saved only when its own record on this device says the creation is
  unfinished, and an inspection after the failed attempt finds none of the
  library's files, as the vault format allows. The record is the pointer marked
  `creating` and the library's folder, which is made before the key is saved and
  which device backups exclude, so a restored pointer can't pass for one
  (the plan's Q9, decided B).
- **Classify before writing**: opening inspects the library first and refuses a
  newer or foreign one before it writes, except where SQLite must first roll back
  an unfinished write, which kafkade-core v0.3.0 still can't classify without
  doing; only an accepted library is then maintained, starting with a matching
  key check before any other write, so an interrupted write can always be rolled
  back. A library with a newer key check is refused. Creating hands kafkade-store
  kora's migration set, so a library at its path is always migrated and needs no
  separate resume mode. A library reaches the app only after its pointer durably
  says it was created.
- **One library per device**, at `Application Support/kora/libraries/<id>/`,
  protected with `completeUntilFirstUserAuthentication` (ADR-014) and excluded
  from device backups; both are read back at every launch. The pointer stays in
  device backups, so a restored device can say why it starts again.

## Consequences

- `scripts/check-boundaries.py` approves a fifth active package with direct
  dependencies `kafkade-crypt`, `kafkade-store`, `kafkade-testkit` (tests only),
  `kora-feed`, `kora-library` and `rusqlite`, and keeps its no-I/O rule for it.
  `kora-ffi` gains `kora-store`.
- `cargo deny` can't see advisories for crates installed from GitHub; kora relies
  on kafkade-core's private version check until the crates move to crates.io.
- The first saved format is kafkade's vault format version 0 plus kora's data
  version 1. Version 0 is test data until kafkade-core's Phase 4 fixes it.
- Sync (#83) adds the operation log and unsubscribe markers in a later migration
  step; nothing in this store has to change shape for it.
- A key crosses UniFFI and Swift's `Data` in copies that aren't zeroed, as in
  every Swift app on the shared code; this is reported to kafkade-core.
- The pointer, a small format with its own version, and the launch lock are
  kora's own, until kafkade-core offers a shared way to find a library and to
  serialize a launch. The pointer is non-secret but correlatable metadata,
  deliberately in device backups.
- `kora-ffi`'s `Library` holds either store behind one enum; from the first
  saving build, the in-memory store is compiled only for `kora-ffi`'s own tests.

## Alternatives considered

- **The store inside `kora-library`**: breaks ADR-017's I/O rule for the rules.
- **The store inside `kora-ffi`**: ties storage to UniFFI and its tests to the
  Apple build.
- **Vendored OpenSSL for Linux tests**, as rook does: a second crypto library in
  the lock for tests only.
- **Keys in Rust through the Security framework**: kora's own key storage code,
  which FR-001 forbids.
- **Finding the library by folder name alone**: a lost folder would look like a
  first launch while its key survives, and kora would create beside it.
