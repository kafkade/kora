# ADR-016: The shared kafkade vault format

## Status

Accepted 2026-12-26 by the maintainer. It replaces the record format, backup
and recovery key in [ADR-011](011-vault-storage-and-cryptography.md) and
[ADR-012](012-keys-devices-and-recovery.md), and amends
[ADR-014](014-vault-data-protection-level.md). Nothing in it is built yet.
kora adopts the shared code as a pilot app in kafkade-core's
[Phase 1](https://github.com/kafkade/kafkade-core/blob/main/docs/roadmap.md#phase-1-storage-and-keys),
with backups and sync in its Phases 2 and 3.

## Context

Every kafkade app needs an encrypted library, sealed sync records, keys,
recovery and backups. [kafkade-core](https://github.com/kafkade/kafkade-core)
holds one [design](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md)
and one [vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md)
for all of them, approved by the maintainer on 2026-12-25 at version 0. Each
app approves, in that app, the accepted decisions it reopens
([kora's row](https://github.com/kafkade/kafkade-core/blob/main/docs/roadmap.md#accepted-decisions-this-reopens)).

ADR-011 and ADR-012 were accepted a day earlier with kora's own formats. No
kora library, sync record or backup exists, so nothing needs a migration.

## Decision

kora uses the shared vault format and code for its local library, sync
records, keys, recovery and backups, with the Standard key policy. The
[vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md)
is the contract; kora links to it and doesn't copy it. kora's data, merge rules
([ADR-013](013-merge-rules-tombstones-and-deletion.md)), screens and wording
stay its own. D1 to D11 below are the vault format's
[decisions](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#decisions),
not spec 003's.

### Kept

- A database key that never leaves the device, for a SQLCipher 4 library that
  opens fail-closed and is never created on open
  ([local library](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library)).
- A versioned root key for sync. Devices refuse a key older than one they have
  seen.
- A post-quantum recovery key: age with ML-KEM-768 and X25519 (D8).
- Any device can change the sync key without asking for the recovery code.
- A missing key never means a new library.
- XChaCha20-Poly1305 with HKDF-SHA256, and padding in powers of two up to
  512 KiB.

### Changed

- **The sync key isn't in iCloud Keychain by default** (D9). It stays on the
  device, even with sync on. A second device joins by scanning or typing the
  recovery code, or by scanning a
  [device QR code](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#device-qr-code)
  from a device already set up (D10). Keeping the key in iCloud Keychain is a
  choice the listener turns on, after kora explains what it means
  ([the key item](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#standard-the-key-item)).
- **A shorter recovery code**: 30 characters with a typo check (D2), instead
  of the age secret-key string
  ([the code](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#the-code)).
  kora makes it when sync is turned on, and the listener types it back. It is
  optional only if the listener turns on iCloud Keychain.
- **Shared sealed records** replace kora's envelope. They are also bound to
  the app, the library and a generation, and their names are calculated
  instead of random
  ([sealed record](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#sealed-record)).
- **No key is derived for backups, and none exists before sync is on.** The
  root key is made when sync is turned on
  ([keys](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#keys)).
- **Backups are age with a passphrase** (scrypt), holding a restricted tar
  archive (D4). They never contain keys or recovery codes, and a restored
  library starts with new keys and no link to sync
  ([backup file](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#backup-file)).
- **Encryption at rest is always on**, with no setting to turn it off.
  Subscription OPML is kora's only unencrypted copy, made only when the
  listener chooses it, after a warning
  ([encryption is always on](https://github.com/kafkade/kafkade-core/blob/main/docs/design.md#encryption-is-always-on)).
- **Removing a device changes the sync key.** A device that already belongs to
  the library asks before it accepts a new key from the recovery code
  ([did you change the key?](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#did-you-change-the-key)).

## Consequences

- By default, someone who takes over the Apple account and its iCloud Keychain
  still needs the recovery code or a device. ADR-012's accepted residual risk
  applies only if the listener turns on iCloud Keychain.
- A second device takes one more step: the recovery code or a device QR code.
- A removed device is excluded from data written after the key change. With
  iCloud Keychain on, only once it has also left that Keychain.
- Spec 003's host results for kora's own envelope, golden vectors, key check
  and recovery envelope stay as prototype evidence. They don't freeze the
  shared format; kafkade-core's test vectors will. The outside review of the
  format is in kafkade-core's Phase 4, not a kora-only review.
- Until kafkade-core's Phase 4 fixes the format at version 1, anything written
  in it is test data only
  ([versions](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#versions)).
- #82 (vault), #83 (sync), #84 (backup) and the shared part of #85 (deletion)
  wait for the shared code.
- A change to any of this is a change to the shared format, made in
  kafkade-core with the maintainer's approval.

## Alternatives considered

Keeping kora's own formats from ADR-011 and ADR-012, with the key in iCloud
Keychain by default (spec 003 D1 C): a second device joins with no ceremony,
but kora would build and review alone what six other apps also need.
