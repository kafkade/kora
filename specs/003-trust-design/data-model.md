# Data model: Trust design

Values the prototype stores or exchanges. Persisted formats here are
**prototype formats**: versioned, synthetic data only, and not promised to #82.
The production vault decides what to keep (D5). Key material is described in
[contracts/key-lifecycle.md](contracts/key-lifecycle.md); merge semantics in
[contracts/merge-rules.md](contracts/merge-rules.md).

## Vault

| Field | Rule |
| --- | --- |
| `format_version` | Integer, starts at 1; an unknown version fails closed |
| `vault_id` | Random 128-bit ID, never derived from data |
| `device_id` | This device's random 128-bit ID |
| `clock` | This device's Lamport counter (u64), persisted in the same transaction as the changes it orders |
| `rk_version` | Current root-key version known to this device |
| `pinned_rk_version`, `pinned_envelope_version` | Highest versions ever seen; also mirrored in a device-only Keychain attribute; older ones are refused (rollback protection) |
| `horizon` | Highest clock acknowledged by every authorized device (tombstone horizon) |

State machine (FR-006, FR-007):

```text
absent ──create (explicit)──▶ open ◀──unlock── locked
                               │                  ▲
                               ├──key missing/wrong──▶ unavailable (ciphertext untouched)
                               └──integrity failure──▶ damaged (preserved, read-only)
```

`absent` is reached only when no vault file exists; `unavailable` and
`damaged` never transition to `absent` or `open` without the right key or an
explicit, confirmed recovery.

## Keys (summary; full table in the key lifecycle contract)

| Entity | Fields | Rules |
| --- | --- | --- |
| `DeviceLocalKey` | 32 random bytes | Keychain, `…ThisDeviceOnly` (accessibility per D4); SQLCipher key; never synchronized |
| `RootKey` | `version: u32`, 32 random bytes | Keychain; device-only while sync is off, synchronizable once on (D1 C) |
| `SyncKey`, `BackupKey` | derived, never stored | `HKDF-SHA256(RootKey, info = "kora/sync/v1" or "kora/backup/v1")` |
| `RecoveryRecipient` | age post-quantum hybrid (ML-KEM-768 + X25519) public key, `age1pq1…` | Stored only inside encrypted records |
| `RecoveryEnvelope` | `rk_version`, age ciphertext of `RootKey` | One current envelope per `rk_version` |

## Device

| Field | Rule |
| --- | --- |
| `device_id` | Random 128-bit |
| `name` | Listener-visible label; stored only inside encrypted records |
| `state` | `authorized` → `removed`; `removed` is final for that ID |
| `last_applied_clock` | For tombstone horizon (R6) |
| `added_at_clock`, `removed_at_clock` | Lamport clocks, not wall time |

## Change (sync operation)

Every change has `id` (random 128-bit), `clock` `(counter: u64, device_id)`,
and one `op`:

| `op` | Fields |
| --- | --- |
| `Subscribe` / `Unsubscribe` | `show_id` |
| `SetShowSetting` | `show_id`, `field` (enumerated), `value` |
| `Advance` | `episode_id`, `position_ms` |
| `Seek` | `episode_id`, `position_ms` (explicit, including backward) |
| `MarkPlayed` / `MarkUnplayed` | `episode_id` (explicit) |
| `QueueInsert` / `QueueMove` | `episode_id`, `index` (fractional index string) |
| `QueueRemove` | `episode_id` |

IDs follow ADR-009 (opaque, caller-allocated). Applying a change twice is a
no-op (`id` set).

## Tombstone

`target` (subscription, queue entry or device), `clock`, and acknowledgment
state. Dropped when `clock ≤ horizon` or after 90 days (D3 A, R6).

## SyncRecord (CloudKit)

`recordName` random UUID; `kind` small integer; `payload` envelope bytes
(version, `rk_version`, nonce, ciphertext). The plaintext inside is
`length (u32) ‖ content ‖ zero padding` up to a power-of-two bucket from 1 KiB
to 512 KiB. Details and the visible-metadata list:
[contracts/sync-record.md](contracts/sync-record.md).

## Share

| Field | Rule |
| --- | --- |
| `show_title` | Required |
| `episode_title` | Present when sharing an episode |
| `public_link` | The publisher's item or channel link, only if not flagged private; otherwise absent |
| `position_text` | Present only when the listener chose it for this share (for example "at 12:34") |

No other field exists. See [contracts/share-contract.md](contracts/share-contract.md).

## Exposure (threat model entry)

`observer` (feed host, redirector, directory, Apple, share recipient,
publisher), `learns` (what), `when`, `kora_telemetry: false` always, and
`mitigation_or_limit`.
