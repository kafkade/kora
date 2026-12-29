# ADR-017: Library core and storage boundary

## Status

Accepted 2026-12-28 by the maintainer, with the
[spec 004 plan](../../specs/004-podcast-library/plan.md); proposed 2026-12-25.
kafkade-core has since released v0.2.1, the shared storage that Stage 2 (#82)
builds on. Amends one rule of
[ADR-010](010-apple-app-foundation.md): "exports hold no state between calls".

## Context

The library (#78) is kora's first durable state. AGENTS.md assigns its rules to
Rust. Encrypted storage (#82) is paused until `kafkade-core` has a release, and
kora must never contain an unencrypted way to save. The rules and screens are
built first, over memory, and must not change when saving arrives.

ADR-010 allows only stateless exports, so that a fault can't corrupt anything for
the next call. A library must hold state between calls, so that guarantee needs
another basis.

## Decision

- **A new crate, `kora-library`**, holds the library rules. It depends on
  `kora-feed` and does no I/O: no files, network, clock or randomness. New IDs
  come from its caller.
- **One storage trait**, `LibraryStore`, is the only way to read or change library
  data. It has queries and one write operation, `commit(batch)`, which applies
  everything or nothing. Stage 1 has one implementation, in memory. Its behaviour is
  defined by a test suite that every implementation must pass.
- **One stateful export**, a `Library` object in `kora-ffi`. Every constructor and
  method still returns `Result`. The free functions stay stateless.
- **Fault safety by order of work**: a change first reads and plans, then commits a
  complete batch. A panic while planning changes nothing, and later calls work. A
  panic inside `commit` makes every later call fail with `LibraryUnavailable`; kora
  never continues with a half-applied change.
- **Listener actions are ADR-013 operations**, numbered by a local counter. The
  library stores the values ADR-013's rules need to merge later.

## Consequences

- Encrypted storage arrives as a second implementation of the trait, with no change
  to the rules or screens.
- The trait has queries because loading a whole library at every launch would be
  slow once it's encrypted on disk.
- The binding check must also cover object methods and constructors; today it covers
  only top-level functions.
- `scripts/check-boundaries.py` approves the crate and rejects file, network and
  process access in it. The guard is relaxed only for the encrypted store.
- The rules are written again in `kora-library`, not taken from
  `kora-trust-lab`, which must never reach the apps.

## Alternatives considered

- **Keep exports stateless and pass the library in and out**: copies the whole
  library across the boundary for each action, and puts the durable state in Swift.
- **Put the rules in `kora-ffi`**: ties them to UniFFI, against ADR-007's separation.
- **Put them in `kora-feed`**: AGENTS.md forbids persisted listening state there.
- **A store that only loads and saves everything**: simpler now, but costs a full
  decrypt at launch and a full write per change.
- **Plain SQLite until #82**: an unencrypted library, which is ruled out.
