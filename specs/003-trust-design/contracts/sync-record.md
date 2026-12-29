# Contract: sync records (FR-021)

The only things kora writes to iCloud. Prototype format, versioned.

Superseded for the apps on 2026-12-26 by
[ADR-016](../../../docs/adr/016-shared-vault-format.md) (plan Revision 5): they
will use the shared kafkade
[sealed record](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#sealed-record).
This contract describes the prototype.

## Container and zone

- Container `iCloud.com.kafkade.kora`, private database, development
  environment for the spike.
- One custom zone, `kora`, so changes can be fetched incrementally and the
  zone deleted in one call (cloud deletion, [deletion matrix](deletion-matrix.md)).

## Record

| Field | Type | Content |
| --- | --- | --- |
| `recordName` | String | Random UUID; never derived from data |
| `recordType` | — | `K` (the only type) |
| `kind` | Int64 | 1 change batch, 2 snapshot, 3 device registry, 4 recovery envelope, 5 tombstone batch |
| `payload` | Bytes | Envelope: `format (1 byte) ‖ rk_version (u32) ‖ nonce (24 bytes) ‖ ciphertext+tag`; associated data = `recordName ‖ kind ‖ format ‖ rk_version`. The plaintext is `length (u32) ‖ content ‖ zero padding` to a power-of-two bucket from 1 KiB to 512 KiB; readers check the length fits the bucket. A change that can't fit 512 KiB is split at change boundaries |

Kind 4's ciphertext is the age envelope (research R3) inside the same
outer layout, so every record looks alike.

No `encryptedValues`, `CKReference`, `CKAsset`, title, address, episode ID,
position or key appears outside `payload`.

## What Apple can see

Listed in the threat model as unavoidable metadata (FR-002):

- That the account uses kora's container, and the zone name.
- The number of records, their padded size bucket, and creation and
  modification times (CloudKit system fields), hence roughly when and how much
  the listener changes. Padding hides exact sizes, not counts or timing.
- Each record's `kind`.
- The account's devices interacting with CloudKit, and their network addresses
  and timing.

SC-006 checks real records for sentinel values in every visible field.

## Rollback

A device refuses any record whose `rk_version`, or any recovery envelope whose
version, is below its pinned versions ([key lifecycle](key-lifecycle.md)). A
device that has never synced has no pin, so it can't detect a rollback; the
threat model records that.
