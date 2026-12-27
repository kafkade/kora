# ADR-012: Keys, devices and recovery

## Status

Accepted 2026-12-25 by the maintainer, with the spec 003 plan's Revisions.
Proposed 2026-12-19 with the [spec 003 plan](../../specs/003-trust-design/plan.md)
(spec decision D1 C). The device and iCloud walk-through of the trust spike
(#81) is still to come; a contradicting result reopens this ADR.

**Partly superseded on 2026-12-26 by
[ADR-016](016-shared-vault-format.md)**, which the maintainer accepted: kora
adopts the shared
[kafkade vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#keys)
with the Standard key policy.

- Kept: a device-only key for the local library; a versioned root key; a
  post-quantum recovery key; key changes without the recovery code; refusing
  older keys; a missing key never means a new library; losing every device and
  every recovery means is permanent.
- Changed: the root key is made when sync is turned on, and stays on the
  device by default. It goes into iCloud Keychain only if the listener turns
  that on. A second device joins with the recovery code or a device QR code
  from a device already set up. The recovery code is 30 characters with a typo
  check, made when sync is turned on. No key is derived for backups. The
  accepted residual risk below applies only with iCloud Keychain on.

The original decision follows.

## Context

kora has no account and no server. The listener's devices must share a vault
key without either, survive device loss, and let a removed device be excluded,
while the local library keeps working without iCloud.

## Decision

- A **device local key** (Keychain, `ThisDeviceOnly`) encrypts each device's
  own vault and never leaves it, so iCloud sign-out or an account switch never
  locks the local library.
- A versioned **root key** (Keychain) is the root of everything that leaves the
  device: device-only while sync is off, synchronized through iCloud Keychain
  once the listener turns sync on. Sync and backup keys are derived from it.
- An optional **recovery key** (an age post-quantum hybrid identity,
  ML-KEM-768 with X25519) is shown to the listener once;
  only its public recipient is kept, so any device can re-wrap a rotated root
  key into the recovery envelope.
- **Removing a device** rotates the root key and the envelope. Because iCloud
  Keychain delivers keys to every device in the listener's iCloud Keychain, the
  removed device is excluded only once it has also left that iCloud Keychain
  (removed from the Apple account or signed out); kora tells the listener so.
- Each device **pins** the highest root-key and recovery-envelope versions it
  has seen and never accepts an older one, so a controlled CloudKit can't roll
  keys back (as ldgr pins its header).
- Losing every device and every recovery means is permanent, and kora says so.

## Consequences

- Second devices join with no ceremony when iCloud Keychain is on; without it,
  they need the recovery key.
- **Accepted residual risk**: unlike ldgr, which only ever syncs
  password-wrapped keys, kora's root key sits in iCloud Keychain usable as is.
  Someone who takes over the listener's Apple account and iCloud Keychain can
  decrypt the synced library. This is the price of no master password; the
  maintainer accepted it with that comparison on 2026-12-19, and the threat
  model states it plainly.
- Changing the hierarchy after vaults exist needs a migration and a new ADR.

## Alternatives considered

Per-device keys with explicit approval and a mandatory recovery key (D1 B:
stronger against account takeover, heavier setup, lost key means lost data);
keychain sync only with no recovery key (D1 A: no path without iCloud Keychain).
