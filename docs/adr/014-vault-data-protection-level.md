# ADR-014: Data protection level for the vault

## Status

Accepted 2026-12-25 by the maintainer, ahead of measurement: the expected
level below is adopted. Proposed 2026-12-19 with the
[spec 003 plan](../../specs/003-trust-design/plan.md) (spec decision D4 C). The
trust spike (#81) still records locked-playback results for every candidate
level on a physical iPhone; they are added here, and a result that contradicts
this choice reopens the ADR.

## Context

Podcast playback continues with the iPhone locked, and progress must be saved
then. Stronger file protection makes files unreadable while locked.

## Decision (to be confirmed by measurement)

The vault and its key use `completeUntilFirstUserAuthentication` and
`AfterFirstUnlock(ThisDeviceOnly)`: readable from the first unlock after a
restart, so locked playback can save progress. The candidates `complete` and
`completeUnlessOpen` are measured too, and the results recorded here.

## Consequences

- The vault is protected against attacks that involve a restart, not against
  a device that has been unlocked since restart; the threat model says so.
- Synchronized keys can't use `ThisDeviceOnly`, so the root key uses
  `AfterFirstUnlock` once sync is on. Amended 2026-12-26 by
  [ADR-016](016-shared-vault-format.md): the root key is synchronized only if
  the listener turns on iCloud Keychain, and only then needs
  `AfterFirstUnlock`.

## Alternatives considered

`complete` with a separate encrypted holding area for locked writes (D4 B);
`completeUnlessOpen`, depending on how SQLite reopens journal files.
