# kora-trust-lab

The trust-design prototype for [spec 003](../../specs/003-trust-design/spec.md)
(#81). It proves the vault, key, merge, deletion and sharing design on host
and, through the development harness `apple/TrustLab`, on a real iPhone and
Mac. **It never ships**: the boundary guard stops every other package from
depending on it, and `scripts/apple.py test` checks that the Release apps
contain none of its symbols (FR-023). #82 decides what of it to keep (D5).

All data is synthetic. Never point it at a real library, feed or key.

## Modules

| Module | Proves | Tests |
| --- | --- | --- |
| `vault` | SQLCipher vault that opens without creating, refuses unless SQLCipher is active with the expected provider, reports `unavailable` or `damaged` without changing a byte, keeps temporary storage in memory, and leaves only ciphertext after a crash | `tests/vault.rs` |
| `keys` | HKDF derivations, root-key rotation with older versions still readable, rollback pins, the age recovery envelope, and device removal with root-key rotation | `tests/keys.rs` |
| `envelope` | The sync record envelope: XChaCha20-Poly1305, associated data binding the record, padding buckets, rejection of tampering, swapping, truncation, unknown formats and rollback | `tests/envelope.rs` |
| `merge` | Lamport-ordered merge rules, fractional queue indexes, tombstone compaction and snapshot restore; joins of two identities for one show or episode, which resolve to the lowest and combine state by the same rules (spec 007, ADR-019) | `tests/merge.rs`, `tests/merge_simulator.rs` |
| `share` | The share payload: titles, the publisher's public link only if not private, and the position only when chosen | `tests/share.rs` |
| `scan` | Sentinel search over a directory tree (bytes, UTF-8, UTF-16, file names); `scripts/trust_scan.py` applies the same rules | `tests/scan.rs` |
| `exports` | The UniFFI surface for the harness; every export returns `Result` and errors carry no text | `tests/exports.rs` |

`tests/vectors.rs` checks the exact crate versions against RFC 8439, the
XChaCha20-Poly1305 draft, RFC 5869 and Wycheproof, and freezes kora's own format
with golden vectors ([sources](tests/vectors/README.md)).

## Commands

```sh
cargo test -p kora-trust-lab --locked
KORA_MERGE_SEED=42 cargo test -p kora-trust-lab --test merge_simulator merge_simulator
KORA_MERGE_SEED=42 cargo test -p kora-trust-lab --test merge_simulator merge_simulator_joins
python3 scripts/trust_scan.py <directory> specs/003-trust-design/sentinels.txt
```

The simulator runs 10,000 seeded histories by default (`KORA_MERGE_SEEDS`
changes the count); a failure names its seed so it can be replayed.
`merge_simulator_joins` adds a hidden catalogue of shows and episodes that two
or three devices find separately, recognizes matches with
`kora_feed::identity::match_known`, and checks spec 007's properties P1 to P6
against an oracle that knows which catalogue entry each identity stands for. The
`join_` tests are its fixtures, each in 24 delivery orders.

## Design notes

- The vault keeps a small `<vault>.keycheck` file: an AEAD tag under a key
  derived from the vault key, so a wrong key (`unavailable`) can be told apart
  from damage (`damaged`). It holds no usable key.
- The rollback pin applies to records that carry key state (device registry,
  recovery envelope) and to root keys received from iCloud Keychain; data
  records sealed under an older root key stay readable.
- The recovery envelope's outer layer is keyed from the recovery recipient, so
  a device that lost everything can open it with only the recovery key.

- The recovery key is an age post-quantum hybrid identity (ML-KEM-768 with
  X25519); classic X25519 identities are refused.

The maintainer accepted these, recorded in the spec 003 plan's Revisions, on
2026-12-25.
