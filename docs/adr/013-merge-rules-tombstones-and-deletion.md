# ADR-013: Merge rules, tombstones and deletion

## Status

Accepted 2026-12-25 by the maintainer. Proposed 2026-12-19 with the
[spec 003 plan](../../specs/003-trust-design/plan.md) (spec decisions D2 A and
D3 A). The iCloud rows of the deletion matrix (#81) are still to come; a
contradicting result reopens this ADR. Amended by
[ADR-019](019-joining-identities-across-devices.md) (accepted 2026-12-30): joins
are changes in this log, and every change applies to its identity's survivor.

## Context

Listeners edit on iPhone and Mac, often offline. Every device must reach the
same state without trusting clocks, and deletion must neither resurrect data
nor overstate what was erased (ADR-008, R-13).

## Decision

- An operation log ordered by Lamport clocks with per-type rules: furthest
  progress unless a later explicit seek; latest explicit played state; queue
  membership by the latest insert or remove and position by the latest insert
  or move; subscriptions by the latest add or remove; settings per field.
  Synced progress never starts playback.
- Tombstones are kept until every authorized device has acknowledged them, or
  90 days; a device offline longer takes a fresh snapshot instead of replaying.
- The deletion matrix separates local wipe, downloaded-audio deletion, device
  removal and cloud deletion (zone deletion behind a deletion marker), with
  what each confirms and what may survive.

## Consequences

- The rules are small enough to check exhaustively with a seeded simulator.
- Changing a rule later changes merge outcomes, so it needs a new ADR and
  simulator cases.
- The 90-day horizon is reviewed against measured record sizes.

## Evidence

Host results from `crates/kora-trust-lab` (spec 003 PR 1); device and iCloud
results are added when they exist.

- **Rules**: `merge_rules_*` cover every Story 4 scenario, including skewed
  device clocks.
- **Simulator** (`merge_simulator`): 10,000 seeded histories from two or three
  devices with partial, offline syncs, then delivery in shuffled order with
  duplicates. Every run converged to the rule table, applied directly, on every
  device, under two more permutations and after re-delivery. Breaking the
  backward-seek rule makes it fail at seed 5.
- **Horizon** (`merge_horizon_snapshot`): after compaction at the
  acknowledged horizon, an old change can't revive a removed subscription; a
  device past a forced (90-day) compaction restores a snapshot, its older
  offline changes are dropped with a notice and its newer ones replayed.
- **Deletion** (`deletion_*`): a local wipe removes the vault files and never
  reports a cloud deletion, and can be repeated; a device that has seen the
  cloud-deletion marker won't upload again without an explicit choice; an
  offline device's older edits don't revive a removed subscription or queue
  entry; deleting downloaded audio removes files and mapping entries, lists
  what failed and keeps those mappings for a retry. The iCloud rows of the
  deletion matrix are pending (spec 003 PR 3).
- **Record sizes** (`merge_record_sizes`, padded payloads):

  | Content | Plaintext | Payload |
  | --- | --- | --- |
  | 1 tombstone | 61 bytes | 1,069 bytes (1 KiB bucket) |
  | 100 tombstones | 5,704 bytes | 8,237 bytes (8 KiB bucket) |
  | Snapshot: 200 shows, 5,000 episodes | 127,725 bytes | 131,117 bytes (128 KiB bucket) |

  A large library's snapshot fits one record with room to spare, so the 90-day
  horizon costs a returning device one fetch of about 128 KiB.

## Alternatives considered

A general-purpose CRDT library for the whole library (D2 B); latest
wall-clock write (D2 C); tombstones kept forever or for 30 days (D3 B, C).
