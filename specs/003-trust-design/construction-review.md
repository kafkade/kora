# Construction review brief

A focused review of how kora uses its cryptographic primitives, required
before sync ships (#83). The primitives have published vectors and, for
ChaCha20-Poly1305, an early audit ([research R2](research.md)); nothing
reviews kora's own construction. The reviewer is the maintainer, a second
model or an external reviewer; record who and the outcome in the plan's
Verification table ("Construction review").

## What to review

| Area | Code | Questions |
| --- | --- | --- |
| Record envelope | `crates/kora-trust-lab/src/envelope.rs` | Is the header fully authenticated? Does the associated data (`recordName ‖ kind ‖ format ‖ rk_version`) bind everything a swap could exploit, and is the fixed-length UUID enough to keep it unambiguous? Are length, padding and bucket checks complete and constant in what they reveal? |
| Nonces | `envelope::seal`, `vault::write_keycheck` | Random 192-bit nonces from `getrandom` for every seal; is the fixed-nonce test hook (`seal_with_nonce`, `seal_raw_for_vectors`) unreachable from the UniFFI surface? |
| Key derivation | `keys::derive`, `vault::keycheck_cipher`, `keys::recovery_record_key` | HKDF-SHA256 with no salt and distinct `info` labels (`kora/sync/v1`, `kora/backup/v1`, `kora/vault-check/v1`, `kora/recovery-record/v1`). Is the lack of salt acceptable for uniformly random input keys? Is deriving the recovery record's outer key from the public recipient sound, given the recipient is stored only inside encrypted records? |
| Key check | `vault.rs` (`<vault>.keycheck`) | Does the tag reveal anything useful about the vault key? Is it a usable key oracle? |
| Rollback | `keys::KeyRing::open`, `keys::unwrap_root`, `envelope::open` | Pins apply to registry and recovery-envelope records and received root keys, not data records (plan Revisions 2). Is that enough against a CloudKit operator replaying old records? |
| Recovery | `keys::wrap_root`, `keys::unwrap_root` | age post-quantum hybrid recipients (ML-KEM-768 with X25519; plan Revisions 4). Is the inner version check sufficient? Is deriving the outer key from a public recipient still sound with a hybrid recipient? |
| SQLCipher keying | `vault::keyed` | Raw-key `PRAGMA key`, provider and version checks, read-only probe before read-write open. Does the key string linger in memory beyond what SQLCipher itself holds? |

## Evidence to start from

- `cargo test -p kora-trust-lab --locked` (all host tests).
- `crates/kora-trust-lab/tests/vectors/` (primitive and golden vectors).
- [contracts/sync-record.md](contracts/sync-record.md),
  [contracts/key-lifecycle.md](contracts/key-lifecycle.md) and the plan's
  Revisions.

## Outcome

Pending: the maintainer names the reviewer. Findings become plan revisions or
ADR changes before #83.
