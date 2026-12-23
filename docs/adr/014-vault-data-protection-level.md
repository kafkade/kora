# ADR-014: Data protection level for the vault

## Status

Proposed 2026-12-19 with the [spec 003 plan](../../specs/003-trust-design/plan.md)
(spec decision D4 C). **Decision pending measurement**: the trust spike (#81)
records locked-playback results for every candidate level, then this ADR is
completed and the maintainer accepts or rejects it.

## Context

Podcast playback continues with the iPhone locked, and progress must be saved
then. Stronger file protection makes files unreadable while locked.

## Decision (expected, to be confirmed by measurement)

The vault and its key use `completeUntilFirstUserAuthentication` and
`AfterFirstUnlock(ThisDeviceOnly)`: readable from the first unlock after a
restart, so locked playback can save progress. The candidates `complete` and
`completeUnlessOpen` are measured too, and the results recorded here.

## Consequences

- The vault is protected against attacks that involve a restart, not against
  a device that has been unlocked since restart; the threat model says so.
- Synchronized keys can't use `ThisDeviceOnly`, so the root key uses
  `AfterFirstUnlock` once sync is on.

## Alternatives considered

`complete` with a separate encrypted holding area for locked writes (D4 B);
`completeUnlessOpen`, depending on how SQLite reopens journal files.
