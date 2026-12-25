# Research: Trust design for the encrypted vault, devices and sync

Phase 0 for [plan.md](plan.md). The spec was accepted on 2026-12-19 with D1 C,
D2 A, D3 A, D4 C, D5 A and D6 A. Facts were checked on 2026-12-19; sources are
linked. Three kafkade siblings were read as precedent (no code is copied):

- **rook** (workouts) ships a SQLCipher store with a device-only Keychain key
  and age-encrypted backups; its ADR 0011 leaves sync to a future design.
- **ldgr** (finance) is an iPhone and Mac alpha with SQLCipher on CommonCrypto,
  iCloud Keychain and CloudKit, the closest match (its ADR-010, ADR-013 and
  `docs/validations/apple-xcframework-sqlcipher.md`).
- **toku** (reading) has its own encrypted sync server with Argon2id and
  AES-GCM (its ADR-008, ADR-010 and ADR-013).

Items R1, R2, R4, R8 and R12 below adopt the best practices found across them;
R12 summarises what was taken from where.

## R1: Encrypted local storage (FR-004 to FR-007)

- **Decision**: SQLCipher 4 through `rusqlite` 0.44 with the
  `bundled-sqlcipher` feature.
  - On Apple targets built on a Mac, `libsqlite3-sys` 0.41 compiles SQLCipher
    with `-DSQLCIPHER_CRYPTO_CC`, Apple's CommonCrypto, and links the Security
    framework (checked in its `build.rs`). No OpenSSL is bundled into the apps.
    Linux host builds use the system OpenSSL, for tests only.
  - The key is a random 256-bit raw key (`PRAGMA key = "x'…'"`). Key derivation
    is skipped because the key isn't a password.
  - Settings: `temp_store = MEMORY` (no temporary files) and WAL journal mode.
    `cipher_memory_security` is measured on iPhone in the lab before it is kept
    on: ldgr turned it off after its process-wide memory locking failed on
    Windows, which doesn't apply to Apple, but its cost on a phone is unknown. SQLCipher encrypts every page of the database, WAL and
    rollback journal, and statement journals stay in memory when temporary files
    are disabled ([SQLCipher design](https://www.zetetic.net/sqlcipher/design/)).
  - The vault opens with create-if-missing **off**. Creation is a separate,
    explicit operation, so a missing key or file can never produce a fresh vault
    (FR-006).
  - **Fail closed if encryption isn't active** (from ldgr): plain SQLite
    silently ignores `PRAGMA key`, so a build or linking mistake could write an
    unencrypted vault with no error. Every open checks that `PRAGMA
    cipher_version` is non-empty and `cipher_provider` is `commoncrypto` on
    Apple, then reads a page with the key; otherwise it refuses to open. The
    lab's tests and the device sentinel scan also check the file's bytes.
- **Assurance, stated honestly**: I found no public third-party audit of
  SQLCipher. It is a long-maintained, widely deployed design (AES-256-CBC with
  per-page HMAC-SHA512 and random IVs). On Apple platforms its primitives come
  from Apple's validated corecrypto through CommonCrypto. rook, ldgr and toku
  all use SQLCipher; ldgr and toku validated the CommonCrypto build on Apple,
  where it was about 40% smaller and built nearly twice as fast as the
  vendored-OpenSSL one.
- **Alternatives considered**:
  - Encrypting individual records inside a plain SQLite file leaks table
    structure, row counts, index contents and sizes, and puts plaintext in
    journals.
  - A custom encrypted file format is bespoke storage crypto (AGENTS.md).
  - `bundled-sqlcipher-vendored-openssl`, as rook does, ships a second crypto
    library in the apps for no benefit on Apple platforms.

## R2: Cryptography for sync records and keys (FR-004, FR-010, FR-021)

- **Decision**: Rust owns cryptography (AGENTS.md), using RustCrypto crates.
  - **AEAD**: `chacha20poly1305` 0.11, XChaCha20-Poly1305 with random 192-bit
    nonces.
  - **What its audit covers**: MobileCoin had NCC Group review RustCrypto's
    AES-GCM and ChaCha20-Poly1305 implementations in December 2019 (two
    consultants, five person-days, focused on correctness and timing side
    channels); the report, dated 12 February 2020, found no vulnerabilities
    ([NCC Group](https://www.nccgroup.com/research/public-report-rustcrypto-aesgcm-and-chacha20pluspoly1305-implementation-review/)).
    It reviewed early-2020 code, not version 0.11 and its newer hardware
    backends (including ARM), and it may not have covered the XChaCha20
    construction. toku and ldgr rely on the same review for `aes-gcm`.
  - **Why XChaCha20 rather than the siblings' AES-GCM**: with random 96-bit
    nonces, AES-GCM needs a per-key message budget; ldgr keeps a persisted seal
    counter and rotates at 2^31. XChaCha20's 192-bit nonces make random nonces
    safe without that bookkeeping. Both rest on the same audit, so this is an
    engineering choice, not an assurance one.
  - **Key derivation**: `hkdf` 0.13 with `sha2` 0.11.
  - **Randomness and memory**: `getrandom` 0.4 for keys and nonces; `zeroize`
    for key memory.
  - **Record envelope**: a fixed, versioned layout: format byte, key version,
    nonce, then ciphertext and tag. The associated data binds the record's
    identity, record type and schema version, so a record can't be swapped for
    another. The plaintext length is inside the ciphertext and padded (R8). This
    is standard random-nonce AEAD use, like libsodium's secretbox, not a new
    primitive.
- **Evidence beyond the audit**:
  - **Primitive vectors**: the lab tests the exact crate versions kora uses
    against RFC 8439 (ChaCha20-Poly1305), the XChaCha20-Poly1305 draft's
    vectors and Google's Wycheproof vectors, which target edge cases such as
    tag handling and malformed input. This narrows the gap since the audit.
  - **Golden format vectors** (from ldgr): fixed inputs and expected bytes for
    kora's envelope, padding and key derivations, plus deliberately invalid
    vectors (tampered, truncated, wrong version, swapped record) that must be
    rejected. They freeze the format and catch accidental changes.
  - **Construction review**: before sync ships (#83), kora's envelope, nonce
    handling, associated data and key derivation get a focused review, by the
    maintainer, a second model or an external reviewer. No audit covers kora's
    own use of the primitives.
- **Alternatives considered**:
  - **age for every record**: adds about 200 bytes per record, has no symmetric
    key recipient, and isn't formally audited either.
  - **Apple CryptoKit**: moves cryptography into Swift, against AGENTS.md's
    ownership rule.
  - **`aws-lc-rs` or `ring`**: C or assembly build complexity for iOS with no
    gain for this use.

## R3: Recovery key and backup encryption (D1 C, FR-014)

- **Decision**: The optional recovery key is an age identity, via the `age`
  crate 0.13, as rook already uses for backups. **Revised 2026-12-25** (plan
  Revisions 4): it uses age's post-quantum hybrid (`age::pq`, ML-KEM-768 with
  X25519) instead of plain X25519, which age 0.13 deprecates; the recipient is
  longer, and the rest of this section is unchanged.
  - Any device can wrap a new root key to the **recipient** (the public half)
    without knowing the secret. Rotation therefore never needs the listener to
    re-enter their recovery key.
  - Recovery envelope: the current root key, age-encrypted to the recovery
    recipient. It is stored as a sync record, and later also in backups (#84).
  - The listener sees the recovery key as the age secret-key string, chunked
    for readability, or as a printable sheet. The format is in the
    [key lifecycle contract](contracts/key-lifecycle.md).
- **Assurance, stated honestly**: I found no formal third-party audit of age.
  It is a small, public specification
  ([C2SP age](https://c2sp.org/age@main)) built on X25519, HKDF-SHA-256 and
  ChaCha20-Poly1305, and widely deployed.
- **Cost to check in implementation**: the `age` crate brings
  internationalization crates. rook carries a RUSTSEC ignore for a build-time
  `basic-toml` advisory reached through them. kora doesn't copy that ignore:
  rook's own dependency notes say not to copy another repository's ignored
  advisories. Each `cargo deny` finding is judged for kora on its own, and any
  ignore gets a reason and an issue.
- **Alternatives considered**:
  - The `hpke` crate (RFC 9180): fewer dependencies, but no formal audit found
    and less deployment.
  - A passphrase-derived recovery key: weaker unless the listener chooses a
    strong passphrase, and needs scrypt cost tuning on phones.

## R4: Key hierarchy and Keychain (D1 C, FR-008, FR-011 to FR-014)

- **Decision**: Four kinds of key; full table in the
  [key lifecycle contract](contracts/key-lifecycle.md).

  | Key | Where it lives | Purpose |
  | --- | --- | --- |
  | Device local key (DLK) | Keychain, device-only (`…ThisDeviceOnly`) | SQLCipher key for this device's vault. Never leaves the device, so the local library survives iCloud sign-out and account switches. |
  | Root key (RK), versioned | Keychain: device-only while sync is off; synchronizable (iCloud Keychain) once sync is on | Root of everything that leaves the device |
  | Sync key (SK) and backup key (BK) | Derived on use; never stored | `HKDF(RK_v, "kora/sync/v1")` and `HKDF(RK_v, "kora/backup/v1")` |
  | Recovery identity (optional) | Shown to the listener once; only its recipient is stored, inside encrypted records | Wraps `RK_v` in a recovery envelope |

- **Keychain facts**:
  - A synchronizable item cannot use any `…ThisDeviceOnly` accessibility value
    ([kSecAttrSynchronizable](https://developer.apple.com/documentation/security/ksecattrsynchronizable)).
    So once sync is on, `RK` uses `AfterFirstUnlock` or `WhenUnlocked`, and D4
    picks which.
  - `…ThisDeviceOnly` items are restored from an OS backup only onto the same
    device
    ([accessibility](https://developer.apple.com/documentation/security/restricting-keychain-item-accessibility)).
    The DLK therefore doesn't follow a device-to-device migration, and the new
    device recovers through sync or a backup.
- **Finding that affects FR-012 (needs maintainer acknowledgment)**: with D1 C,
  iCloud Keychain delivers a rotated `RK` to every device in the listener's
  iCloud Keychain. Removing a device in kora therefore excludes it
  cryptographically only once it has also left the listener's iCloud Keychain:
  removed from the Apple account, or signed out of iCloud. kora must say this,
  then rotate `RK` and the recovery envelope. This is inherent to option C; B
  would avoid it at the cost the spec weighed. The plan proposes adding the
  precondition to FR-012 as a revision ([plan](plan.md#spec-impact)).
- **Rollback protection** (from ldgr): each device pins the highest root-key
  version and recovery-envelope version it has seen, in the vault and in a
  device-only Keychain attribute. It never accepts an older version from
  iCloud, so someone controlling the listener's CloudKit can't serve a stale
  key or envelope. A device that has never synced can't detect rollback; the
  threat model says so.
- **Residual risk of D1 C, accepted** (compare ldgr): ldgr never lets iCloud
  Keychain hold an unwrapped key; a master password or recovery key is always
  needed. With D1 C, kora's root key sits in iCloud Keychain usable as is,
  which is what makes second devices seamless without a password. So someone
  who takes over the listener's Apple account and iCloud Keychain can decrypt
  the synced library. The maintainer kept D1 C on 2026-12-19 with this
  comparison in view. The threat model states the risk plainly, and listeners
  who want more can rely on Apple's account protections (a strong passcode,
  two-factor authentication, Advanced Data Protection).
- **Not CloudKit's own encryption**: CloudKit's `encryptedValues` are encrypted
  to keys in the user's iCloud Keychain
  ([Apple](https://developer.apple.com/documentation/cloudkit/encrypting-user-data)).
  That is Apple's encryption, not kora's, and ldgr found it can become
  unreadable after an iCloud Keychain reset, which would break recovery by
  recovery key. kora puts only its own ciphertext in plain `Bytes` fields, as
  ADR-008 requires.

## R5: Merge model (D2 A, FR-016 to FR-019)

- **Decision**: an operation log with per-type rules (full table in the
  [merge rules contract](contracts/merge-rules.md)).
  - **Ordering**: every change carries a Lamport clock `(counter, device_id)`.
    A device raises its counter above every counter it has seen. Ordering never
    uses wall time (FR-018).
  - **Progress**: the latest explicit seek by clock sets a base. The result is
    the larger of that base and any advance made after it. Without a seek, the
    furthest advance wins. Merging this way is order-independent and
    idempotent.
  - **Played state**: the latest explicit mark wins by clock.
  - **Queue**: each episode appears at most once. Whether it is in the queue
    follows the latest insert or remove by clock, so a concurrent move can't
    revive it. Its position follows the latest insert or move, as a fractional
    index with ties broken by episode ID.
  - **Subscriptions**: presence follows the latest add or remove; settings
    merge field by field, latest wins.
  - **Playback on other devices**: synced progress never starts playback;
    playback stays a local, user-started action.
- **Verification**: a deterministic simulator in the lab crate. A seeded
  generator produces edit histories from up to three devices; each run checks
  every delivery order, duplicate and offline replay sampled from them
  (SC-004: at least 10,000).
- **Alternatives considered**: a general CRDT library (D2 B, rejected); latest
  wall-clock write (D2 C, rejected).

## R6: Tombstones and devices offline a long time (D3 A, FR-019)

- **Decision**: a tombstone is kept until every authorized device has
  acknowledged it, or for 90 days.
  - Each device records the highest clock it has applied.
  - A device offline longer than the horizon must fetch a fresh encrypted
    snapshot. Its local changes older than the horizon are dropped, with a
    visible notice; newer ones are replayed.
  - The prototype records the size of tombstone and snapshot records, so the
    90 days can be reviewed.

## R7: Data protection level (D4 C, FR-009)

- **Decision**: measure all three candidate levels before choosing.
  - **Candidates**: `complete`, `completeUnlessOpen` and
    `completeUntilFirstUserAuthentication`, the default for app files
    ([Apple](https://support.apple.com/guide/security/secb010e978a/web)).
  - **Key pairing**: each is paired with the matching Keychain accessibility,
    `WhenUnlocked…` or `AfterFirstUnlock…`.
  - **Experiment**: the lab plays bundled synthetic audio with the iPhone
    locked and saves progress every 10 seconds under each level, recording
    success, failure and delay.
  - **Interaction to measure**: `completeUnlessOpen` allows files already open
    to stay usable after locking, but WAL and journal files that SQLite creates
    or reopens may fail.
- **Expected**: `completeUntilFirstUserAuthentication` with an `AfterFirstUnlock`
  key, as the spec's recommendation anticipated. ADR-014 is written after the
  measurements.

## R8: Sync records and visible metadata (FR-021)

- **Decision**: one CloudKit private-database custom zone, one record type and
  random record names.
  - Fields: `payload` (Bytes: the envelope from R2) and `kind`, an opaque small
    integer (change, snapshot, device registry, recovery envelope, tombstone
    batch).
  - Apple can see: record count and sizes, creation and modification times, the
    zone, and the `kind` integer. The full list is in the
    [sync record contract](contracts/sync-record.md).
  - Titles, addresses, episode IDs, positions and keys appear only inside
    `payload`.
  - **Padding** (from ldgr): each payload's plaintext is padded to a
    power-of-two bucket from 1 KiB to 512 KiB, with the real length inside the
    ciphertext. Without it, exact record sizes could hint at listening
    activity, such as how many episodes changed. Apple still sees the bucket
    and the record count; the threat model lists that.
  - No CloudKit `encryptedValues`, references or assets.

## R9: Sharing (Story 6, D6 A)

- **Decision**: a pure Rust function builds the share payload from an
  episode's or show's source metadata and the listener's per-share choice. The
  app passes it to the system share sheet. The contract is in
  [share-contract.md](contracts/share-contract.md).
  - **Public link**: the publisher's item or channel `<link>`, offered only if
    `kora-feed`'s privacy rules don't flag it.
  - **Position**: shared as text ("at 12:34"), never as a URL parameter, so
    kora never edits a publisher's link.
  - **Parser follow-up**: `kora-feed` doesn't yet expose item or channel links.
    The lab uses fixtures; adding the field is noted for #86.

## R10: Prototype layout (D5 A, FR-023)

- **Decision**:
  - **Rust lab crate**: `crates/kora-trust-lab`, a workspace member that is
    never published. Its host tests (vault semantics, envelopes, merge
    simulator, share payloads) run in the existing `cargo test` jobs on Linux
    and macOS.
  - **Separate UniFFI library**: the lab has its own namespace,
    `kora_trust_lab`. It is linked only by a development-only Apple harness,
    `apple/TrustLab`, with targets `KoraTrustLab` (iOS) and `KoraTrustLabMac`,
    in its own scheme. That harness is never part of the `Kora` or `KoraMac`
    schemes or a Release archive.
  - **Guard**: `kora-ffi` stays limited to `kora-feed` and `uniffi`, so the lab
    can't reach the shipped apps. A new rule ensures no other active package
    depends on the lab.
  - **Harness identity**: bundle ID `com.kafkade.kora.trustlab` (ADR-010 child
    identifier) and iCloud container `iCloud.com.kafkade.kora`, development
    environment.
  - **Device runs**: need the maintainer's team and iCloud capability, set in
    the ignored `Local.xcconfig`.
- **Alternatives considered**: the lab code inside `kora-ffi` behind a feature
  (generated bindings would differ between builds); a separate workspace like
  `legacy/cli` (its tests would drop out of CI).

## R11: Dependencies and policy changes

New direct dependencies, for `kora-trust-lab` only:

- `rusqlite` 0.44 (`bundled-sqlcipher`)
- `chacha20poly1305` 0.11, `hkdf` 0.13, `sha2` 0.11
- `getrandom` 0.4, `zeroize` 1.9
- `age` 0.13
- `uniffi` 0.33
- `kora-feed` (address privacy rules and IDs)

Approving the plan approves:

- these names in `scripts/check-boundaries.py`;
- the lab's `uniffi-bindgen` binary, under the same rule as `kora-ffi`'s;
- the `deny.toml` licence exceptions `cargo deny` reports for the bundled
  SQLCipher source (rook needed `blessing` and `WTFPL` for `sqlcipher-src`);
- any build-time advisory ignore it reports through `age`, judged for kora on
  its own (not copied from rook), each with a reason and an issue reference;
- Linux CI keeping the system OpenSSL for host tests (`libssl-dev` is present
  on `ubuntu-24.04`; the implementation confirms it).

None of these reach the shipped apps.

## R12: What kora takes from its siblings

| Practice | Source | Where in kora's design |
| --- | --- | --- |
| SQLCipher on CommonCrypto, no bundled OpenSSL | ldgr, toku validations | R1, ADR-011 |
| Fail closed unless SQLCipher is active and keyed | ldgr ADR-013 §8 | R1, ADR-011, trust-lab `vault_refuses_plain_sqlite` |
| Golden format vectors, including invalid ones | ldgr `vault_vectors.rs`, `sync_vectors.rs` | R2, trust-lab `vectors_*` |
| Padded record sizes | ldgr ADR-013 §10 | R8, sync-record contract |
| Pin key and header versions against rollback | ldgr ADR-013 §6 | R4, key lifecycle contract |
| No CloudKit `encryptedValues` | ldgr ADR-013 §9 | R4, R8 |
| Judge advisory ignores per repository | rook `docs/dependencies.md` | R3, R11 |
| Measure `cipher_memory_security` before keeping it | ldgr ADR-010 | R1 |

Deliberate differences: XChaCha20-Poly1305 instead of AES-GCM (R2), and an
unwrapped root key in iCloud Keychain (D1 C, R4) instead of ldgr's
password-wrapped key.
