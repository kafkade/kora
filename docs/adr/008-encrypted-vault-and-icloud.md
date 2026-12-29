# ADR-008: Encrypted local vault and iCloud trust boundary

## Status

Accepted requirements and ownership. Crypto/storage algorithms, key policy and
sync protocol are **not selected or implemented**. A blocking trust-design spike
must prove the design before implementation/release claims.

Since selected: the spike (spec 003) proved the design, and ADRs 011–016 record
the storage, cryptography, key, merge and shared vault format decisions. None
of it is implemented in the apps yet.

## Context

A private podcast library includes subscriptions, listening activity and possibly
bearer credentials embedded in feed URLs. CloudKit private records, TLS or
Advanced Data Protection do not alone establish the requested application-level
end-to-end encryption. The legacy plaintext TOML and title-based download paths
must not become the new app's storage.

## Decision

Encrypt private local working state, credentials, sync payloads and normal
backups. Include journals, temporary files, diagnostics and failure paths in the
threat model. Rust owns encryption/state/reconciliation logic; Apple adapters own
Keychain and transport access. Use audited implementations, not bespoke crypto.
No kora account/relay; iCloud is opt-in ciphertext transport. An authorized local
library and downloaded playback remain usable without internet/iCloud.

Before shipping, prove and document:

- Key hierarchy and separation, authenticated device onboarding, Keychain
  accessibility/synchronization/backup behavior, locked/background constraints.
- Recovery, wrong/lost keys, versioned backup/restore, rotation/revocation,
  reinstall, sign-out and Apple-account switch. Never store plaintext vault keys
  next to ciphertext or silently create a new vault on key failure.
- Stable identities, merge rules for subscriptions/queues/progress and explicit
  backward seeks, deletion tombstones and idempotent replay from offline devices.
- Local wipe versus cloud deletion versus download deletion versus device removal;
  confirmation, acknowledgement, failure/retry behavior and retention limits.
  Revocation cannot erase already-held plaintext; earlier backups, OS backups,
  disconnected devices and Apple retention need honest explanations.
- Corruption, incompatible schema, interrupted restore/sync/deletion and quota/
  pagination behavior, with no silent loss or plaintext fallback.

Downloaded audio deliberately has no second app-level cipher. Use opaque,
non-derivable filenames and keep title/path mappings only in the encrypted vault.
Specify OS-backup exclusion and file-protection policy. iOS Data Protection must
be tested for the agreed playback state; macOS permissions are not disk
encryption and FileVault is user-controlled. Readable audio/embedded tags and a
compromised unlocked device remain outside the vault's confidentiality promise.

Portable subscription OPML is the only plaintext exception. Warn and require
an informed choice for private credential-bearing URLs. It is not a full encrypted
backup and must not silently disclose secrets.

## Network and metadata limits

No kora telemetry is not anonymity. Feed/enclosure hosts and redirects observe
IP addresses, requested resources and timing. A user-directed search provider sees
queries. CloudKit sees record counts/sizes/timing despite encrypted payloads.
Never put private URLs, titles, activity, keys or secret-bearing error text into
records, paths or logs. Record unavoidable transport metadata and the limits of
the selected design rather than claiming invisible cloud storage.

## Design decisions from the trust spike

The trust-design spike (spec 003, #81) settles the design this ADR requires.
The maintainer accepted all five on 2026-12-25; device and iCloud evidence is
still to come, and a contradicting result reopens the ADR concerned:

- [ADR-011](011-vault-storage-and-cryptography.md): vault storage and
  cryptography.
- [ADR-012](012-keys-devices-and-recovery.md): keys, devices and recovery.
- [ADR-013](013-merge-rules-tombstones-and-deletion.md): merge rules,
  tombstones and deletion.
- [ADR-014](014-vault-data-protection-level.md): the vault's data protection
  level.
- [ADR-015](015-listening-privacy-and-sharing.md): listening privacy and the
  share contract.

On 2026-12-26 the maintainer accepted
[ADR-016](016-shared-vault-format.md): kora adopts the shared kafkade vault
format, which replaces the record format, backup and recovery key in ADR-011
and ADR-012 and keeps the sync key out of iCloud Keychain unless the listener
turns that on.

The [threat model](../trust/threat-model.md) states what these protect and
where protection stops.

## Consequences

R-07/R-08/R-09/R-13 and N-04 are release gates, not stretch goals.
[ADR-004](004-session-persistence-toml.md) remains historical CLI-only guidance.
No provisional plaintext app database is acceptable while encryption is "later."
The trust spike may require changing a proposed implementation before alpha;
document that decision rather than relaxing the user's protection boundary.
