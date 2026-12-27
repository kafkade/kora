# ADR-011: Vault storage and cryptography

## Status

Accepted 2026-12-25 by the maintainer, with the spec 003 plan's Revisions
(including the post-quantum recovery key). Proposed 2026-12-19 with the
[spec 003 plan](../../specs/003-trust-design/plan.md). Device evidence from the
trust spike (#81) is still to come; a contradicting result reopens this ADR.

**Partly superseded on 2026-12-26 by
[ADR-016](016-shared-vault-format.md)**, which the maintainer accepted: kora
adopts the shared
[kafkade vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md).

- Kept: the SQLCipher 4 local vault with a raw random key, opened fail-closed
  and never created on open; XChaCha20-Poly1305 with HKDF-SHA256 and
  power-of-two padding; age's post-quantum recipient for recovery.
- Replaced: kora's sync record envelope, by the shared
  [sealed record](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#sealed-record),
  which also binds the app, library and generation and calculates record
  names; kora's key-check file, by the shared
  [key check](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library);
  and backups, which become age with a passphrase (scrypt) holding a
  restricted tar archive
  ([backup file](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#backup-file)).
- The golden vectors and evidence below describe the spec 003 prototype, not
  the shared format. The original decision follows.

## Context

ADR-008 requires private state, sync payloads and backups to be encrypted with
audited implementations and no bespoke cryptography, including journals,
temporary and failure files. AGENTS.md assigns cryptography to Rust.

## Decision

- **Local vault**: SQLCipher 4 via `rusqlite` with `bundled-sqlcipher`. On
  Apple platforms it uses CommonCrypto (Apple's validated corecrypto), so no
  OpenSSL ships in the apps (as ldgr and toku do). Raw random 256-bit key,
  temporary storage in memory, WAL journal (encrypted by SQLCipher), and never
  create-if-missing on open. Every open fails closed unless SQLCipher is active
  with the expected provider and the key reads a page. `cipher_memory_security`
  is kept only if its measured cost on iPhone is acceptable.
- **Sync records and derived keys**: RustCrypto `chacha20poly1305`
  (XChaCha20-Poly1305, random nonces) with `hkdf`/`sha2`, in a fixed versioned
  envelope whose associated data binds record identity and type, with the
  plaintext padded to power-of-two size buckets. kora differs from its siblings'
  AES-GCM deliberately: 192-bit random nonces need no per-key message budget.
- **Evidence**: the exact crate versions are tested against RFC 8439, the
  XChaCha20-Poly1305 draft and Wycheproof vectors; golden format vectors
  (valid and invalid) freeze kora's envelope and derivations; and kora's
  construction gets a focused review before sync ships (#83).
- **Recovery envelope and backups**: age via the `age` crate, with its
  post-quantum hybrid recipients (ML-KEM-768 with X25519, `age::pq`), because a
  recovery envelope may sit in iCloud for years (harvest now, decrypt later).
  Classic X25519 identities aren't accepted as kora recovery keys.

## Consequences

- Assurance is stated precisely. NCC Group reviewed RustCrypto's
  ChaCha20-Poly1305 (and AES-GCM) for MobileCoin in 2019-2020: five
  person-days, correctness and timing, no vulnerabilities found; it reviewed
  early-2020 code, not version 0.11, and may not have covered XChaCha20.
  SQLCipher and age have no public third-party audit found, and are relied on
  as widely deployed, publicly specified designs on audited primitives. No
  audit covers kora's own construction, hence the vectors and review above.
- Linux host tests link the system OpenSSL for SQLCipher; shipped apps don't.
- `deny.toml` may need licence exceptions for the bundled SQLCipher source and
  build-time advisory ignores through `age`, each judged for kora on its own
  (not copied from rook) and recorded with a reason.

## Evidence

Host results from `crates/kora-trust-lab` (spec 003 PR 1) and the iOS 27.0
simulator; device results are added when they exist.

- **Versions tested**: `rusqlite` 0.44.0 with `libsqlite3-sys` 0.41.0 and
  SQLCipher 4.21.0 (SQLite 3.54.1), `chacha20poly1305` 0.11.0, `hkdf` 0.13.0,
  `sha2` 0.11.3, `zeroize` 1.9.2, `age` 0.13.0 (`Cargo.lock`).
- **Vectors** (`vectors_*`): RFC 8439 §2.8.2, draft-irtf-cfrg-xchacha-03
  §A.3.1, RFC 5869 cases 1 to 3, and every Wycheproof case for
  ChaCha20-Poly1305 (325) and XChaCha20-Poly1305 (315) at commit `cb2308fa`
  pass; the golden vectors freeze the envelope, padding and derivations, and
  six invalid ones are refused.
- **Vault** (`vault_*`): on macOS `cipher_provider` is `commoncrypto`. A
  missing, wrong, truncated or altered vault, or a plain SQLite file at its
  path, is refused without creating a vault or changing a byte. Temporary
  storage stays in memory, and a scripted session with a simulated crash
  leaves no sentinel in any file. The iOS simulator run of the harness gives
  the same results for the sentinel scan and every key-failure case.
- **`cipher_memory_security`**: on the iOS simulator, open, 1,000 writes and a
  sorted query took about 3, 3.7 and 1.4 ms with it on, and 2.7, 2.8 and
  1.2 ms with it off. The decision waits for iPhone measurements.
- **Linux**: the host tests link the system OpenSSL; they run in the
  `Validate (ubuntu-24.04)` CI job.
- **Implementation clarifications** awaiting the maintainer's decision, in the
  spec 003 plan's Revisions: a key-check file that separates a wrong key from
  damage; which records the rollback pin applies to; the recovery envelope's
  outer key; and the move from X25519 to age's post-quantum hybrid recipient,
  which age 0.13 recommends. The maintainer accepted all four on 2026-12-25.
- **Post-quantum recovery envelope**: a root key wrapped to an `age::pq`
  recipient makes a 2,093-byte record payload, padded to the 2 KiB bucket
  (`keys_recovery_envelope`).

## Alternatives considered

Per-record encryption in plain SQLite (leaks structure and journals); a custom
encrypted file format (bespoke); vendored OpenSSL (a second crypto library);
CryptoKit (moves crypto to Swift); `hpke` instead of age (less deployed, no
audit found).
