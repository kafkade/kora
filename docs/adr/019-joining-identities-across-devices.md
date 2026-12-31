# ADR-019: Joining identities across devices

## Status

Accepted 2026-12-30 by the maintainer, after the evidence below. Proposed
2026-12-30 with the [spec 007 plan](../../specs/007-cross-device-identity/plan.md)
(issue #105; spec decisions D1 to D5 as option A). Amends
[ADR-009](009-podcast-identity-and-reconciliation.md) and
[ADR-013](013-merge-rules-tombstones-and-deletion.md).

## Context

ADR-009 makes show and episode identities random and allocated on the device that
first sees them. ADR-013 merges sync's changes by identity. When two devices each
find the same new episode, or each add the same show, they allocate different
identities for it; merged by identity, the listener would see it twice, with
progress, played state and Up Next split between the copies. Neither ADR says how
two identities for one show or episode become one. The saved library (spec 006)
fixes its format before sync exists, so whatever joining needs must be in that
format from the start.

## Decision

- **Identities may be joined.** They stay random and allocated by kora; none is
  derived from source data.
- **Recognition** uses the rules a refresh already uses. Two shows are one when an
  address of each is equivalent, or they share a `podcast:guid`. Two episodes are
  one only within one show (or two joined shows), by ADR-009's tiers applied
  between the two devices' stored details; an ambiguous candidate matches nothing.
- **A device records each match it finds as a `Join` change** in ADR-013's log,
  after a refresh or when it learns of another device's show or episode. Every
  device accepts every `Join` as made.
- **The survivor of a set of joined identities is the lowest identity.** Joins are
  a grow-only set; resolution is "lowest in the component", so every device reaches
  the same survivor in any order, chains included.
- **Every change is applied to its identity's survivor.** State combines by
  ADR-013's rules over both identities' changes, as if they had always been one.
- **Replaced identities are kept for the life of the library**, so late changes
  under them always resolve.
- **Sync shares the matching details** (addresses, `podcast:guid`, episode keys)
  only inside its end-to-end encryption.
- **The saved library holds joins from its first format**: a table of replaced
  identities and their survivors, and an episode's show may change only through a
  show join (spec 006 migration step 1).

## Consequences

- Devices converge without coordination, and a duplicate the rules can match
  appears once after sync.
- A join is final. A rare join one device made and another wouldn't have is kept,
  because devices disagreeing would be worse; only certain matches are made.
- Feeds without stable details still give two entries for one episode across
  devices, as ADR-009 already accepts on one device.
- Changing the recognition rules or the survivor rule later changes merge outcomes:
  it needs a new ADR and simulator cases.
- No identity in a saved library ever has to be migrated for sync.

## Evidence

Host results from `crates/kora-trust-lab`'s merge simulator, extended by spec 007
(macOS 27.3, Apple Silicon, Rust 1.100.1, 2026-12-30):

- `merge_simulator_joins`, 10,000 seeds (the default): seeded histories from two
  or three devices that find shows and episodes separately, with partial syncs,
  changes under identities replaced meanwhile, and shuffled final delivery with
  duplicates. Properties P1 to P6 held for every seed. A release run of 100,000
  seeds passed in 8.89 s: 130,287 show joins, 259,377 episode joins, 277,879
  matchable entries found more than once and joined, 100,479 unmatchable ones kept
  apart.
- Sixteen `join_` fixtures, each in 24 delivery orders: the three matching tiers,
  shows through equivalent addresses and through `podcast:guid` with different
  private addresses, removed then added again, a re-find through an absorbed
  address, a chain across three devices, a late change under a replaced identity,
  one match found on two devices, a snapshot restored after a join, and four
  ambiguous cases that stay apart.
- `kora_feed::identity::match_known` agrees with `reconcile` on its ten refresh
  fixtures and is symmetric.
- Mutation checks: skipping episode recognition fails P2, joining by title alone
  fails P3, and keeping the survivor's value on a join instead of the later one
  fails P1.

Results are recorded in the spec 007 plan's Verification table.

## Alternatives considered

Shared identities derived from source data (spec D1 B: reverses ADR-009, and
episodes would still need matching); showing duplicates as one in lists only (D1 C:
state stays split); recognizing only at refresh (D2 B: devices that don't refresh
keep duplicates); dropping replaced identities at the tombstone horizon (D3 B);
building joining code ahead of sync (D5 B).
