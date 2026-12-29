---
description: "Task list for the trust-design spike"
---

# Tasks: Trust design for the encrypted vault, devices and sync

**Input**: Design documents from `specs/003-trust-design/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-19), [spec.md](spec.md)
(accepted 2026-12-19, FR-012 revised with the plan), [research.md](research.md),
[data-model.md](data-model.md), [contracts/](contracts/),
[quickstart.md](quickstart.md); ADRs 011-015 (Proposed)

**Tests**: Required. The plan's Verification table names a check for every FR
and SC. Each story writes its host tests first, confirms they fail, then
implements. Device and iCloud experiments are procedures in the harness whose
results go in the Verification table.

**Organization**: One phase per user story, in priority order (US1-US3 P1,
US4-US6 P2). Every task names its delivery PR from the plan:

- **PR 1**: host proofs, all in CI.
- **PR 2**: device proofs, which complete ADR-014.
- **PR 3**: iCloud proofs. **Blocked** until the maintainer's paid Developer
  team and the `iCloud.com.kafkade.kora` container exist.
- **PR 4**: close-out.

A story with tasks in several PRs is complete only when all of them are done.

Paths are relative to the repository root. Test data is synthetic only (N-04):
no real library, feed address or key appears in a test, log, task note or
evidence. Generated files (lab bindings, header, module map, harness Xcode
project) are never edited by hand.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependency on unfinished tasks)
- **[Story]**: User story from spec.md (US1-US6)

---

## Phase 1: Setup (PR 1)

**Purpose**: The lab crate, the approved policy changes and the sentinel fixture

- [X] T001 Add `"crates/kora-trust-lab"` to `members` in Cargo.toml. Create crates/kora-trust-lab/Cargo.toml mirroring crates/kora-ffi/Cargo.toml: `publish = false`, `edition = "2024"`, `license = "MIT OR Apache-2.0"`, a one-line description saying it never ships; `[lib] crate-type = ["staticlib", "cdylib", "lib"]`; feature `bindgen = ["uniffi/cli"]`; `[[bin]] name = "uniffi-bindgen"`, `required-features = ["bindgen"]`; dependencies exactly as research R11: `rusqlite = { version = "0.44", features = ["bundled-sqlcipher"] }`, `chacha20poly1305 = "0.11"`, `hkdf = "0.13"`, `sha2 = "0.11"`, `getrandom = "0.4"`, `zeroize = "1.9"`, `age = "0.13"`, `uniffi = "0.33.0"`, `kora-feed = { path = "../kora-feed" }`. Create crates/kora-trust-lab/uniffi.toml (Swift `module_name = "KoraTrustLabKit"`, `ffi_module_name = "KoraTrustLabFFI"`, `generate_module_map = true`), crates/kora-trust-lab/src/lib.rs with `uniffi::setup_scaffolding!("kora_trust_lab");` and crates/kora-trust-lab/src/bin/uniffi-bindgen.rs. Refresh Cargo.lock with `cargo metadata --format-version 1 > /dev/null`, then confirm `cargo build -p kora-trust-lab --locked` on macOS and that the Linux `Validate` job's `ubuntu-24.04` image has OpenSSL headers for SQLCipher (R11; add no install step unless the build proves one is needed) (verified: cargo build -p kora-trust-lab --locked passed on macOS; Cargo.lock adds rusqlite 0.44.0, libsqlite3-sys 0.41.0, age 0.13.0, chacha20poly1305 0.11.0, hkdf 0.13.0, sha2 0.11.3, zeroize 1.9.2, existing versions unchanged; libsqlite3-sys links the system libcrypto on Linux with no OPENSSL_DIR, so no install step was added; the ubuntu-24.04 Validate job is the Linux check)
- [X] T002 Update scripts/check-boundaries.py (plan "Policy changes" 1): (verified: python3 scripts/check-boundaries.py passed: kora-feed, kora-ffi and kora-trust-lab only)
  - add `"kora-trust-lab"` to `ALLOWED` with the nine dependencies from T001, all non-optional
  - turn `BINDGEN` into a set allowing `uniffi-bindgen` in both `kora-ffi` and `kora-trust-lab`, each only with `required-features == ["bindgen"]`
  - add a rule: no active package other than `kora-trust-lab` itself may depend on `kora-trust-lab` (FR-023)
  - update the success message to name the three active packages
- [X] T003 Update scripts/test_boundaries.py: add `kora-trust-lab` (its dependencies and binary) to the metadata fixture in `setUp`, and extend `test_invalid_graphs_are_rejected` with: `kora-ffi` depending on `kora-trust-lab`; `kora-feed` depending on it; an extra lab dependency; a lab binary without `required-features`. Run `python3 -m unittest discover -s scripts` and `python3 scripts/check-boundaries.py` (verified: python3 -m unittest discover -s scripts: 20 tests OK, including test_lab_stays_out_of_shipped_packages (ffi or parser depending on the lab, an extra lab dependency, a lab binary without the feature, a second lab binary))
- [X] T004 [P] Run `cargo deny check` and add to deny.toml only what it reports for the lab (plan "Policy changes" 2, research R3 and R11): licence exceptions for the bundled SQLCipher source (for example `blessing`, if reported), and any build-time advisory ignore reached through `age`, each judged for kora with a reason comment and an issue reference. Copy nothing from rook's deny.toml (verified: cargo-deny 0.22.3 (CI's version) check: advisories, bans, licenses, sources ok; exceptions only for sqlcipher-src (blessing, WTFPL) and foldhash (Zlib); no advisory ignore needed, because 0.22's unmaintained scope is direct dependencies and basic-toml (RUSTSEC-2026-0374) is transitive)
- [X] T005 [P] Create specs/003-trust-design/sentinels.txt: one synthetic sentinel per line (for example `KORA-SENTINEL-SHOW-7f3a`, `KORA-SENTINEL-EPISODE-…`, a `https://sentinel.invalid/private/feed?token=KORA-SENTINEL-TOKEN-…` address, a sentinel position value), with a header comment saying they are synthetic and used by the scan (quickstart step 1) (verified: specs/003-trust-design/sentinels.txt: five synthetic values with a header comment)

**Checkpoint**: `cargo build --workspace --all-features --locked`, `python3 -m unittest discover -s scripts`, `python3 scripts/check-boundaries.py` and `cargo deny check` pass

---

## Phase 2: Foundational (PR 1)

**Purpose**: Errors, IDs, the sentinel scan, the record envelope and its vectors, which every story uses

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T006 Write failing tests in crates/kora-trust-lab/tests/scan.rs (`scan_*`): a tree with a sentinel in plain bytes, in UTF-8 inside a larger file, in UTF-16 LE and BE, in a nested directory, and in a file name; a clean tree reports 0 matches; matches report path and encoding but never echo surrounding bytes (verified: tests/scan.rs failed to compile before scan existed (unresolved import), then 6 scan tests passed; the temp-dir helper lives in tests/common/mod.rs)
- [X] T007 Implement crates/kora-trust-lab/src/scan.rs (sentinel search over a directory tree in bytes, UTF-8 and UTF-16; contracts/trust-lab.md `scan`) and crates/kora-trust-lab/src/lib.rs's `LabError` (a UniFFI error enum whose messages carry no secret, title or address, like `kora-ffi`'s ADR-010 rule) and random 128-bit ID helper from `getrandom` (data-model.md `Vault.vault_id`, `Vault.device_id`, `Device.device_id`, `Change.id`). Every export returns `Result` (contracts/trust-lab.md). Run `cargo test -p kora-trust-lab scan_` (verified: cargo test -p kora-trust-lab --test scan: 6 passed; LabError, random_id and the zeroizing SecretKey are in src/lib.rs)
- [X] T008 [P] Create scripts/trust_scan.py (`python3 scripts/trust_scan.py <directory> <sentinels-file>`; Python standard library; the same byte, UTF-8 and UTF-16 rules as T007; exit 1 with path and encoding per match, never printing file contents; ignore `#` comment lines in the sentinels file) and scripts/test_trust_scan.py (table-driven over temporary trees: each encoding, a clean tree, a comment line, a missing directory). Run `python3 -m unittest discover -s scripts` (verified: python3 -m unittest discover -s scripts: 25 tests OK, including 5 in test_trust_scan.py)
- [X] T009 Write failing tests in crates/kora-trust-lab/tests/envelope.rs (`envelope_*`, FR-021, contracts/sync-record.md "Record"): seal then open round trip; plaintext padded to each power-of-two bucket from 1 KiB to 512 KiB and the bucket boundaries (exact fit, one byte over); content over 512 KiB rejected so the caller splits it; tampered ciphertext, tag, nonce or header rejected; a payload moved to another `recordName` or `kind` rejected (associated data); truncated payload rejected; unknown `format` rejected; `rk_version` below the pinned version rejected (rollback); a length field that doesn't fit its bucket rejected (verified: tests/envelope.rs failed to compile before envelope existed, then 12 envelope tests passed)
- [X] T010 Implement crates/kora-trust-lab/src/envelope.rs: XChaCha20-Poly1305 with a random 24-byte nonce from `getrandom`; layout `format (1 byte) ‖ rk_version (u32) ‖ nonce ‖ ciphertext+tag`, associated data `recordName ‖ kind ‖ format ‖ rk_version`, padded plaintext `length (u32) ‖ content ‖ zero padding` (data-model.md `SyncRecord.recordName`, `SyncRecord.kind`, `SyncRecord.payload`; contracts/sync-record.md); a pinned-version check (data-model.md `Vault.pinned_rk_version`, `Vault.pinned_envelope_version`); keys held in `zeroize` types. Run `cargo test -p kora-trust-lab envelope_` (verified: cargo test -p kora-trust-lab --test envelope: 12 passed; chacha20poly1305 built with its zeroize feature; record names must be 36-character UUID strings, which keeps the associated data unambiguous)
- [X] T011 Write crates/kora-trust-lab/tests/vectors.rs (`vectors_*`, FR-004, research R2): RFC 8439 §2.8.2 ChaCha20-Poly1305 vector; the XChaCha20-Poly1305 draft's vector (draft-irtf-cfrg-xchacha, appendix A.3); the Wycheproof `chacha20_poly1305_test.json` and `xchacha20_poly1305_test.json` cases, vendored under crates/kora-trust-lab/tests/vectors/ with their source URL, upstream commit and licence noted in a README there; HKDF-SHA256 RFC 5869 test cases 1-3. Golden format vectors for kora's own construction in crates/kora-trust-lab/tests/vectors/golden.json: fixed key, nonce and inputs with expected envelope bytes, padded lengths and `kora/sync/v1` and `kora/backup/v1` derivations, plus invalid vectors (tampered, truncated, wrong format, swapped record, rolled-back version) that must fail. Add a test-only hook for a fixed nonce, unreachable from the UniFFI exports. Run `cargo test -p kora-trust-lab vectors_` (verified: cargo test -p kora-trust-lab --test vectors: 7 passed: RFC 8439, XChaCha draft-03 A.3.1, RFC 5869 cases 1-3, Wycheproof ChaCha20-Poly1305 (325) and XChaCha20-Poly1305 (315) at commit cb2308fa, golden valid and 6 invalid vectors; the golden file is golden.txt in the same section format as rfc.txt rather than JSON, so no JSON dependency is needed; the fixed-nonce hook is doc(hidden) seal_with_nonce, not exported over UniFFI)

**Checkpoint**: `cargo test -p kora-trust-lab --locked` passes on macOS; the scan, envelope and vector modules are done

---

## Phase 3: User Story 1 - Know what kora protects, and what it can't (Priority: P1) 🎯 MVP

**Goal**: One threat model that every later gate (R-07, R-08, R-09, R-13, N-04) is checked against

**Independent Test**: Review docs/trust/threat-model.md against FR-001, FR-002, FR-003 and FR-028: every asset has a protection, an attacker it resists and a residual risk; every exposure is either kora telemetry (none) or named transport metadata

- [X] T012 [US1] Create docs/trust/threat-model.md (PR 1 draft): scope and sources (PRODUCT.md, ADR-008, ADRs 011-015); the asset table covering every asset FR-001 lists (library, subscriptions, private feed addresses, queue, progress, played state, history, keys, backups, sync records, temporary, journal and failure files, diagnostics and logs), each with protection, attacker resisted and residual risk, citing the vault (R1), keys (key-lifecycle contract) and records (sync-record contract) (verified: docs/trust/threat-model.md draft: Status, sources, promise, attackers table, and an asset table with all 13 FR-001 assets (protection, resists, residual risk); markdownlint 0 issues)
- [X] T013 [US1] Add the exposure table to docs/trust/threat-model.md (PR 1, FR-002): one row per observer (feed host, redirector, search directory, Apple, share recipient, publisher) with the fields of data-model.md `Exposure.observer`, `Exposure.learns`, `Exposure.when`, `Exposure.kora_telemetry` and `Exposure.mitigation_or_limit`; Apple's row uses contracts/sync-record.md "What Apple can see" (record count, padded size bucket, timing, `kind`, zone, device addresses) (verified: Exposures table with one row per observer: feed host, enclosure host and redirectors, search directory, Apple (CloudKit), Apple (iCloud Keychain), share recipient and publisher, in the data-model Exposure fields; kora telemetry None in every row)
- [X] T014 [US1] Add the limits section to docs/trust/threat-model.md (PR 1, FR-003): unlocked or compromised device, readable downloaded audio and tags, earlier kora backups and OS backups, copies held by a removed device, Apple-side retention, the listener's FileVault and passcode choices; the accepted D1 C residual risk that an Apple-account and iCloud Keychain takeover can decrypt the synced library (ADR-012); FR-012's iCloud Keychain precondition for removal; no rollback detection on a device that has never synced (contracts/sync-record.md "Rollback"); a removed passcode (key-lifecycle "Passcode removed") (verified: Limits section: unlocked device, audio, earlier and OS backups, removed devices with the FR-012 iCloud Keychain precondition, the D1 C takeover risk, no rollback detection on never-synced devices, Apple retention, passcode and FileVault, metadata)
- [X] T015 [US1] Add the sharing section to docs/trust/threat-model.md (PR 1, FR-028): what the recipient and the receiving app learn from each share field, that a publisher's own link may carry the publisher's analytics redirect (spec edge case), and that shares are independent and unlogged (contracts/share-contract.md) (verified: Sharing section: what the recipient and receiving app learn and never learn, the publisher's own analytics redirect, no record, independence)

**Checkpoint**: Threat model draft ready for maintainer review (SC-001); its final version lands in PR 4 (T060)

---

## Phase 4: User Story 2 - My library is unreadable without my key (Priority: P1)

**Goal**: Prove the encrypted vault fails closed on host and on a real iPhone and Mac, and measure locked playback for D4

**Independent Test**: `cargo test -p kora-trust-lab vault_`; quickstart steps 1-3 on a physical iPhone and Mac: 0 sentinel matches, no replacement vault in any key-failure case, locked-playback results per level

### Tests for User Story 2 (PR 1) ⚠️

- [X] T016 [P] [US2] Write failing tests in crates/kora-trust-lab/tests/vault.rs: `vault_create_is_explicit` (open on an absent path returns an error and creates no file); `vault_missing_or_wrong_key_never_creates` (missing key, wrong key: state `unavailable`, file bytes and hash unchanged, no new file); `vault_refuses_plain_sqlite` (a plain SQLite file at the path, and a connection where `PRAGMA cipher_version` is empty, are refused); `vault_damaged_is_preserved` (truncated file, flipped page bytes, flipped header: state `damaged`, bytes unchanged, read-only); `vault_no_temp_files` (after writes, a large sort and a transaction rolled back mid-way, the directory holds only the vault and its WAL and shared-memory files); `vault_files_hold_no_sentinel` (write every value from specs/003-trust-design/sentinels.txt, close, and run the T007 scan over the directory: 0 matches); `vault_unknown_format_fails_closed` (verified: tests/vault.rs failed to compile before the vault existed, then 9 tests passed; a control check shows the scan finds a sentinel in a plain SQLite file)

### Implementation for User Story 2

- [X] T017 [US2] Implement crates/kora-trust-lab/src/vault.rs (PR 1, research R1): `create(path, key)` and `open(path, key)` as separate operations, with open using `SQLITE_OPEN_READ_WRITE` without `SQLITE_OPEN_CREATE`; raw 256-bit key via `PRAGMA key = "x'…'"`; after keying, require non-empty `PRAGMA cipher_version` and `PRAGMA cipher_provider` equal to `commoncrypto` on Apple targets (`openssl` on Linux hosts), then read a page; `temp_store = MEMORY`, `journal_mode = WAL`; a `cipher_memory_security` switch defaulting on, exposed for the T027 measurement. Implement the state machine of data-model.md `Vault` (`absent`, `open`, `locked`, `unavailable`, `damaged`; `unavailable` and `damaged` never move to `absent` or `open` without the right key or explicit recovery) and a `meta` table holding data-model.md `Vault.format_version`, `Vault.vault_id`, `Vault.device_id`, `Vault.clock`, `Vault.rk_version`, `Vault.pinned_rk_version`, `Vault.pinned_envelope_version` and `Vault.horizon`, plus synthetic library tables for the session. Run `cargo test -p kora-trust-lab vault_` on macOS and Linux (verified: cargo test -p kora-trust-lab --test vault: 9 passed on macOS, with cipher_provider commoncrypto; Linux runs in the ubuntu Validate job. Every check runs on a read-only connection before any read-write open, and the probe removes empty -wal and -shm files it created. A sealed key-check file tells a wrong key (unavailable) from damage (damaged), since SQLCipher reports both as NOTADB)
- [X] T018 [US2] Export the vault over UniFFI in crates/kora-trust-lab/src/lib.rs (PR 1): an object wrapping the connection behind a `Mutex`, `create`, `open`, `state`, `write_sentinel_session`, `simulate_crash` (abandons a transaction without commit or close), `wipe` and `set_memory_security`, all fallible; key bytes cross the FFI only as arguments, never as return values or in errors. Add a host test that drives the exports with a missing key and asserts the error carries no key bytes (verified: src/exports.rs (LabVault object, vault_state, vault_wipe, scan_directory, parse_sentinels); tests/exports.rs passed: errors are VaultAbsent or KeyInvalid with no key bytes)

### Device harness and experiments (PR 2)

- [X] T019 [US2] Add `lab` to scripts/apple.py: build `kora-trust-lab` for the same targets and profiles as `kora-ffi` (`build_rust`), generate its Swift bindings with its own `uniffi-bindgen` into apple/TrustLab/LabKit/Sources/KoraTrustLabFFI/ and apple/TrustLab/LabKit/Sources/LabKit/Generated/, and generate apple/TrustLab/KoraTrustLab.xcodeproj from apple/TrustLab/project.yml with the pinned XcodeGen. Keep each effect in a small function, as the existing commands do (verified: python3 scripts/apple.py lab built the debug lab library for macos, ios-simulator and ios-device, generated the KoraTrustLabKit bindings (every export throws) and generated KoraTrustLab.xcodeproj; write_bindings is shared with kora-ffi's generation)
- [X] T020 [P] [US2] Add the lab outputs to .gitignore: `/apple/TrustLab/KoraTrustLab.xcodeproj/`, `/apple/TrustLab/LabKit/.build/`, `/apple/TrustLab/LabKit/Sources/KoraTrustLabFFI/`, `/apple/TrustLab/LabKit/Sources/LabKit/Generated/` (verified: .gitignore adds the generated lab project, .build, .swiftpm, KoraTrustLabFFI and Sources/KoraTrustLabKit/Generated (the Swift target is named KoraTrustLabKit, to match UniFFI's module_name); git status shows no generated files)
- [X] T021 [US2] Create apple/TrustLab/project.yml (contracts/trust-lab.md "Apple"): targets `KoraTrustLab` (iOS 17) and `KoraTrustLabMac` (macOS 14, Apple Silicon), scheme `KoraTrustLab`, Debug configuration only, bundle ID `com.kafkade.kora.trustlab` (development override from apple/Config/Local.xcconfig as in ADR-010), background audio mode on iOS, entitlements files in apple/TrustLab/iOS/ and apple/TrustLab/Mac/ (the iCloud container is added in T034, not here); linking only `libkora_trust_lab` and LabKit, never `libkora_ffi` or KoraKit (verified: apple/TrustLab/project.yml plus Config/TrustLab.xcconfig: Debug only, with every scheme action pinned to Debug (XcodeGen crashed on the default Release archive configuration); bundle ID $(KORA_BUNDLE_ID).trustlab; background audio; entitlements chosen by KORA_LAB_CLOUD (local by default; icloud adds the container, T034); links only libkora_trust_lab)
- [X] T022 [US2] Create the apple/TrustLab/LabKit local Swift package: the generated bindings target plus apple/TrustLab/LabKit/Sources/LabKit/Keychain.swift, a Keychain adapter that stores, reads, deletes and lists items by the service and account names in contracts/key-lifecycle.md "Storage", taking an accessibility value and a synchronizable flag, and never logging item data (verified: LabKit package (product KoraTrustLabKit) with Keychain.swift: store, read, delete, deleteAll and items, with a ThisDeviceOnly-plus-synchronizable guard and the data-protection keychain, never logging data; links Security and CoreFoundation for SQLCipher's CommonCrypto; swift build passed)
- [X] T023 [US2] Create the harness shell: apple/TrustLab/iOS/KoraTrustLabApp.swift, apple/TrustLab/Mac/KoraTrustLabMacApp.swift and apple/TrustLab/Shared/ExperimentList.swift, a plain list of experiments with a results view and an "export results" action (developer harness, system components only, no product styling; contracts/trust-lab.md). Results never include sentinel values or keys (verified: iOS/KoraTrustLabApp.swift, Mac/KoraTrustLabMacApp.swift, Shared/ExperimentList.swift and Shared/LabLog.swift (results with SF Symbols plus text, exported through ShareLink; lines hold no sentinels or keys); unsigned Debug builds of KoraTrustLab and KoraTrustLabMac passed with no warnings)
- [X] T024 [US2] Extend `apple.py test` (contracts/trust-lab.md "Commands"): after the existing checks, run `lab`, do an unsigned simulator build of the `KoraTrustLab` scheme, and add to `release_checks` a scan of the Release `Kora` and `KoraMac` binaries for the `kora_trust_lab` symbol prefix and the `KoraTrustLabKit` module name (FR-023). Add table-driven cases to scripts/test_apple.py for the new symbol check (a binary containing the prefix fails; a clean one passes). Run `python3 -m unittest discover -s scripts` and `python3 scripts/apple.py test` (verified: python3 scripts/apple.py test: All Apple checks passed. KoraKit tests (20 Swift Testing tests), the iPhone UI tests, unsigned Release builds of Kora and KoraMac, Release checks passed (including no kora_trust_lab or KoraTrustLabKit in either app, and the lab library containing them so the check proves something), then unsigned Debug builds of KoraTrustLab and KoraTrustLabMac. scripts/test_apple.py test_lab_symbols passes, and the forbidden-Swift check now covers apple/TrustLab)
- [X] T025 [US2] Add the sentinel-session experiment in apple/TrustLab/Shared/SentinelSession.swift (SC-002, quickstart step 1): generate a DLK in Rust, store it through the Keychain adapter (data-model.md `DeviceLocalKey`), create the vault in Application Support, write every sentinel from a bundled copy of specs/003-trust-design/sentinels.txt, call `simulate_crash`, and on the next launch reopen and report the files present. Copy the sentinels file into the app bundle at build time from project.yml, never by hand (verified: Shared/SentinelSession.swift; the sentinels file is a project.yml resource, not a copy. iOS 27.0 simulator: --simulate-crash left vault.db, -wal, -shm and .keycheck; trust_scan.py on the container found 0 matches; --full-session then reported vault open and 0 sentinel matches in 26 paths)
- [X] T026 [US2] Add the key-failure experiment in apple/TrustLab/Shared/KeyFailures.swift (SC-003, quickstart step 2): for missing key, wrong key, truncated file and flipped bytes, record the vault state and the ciphertext SHA-256 before and after; any new vault or changed hash is a failure shown in red text with an SF Symbol, not colour alone (verified: Shared/KeyFailures.swift (byte-for-byte comparison, no hashing in Swift). iOS simulator: missing key locked, wrong key unavailable, truncated and flipped damaged; bytes unchanged and no replacement vault in all 4)
- [X] T027 [US2] Add the locked-playback experiment in apple/TrustLab/iOS/LockedPlayback.swift and the synthetic clip apple/TrustLab/Resources/silence-10min.m4a (generated with `afconvert` from a script comment, no third-party audio) (FR-009, SC-007, research R7): for each of `complete`, `completeUnlessOpen` and `completeUntilFirstUserAuthentication`, set the vault directory's file protection and the matching DLK accessibility (`WhenUnlockedThisDeviceOnly` or `AfterFirstUnlockThisDeviceOnly`), play with AVAudioSession `.playback`, save progress every 10 seconds and log success, failure and delay per tick into the vault and an exportable summary. Add a `cipher_memory_security` timing run (open, 1,000 writes, a query) with it on and off (verified: iOS/LockedPlayback.swift (per-level file protection and matching DLK accessibility, 10 s ticks, protected-data notifications) and Shared/MemorySecurity.swift; the clip is Resources/silence-60s.m4a (60 s of generated silence, looped; recipe in apple/TrustLab/README.md). Builds. Simulator timings recorded; device measurement is T028)
- [ ] T028 [US2] Run quickstart steps 1-3 on the maintainer's iPhone and Mac (maintainer; Blocked until a signing team is in Local.xcconfig): export the container, run `python3 scripts/trust_scan.py <container> specs/003-trust-design/sentinels.txt` (expected 0 matches), record key-failure results, the locked-playback table and the memory-security timings in the plan's Verification table (FR-005 to FR-009, SC-002, SC-003, SC-007, `cipher_memory_security`) and confirm no key file exists in the container (FR-008) (progress: Blocked: needs the maintainer's iPhone, Mac and signing team. Simulator-only evidence so far: sentinel scan 0, key failures 4/4, DLK bytes found in 0 of 8 container files; the simulator has no data protection)
- [ ] T029 [US2] Complete docs/adr/014-vault-data-protection-level.md from the T028 measurements (PR 2): the chosen level and Keychain accessibility, the measured results per level and what each exposes; status stays Proposed (progress: Blocked on T028's device measurements)

**Checkpoint**: Host vault tests pass in CI (PR 1); device evidence recorded and ADR-014 written (PR 2)

---

## Phase 5: User Story 3 - Add my other device, and recover after losing one (Priority: P1)

**Goal**: Prove the D1 C key hierarchy: rotation, recovery and every lifecycle event, with no kora account

**Independent Test**: `cargo test -p kora-trust-lab keys_`; quickstart step 4 on a real iPhone and Mac with each key-lifecycle row recorded as expected versus observed

### Tests for User Story 3 (PR 1) ⚠️

- [X] T030 [P] [US3] Write failing tests in crates/kora-trust-lab/tests/keys.rs: `keys_derivations` (sync and backup keys from HKDF-SHA256 with info `kora/sync/v1` and `kora/backup/v1` differ from each other and from the root key, and match T011's golden vectors); `keys_rotation_keeps_old_versions_readable` (records sealed under RK v1 still open after rotation to v2; new records use v2); `keys_recovery_envelope` (wrap RK to an age recipient, unwrap with the identity; rotation rewraps with only the recipient); `keys_wrong_recovery_key` (a different identity fails with a typed error and no partial key); `keys_rollback_refused` (an envelope or RK version below the pin is refused); `keys_removal_rotates` (removing a device advances the RK version and rewrites the envelope) (verified: tests/keys.rs failed to compile before KeyRing, RecoveryKey and Registry existed, then 6 key tests passed)

### Implementation for User Story 3

- [X] T031 [US3] Implement crates/kora-trust-lab/src/keys.rs (PR 1, research R3 and R4): key generation from `getrandom` (data-model.md `DeviceLocalKey`, `RootKey.version`); derivation (data-model.md `SyncKey`, `BackupKey`, never stored); age X25519 recovery identity and recipient (data-model.md `RecoveryRecipient`); recovery envelope (data-model.md `RecoveryEnvelope.rk_version`, one current envelope per version); rotation and pins (data-model.md `Vault.pinned_rk_version`, `Vault.pinned_envelope_version`); a device registry following data-model.md `Device.device_id`, `Device.name`, `Device.state` (`removed` final), `Device.added_at_clock` and `Device.removed_at_clock`. All key types zeroize on drop. Run `cargo test -p kora-trust-lab keys_` (verified: cargo test -p kora-trust-lab --test keys: 6 passed. The rollback pin applies to registry and recovery-envelope records and to received root keys, while older data records stay readable; the recovery envelope's outer key comes from the recipient (plan Revisions 2 and 3). age's X25519 deprecation is allowed only on RecoveryKey and wrap_root (plan Revision 4 proposes age::pq))
- [X] T032 [US3] Export the key operations over UniFFI in crates/kora-trust-lab/src/lib.rs (PR 1): generate DLK and RK, derive, rotate, create a recovery identity (returned once, for display), wrap and unwrap the envelope, register and remove a device. Errors carry no key bytes (host test as in T018) (verified: src/exports.rs adds generate_key, generate_device_id, create_recovery_key, wrap_root_key, unwrap_root_key and the LabKeyRing and LabRegistry objects; exports_key_operations_round_trip passed)

### Device and iCloud experiments

- [X] T033 [US3] Add the Keychain-behaviour experiment in apple/TrustLab/Shared/KeychainBehaviour.swift (PR 2, FR-008, FR-013): store DLK and device-only RK with the T029 accessibility, promote RK to synchronizable with the matching non-`ThisDeviceOnly` value, and list which items exist; the maintainer records presence after reinstall and after an OS-backup restore to another device or a simulator restore, in the Verification table FR-013 row (verified: Shared/KeychainBehaviour.swift: store, promote to synchronizable, list, and an FR-008 check that searches every container file for the DLK bytes raw and as hex. iOS simulator: dlk.v1 sync=false afterFirstUnlockThisDeviceOnly; DLK bytes in 0 of 8 files. The maintainer's sign-out, account-switch, reinstall and restore events belong in the FR-013 row)
- [ ] T034 **Withdrawn 2026-12-26 (plan Revision 6): it tests kora's own sync format, which ADR-016 replaces; not run. The shared format is proved in kafkade-core's Phase 3.** [US3] Add the iCloud capability and container `iCloud.com.kafkade.kora` (development) to apple/TrustLab/iOS/KoraTrustLab.entitlements and apple/TrustLab/Mac/KoraTrustLabMac.entitlements, and the CloudKit adapter apple/TrustLab/LabKit/Sources/LabKit/CloudStore.swift (PR 3, Blocked; contracts/sync-record.md): private database, zone `kora`, record type `K` with only `kind` (Int64) and `payload` (Bytes), random UUID record names, fetch changes, save, delete zone; no `encryptedValues`, references or assets; account-change detection through the user record ID (progress: code written and compiling: LabKit CloudStore.swift (zone kora, type K, kind and payload only, recordZoneChanges, zone deletion confirmed) and the icloud entitlements behind KORA_LAB_CLOUD; Blocked: unverified until the team and container exist)
- [ ] T035 **Withdrawn 2026-12-26 (plan Revision 6): it tests kora's own sync format, which ADR-016 replaces; not run. The shared format is proved in kafkade-core's Phase 3.** [US3] Add the sync walk-through experiment in apple/TrustLab/Shared/Lifecycle.swift (PR 3, Blocked; FR-011 to FR-015, SC-005): one step per row of contracts/key-lifecycle.md "Events", each showing the expected result and recording the observed one. Removing a device shows the FR-012 message telling the listener to also remove it from their Apple account or sign it out of iCloud; a lost-everything case states that neither kafkade nor Apple can restore the library (progress: code written and compiling: Shared/Lifecycle.swift with every key-lifecycle event, automated enable-sync, recovery-key, remove (with the FR-012 message), recover and open-all steps, and Observed fields; Blocked on iCloud)
- [ ] T036 **Withdrawn 2026-12-26 (plan Revision 6): it tests kora's own sync format, which ADR-016 replaces; not run. The shared format is proved in kafkade-core's Phase 3.** [US3] Walk every key-lifecycle row on the maintainer's iPhone and Mac (maintainer, PR 3, Blocked; quickstart step 4): add a "Lifecycle results" table under the plan's Verification section with expected versus observed per event, and fill the FR-011 to FR-015 and SC-005 rows. A mismatch becomes a design fix in ADR-012 or an accepted limit in the threat model (progress: Blocked: needs iCloud (the team and container) and the maintainer's devices; the Lifecycle screen is ready)
- [ ] T037 **Withdrawn 2026-12-26 (plan Revision 6): it tests kora's own sync format, which ADR-016 replaces; not run. The shared format is proved in kafkade-core's Phase 3.** [US3] Update docs/adr/012-keys-devices-and-recovery.md with the observed lifecycle results and any accepted limits (PR 3); status stays Proposed (progress: Blocked on T036)

**Checkpoint**: Key host tests pass (PR 1); Keychain behaviour recorded (PR 2); lifecycle walked (PR 3)

---

## Phase 6: User Story 4 - Edits from two devices merge the same way everywhere (Priority: P2)

**Goal**: Deterministic merge rules proven by a seeded simulator over at least 10,000 runs

**Independent Test**: `cargo test -p kora-trust-lab merge_` reports at least 10,000 simulator runs with 0 failures, and every rule test passes

### Tests for User Story 4 (PR 1) ⚠️

- [X] T038 [P] [US4] Write failing table-driven tests in crates/kora-trust-lab/tests/merge.rs, one case per Story 4 scenario and contracts/merge-rules.md row: `merge_rules_progress` (furthest advance wins; a later backward `Seek` wins; advances after the seek count); `merge_rules_played` (later explicit mark wins); `merge_rules_queue` (concurrent add, move and remove: same queue, no duplicate, an older move doesn't undo a removal, ties broken by episode ID); `merge_rules_subscription` (remove versus settings edit; re-subscribe creates no duplicate); `merge_rules_settings` (per field, latest wins); `merge_rules_duplicates` (a change applied twice is a no-op); `merge_rules_no_autoplay` (applying progress never yields a playback-start effect); `merge_rules_ignore_wall_time` (skewed or reversed device clocks, minutes and days, give the same result) (verified: tests/merge.rs failed to compile before the merge module existed, then 8 rule tests passed. They include a fractional-index edge case found while checking: between(None, "a") was out of bounds, so the rewrite never ends an index in a)
- [X] T039 [P] [US4] Write failing tests in crates/kora-trust-lab/tests/merge_simulator.rs: `merge_simulator` runs at least 10,000 seeds (overridable with `KORA_MERGE_SEEDS`, replayable with `KORA_MERGE_SEED`), each generating histories from up to three devices with offline stretches, then checks convergence, order independence over sampled permutations, idempotence under duplication, and equality with the rule table applied directly (contracts/merge-rules.md "Properties", SC-004). A failure prints its seed. Use a small in-test PRNG (for example SplitMix64), adding no dependency. `merge_horizon_snapshot`: a device returning within the horizon converges after tombstones are dropped; one beyond it is told to take a snapshot, and its local changes older than the horizon are dropped with a notice while newer ones replay (R6) (verified: cargo test -p kora-trust-lab --test merge_simulator: merge_simulator printed 10000 seeded runs, 0 failures in about 1 s; merge_horizon_snapshot passed. Mutation check: removing the backward-seek rule fails at seed 5)

### Implementation for User Story 4

- [X] T040 [US4] Implement crates/kora-trust-lab/src/merge.rs (PR 1, research R5): data-model.md `Change.id`, `Change.clock` and `Change.op` with the op shapes in data-model.md "Change"; Lamport ordering by `(counter, device_id)` bytewise and a counter raised to `max(local, seen) + 1` (data-model.md `Vault.clock`); state derived by the contracts/merge-rules.md rule table; fractional index strings for queue positions; an applied-ID set; tombstones following data-model.md `Tombstone.target` and `Tombstone.clock`, dropped when `clock ≤ horizon` or after 90 days (data-model.md `Vault.horizon`, `Device.last_applied_clock`); a snapshot-required result for devices beyond the horizon. Run `cargo test -p kora-trust-lab merge_` (verified: cargo test -p kora-trust-lab --test merge and --test merge_simulator passed; the incremental Replica matches the test's independent reference fold)
- [X] T041 [US4] Add `merge_record_sizes` to crates/kora-trust-lab/tests/merge_simulator.rs (PR 1, R6): seal representative tombstone batches and snapshots for a synthetic 200-show, 5,000-episode library through the T010 envelope and print their padded buckets; record the numbers in docs/adr/013-merge-rules-tombstones-and-deletion.md so the 90-day horizon can be reviewed (verified: merge_record_sizes: 1 tombstone -> 1,069 B payload, 100 tombstones -> 8,237 B, a 200-show and 5,000-episode snapshot -> 131,117 B (128 KiB bucket); recorded in ADR-013's Evidence section)

**Checkpoint**: Merge rules and simulator pass in CI (SC-004)

---

## Phase 7: User Story 5 - Deleting means what it says (Priority: P2)

**Goal**: Each deletion action does and reports exactly what the deletion matrix says

**Independent Test**: `cargo test -p kora-trust-lab deletion_`; quickstart step 5 and the deletion matrix runs on real devices and iCloud

### Tests for User Story 5 (PR 1) ⚠️

- [X] T042 [P] [US5] Write failing tests in crates/kora-trust-lab/tests/deletion.rs (contracts/deletion-matrix.md "Rules"): `deletion_local_wipe_never_claims_cloud` (a wipe removes the vault and reports only local removal); `deletion_marker_blocks_reupload` (a device that sees the cloud-deletion marker refuses to upload its state without an explicit choice); `deletion_offline_device_does_not_resurrect` (a device offline during an unsubscribe and queue removal returns and keeps them removed); `deletion_audio_mapping_removed` (deleting downloaded audio removes the vault's mapping entries and lists partial failures) (verified: tests/deletion.rs failed to compile before add_audio and delete_audio existed, then 4 deletion tests passed)

### Implementation for User Story 5

- [X] T043 [US5] Implement the deletion rules in crates/kora-trust-lab/src/vault.rs and crates/kora-trust-lab/src/merge.rs (PR 1): local wipe, an opaque-filename audio mapping table and its deletion, and the cloud-deletion marker as a change kind carried in an envelope (data-model.md `SyncRecord.kind`). Export the operations over UniFFI. Run `cargo test -p kora-trust-lab deletion_` (verified: cargo test -p kora-trust-lab --test deletion: 4 passed. Local wipe is vault::wipe (it reports cloud_deleted false); the audio mapping table and delete_audio list partial failures and keep their mapping; the cloud-deletion marker is merge Op::CloudDeleted, carried in a change batch, and Replica::may_upload refuses without an explicit choice; LabVault exports add_audio and delete_audio)
- [ ] T044 **Withdrawn 2026-12-26 (plan Revision 6): it tests kora's own sync format, which ADR-016 replaces; not run. The shared format is proved in kafkade-core's Phase 3.** [US5] Add the record-inspection experiment in apple/TrustLab/Shared/RecordInspection.swift (PR 3, Blocked; SC-006): dump every visible field and system field of every record in zone `kora` and scan them, with the Rust scan export, for the bundled sentinels; also run after "delete cloud data" (progress: code written and compiling: Shared/RecordInspection.swift (sample records, visible fields and payloads scanned for sentinels); Blocked on iCloud)
- [ ] T045 **Narrowed 2026-12-26 (plan Revision 6): only the on-device rows still run; the iCloud rows test kora's own zone and records, which ADR-016 replaces.** [US5] Add the deletion-matrix experiment in apple/TrustLab/Shared/DeletionMatrix.swift (PR 3, Blocked; FR-020): one step per contracts/deletion-matrix.md row, with the confirmation it expects (vault and Keychain items absent; zone deletion confirmed by CloudKit and a fresh fetch empty; registry shows `removed`), including an interrupted deletion, an offline device and iCloud unavailable (network off) (progress: code written and compiling: Shared/DeletionMatrix.swift (local wipe and audio run anywhere; cloud deletion and marker check need iCloud). A deleted zone is the marker other devices honour; the host rule is merge Op::CloudDeleted. Blocked on iCloud)
- [ ] T046 **Narrowed 2026-12-26 (plan Revision 6): only the on-device rows still run; the iCloud rows test kora's own zone and records, which ADR-016 replaces.** [US5] Run the deletion matrix and record inspection on the maintainer's devices (maintainer, PR 3, Blocked; quickstart step 5): record FR-020, FR-021 and SC-006 in the plan's Verification table, and check the CloudKit Console shows only `kind` and `payload` (progress: Blocked on iCloud; the deletion matrix's local wipe and audio rows already run on any device)

**Checkpoint**: Deletion rules pass on host (PR 1); matrix and records verified in iCloud (PR 3)

---

## Phase 8: User Story 6 - Share one show or episode, and nothing else (Priority: P2)

**Goal**: A pure share-payload function that can only contain the chosen item, and proof that nothing else leaves the device

**Independent Test**: `cargo test -p kora-trust-lab share_`; quickstart steps 6-7

### Tests for User Story 6 (PR 1) ⚠️

- [X] T047 [P] [US6] Write failing table-driven tests in crates/kora-trust-lab/tests/share.rs (`share_*`), one row per contracts/share-contract.md "Cases checked": public episode with item link; without item link (channel link); show; private feed with a public website link; private feed with no public link (titles only and a `no_public_link` flag); position chosen (adds only "at 12:34" text); a link `kora-feed` flags private (omitted). Add `share_never_includes_private_or_tracking`: for every case, the rendered text and URL contain no feed address, no sentinel token, no `utm_`, `kora` or other added query parameter, and the publisher's link is byte-for-byte unchanged, including one that carries the publisher's own redirect; and `share_is_independent`: two shares in a row produce outputs that depend only on their own inputs (verified: tests/share.rs failed to compile before the share module existed, then 5 share tests passed (8 contract cases, position, never private or tracking, independence, title required))

### Implementation for User Story 6

- [X] T048 [US6] Implement crates/kora-trust-lab/src/share.rs (PR 1, research R9): input of titles, optional item and channel links, the feed address (checked with `kora_feed::FeedAddress::is_private` and `parse`), `include_position` (default `false`) and a position in milliseconds; output exactly data-model.md `Share.show_title`, `Share.episode_title`, `Share.public_link` and `Share.position_text`, with no other field, rendered as plain text plus at most one URL. Export it over UniFFI. The link fields come from lab fixtures, because `kora-feed` doesn't expose them yet (plan "Spec impact" 3). Run `cargo test -p kora-trust-lab share_` (verified: cargo test -p kora-trust-lab --test share: 5 passed; a link is shared only if it is an http(s) address that kora_feed::FeedAddress doesn't flag private and isn't the private feed's own address; build_share_payload is exported over UniFFI)
- [X] T049 [US6] Add the share experiment in apple/TrustLab/Shared/ShareCases.swift (PR 2, SC-009, FR-027): for each case, show the exact items passed to `UIActivityViewController` or `NSSharingServicePicker`, then present it; nothing is logged or stored outside the vault (verified: Shared/ShareCases.swift shows each case's exact items and presents ShareLink with only those items; iOS simulator full session: all 7 cases passed, no private address, sentinel or kora text)
- [ ] T050 [US6] Run quickstart step 6 on the maintainer's devices (maintainer, PR 2): record SC-009 and FR-027 in the Verification table (progress: Blocked: needs the maintainer's device; the simulator run already matches every case)
- [ ] T051 [US6] Add a full-session network audit mode to apple/TrustLab/Shared/ExperimentList.swift (PR 3, Blocked; SC-010, FR-024) that runs every experiment in sequence, then run it with a network monitor (for example Little Snitch or `nettop` on the Mac, and the iPhone through the Mac's Remote Virtual Interface with `rvictl`) and record every destination in the Verification table. Expected: CloudKit only (progress: full-session mode written: an in-app button plus the --full-session launch argument; run on the iOS simulator without iCloud. The monitored audit itself is Blocked on iCloud and the maintainer's monitor)
- [X] T052 [US6] Review the lab's Swift and Rust sources for any code path that sends listening data, logs it or writes it outside the vault (FR-024), and record the result in the Verification table (verified: searched the lab's Swift and Rust sources for networking, logging and file writes: no URLSession, Network, print, NSLog, os_log, Logger, println, dbg, log or tracing, and no UserDefaults. The writes outside the vault are only ciphertext copies in key-failure test directories, the key-check tag, the outcomes-only results report and zero-filled audio placeholders; CloudKit is the only network path; apple.py's forbidden-Swift check now covers apple/TrustLab)

**Checkpoint**: Share contract passes on host (PR 1); device share cases (PR 2) and network audit (PR 3) recorded

---

## Phase 9: Polish & Cross-Cutting Concerns (PR 1 and PR 4)

**Purpose**: The lab's documentation and checks (PR 1), and the decision records and close-out (PR 4)

- [X] T053 [P] Create crates/kora-trust-lab/README.md (PR 1): a prototype that never ships, what each module proves, the commands, and that #82 decides what to keep (D5) (verified: crates/kora-trust-lab/README.md: modules, commands and design notes; markdownlint 0 issues)
- [X] T054 [P] Update the sentences that list active code (AGENTS.md "Active code today", CONTRIBUTING.md "The active crates", README.md's layout list) to name `crates/kora-trust-lab` and `apple/TrustLab` as a non-shipping prototype, without claiming a vault, sync or encryption in the apps (PR 1). Edit only those sentences (verified: AGENTS.md 'Active code today', CONTRIBUTING.md 'The active crates' and README.md 'What exists today' each gained one sentence naming the prototype as development-only; no vault, sync or encryption claimed for the apps)
- [X] T055 Run every command in AGENTS.md "Changes and checks", plus `cargo deny check`, `actionlint`, `zizmor .github/` and Markdown lint, and fix failures in files this feature changed (PR 1; again in PRs 2 and 4 with `python3 scripts/apple.py test`) (verified: cargo fmt --check; cargo test --no-default-features and --all-features: 124 passed, 0 failed each; clippy -D warnings clean; build ok; check-boundaries passed; 26 Python tests OK; cargo-deny 0.22.3 ok; actionlint ok; markdownlint 0 issues; apple.py test passed (T024). Workflows are unchanged, so zizmor (not installed locally) wasn't needed; the Linux build runs in the ubuntu Validate job, because a local podman run was killed by the VM's memory and disk limits)
- [X] T056 Complete docs/adr/011-vault-storage-and-cryptography.md with the vector results, the exact crate versions and the precise audit scope (PR 4, FR-004) (verified: docs/adr/011 Evidence: the versions tested, the vector results, the vault results (commoncrypto, fail-closed cases, no temporary files, the sentinel scan, and the iOS simulator harness run), simulator timings for cipher_memory_security, Linux in CI, and the plan Revisions; status stays Proposed)
- [X] T057 [P] Complete docs/adr/013-merge-rules-tombstones-and-deletion.md (simulator results, record sizes, deletion matrix outcome) and docs/adr/015-listening-privacy-and-sharing.md (share results, network audit) (PR 4) (verified: ADR-013 Evidence: simulator, horizon, deletion host results and record sizes. ADR-015 Evidence: share contract cases, the harness share run and the source review. Device and iCloud results are marked pending; both ADRs stay Proposed)
- [X] T058 Update docs/adr/008-encrypted-vault-and-icloud.md to link ADRs 011-015, and check that the docs/adr/README.md rows match each ADR's status (PR 4, FR-022) (verified: ADR-008 gains a 'Design decisions from the trust spike' section linking ADRs 011-015 and the threat model; docs/adr/README.md rows list 011-015 as Proposed and 014 as pending measurement, matching each ADR)
- [X] T059 Request the construction review of the envelope, nonces, associated data and key derivation (plan Verification "Construction review"): prepare a short brief in specs/003-trust-design/construction-review.md listing the files and vectors to review, and leave the result row Pending until the maintainer names the reviewer and the outcome (verified: specs/003-trust-design/construction-review.md brief: envelope, nonces, derivations, key check, rollback, recovery and SQLCipher keying, with files and questions. The Verification row stays Pending until the maintainer names the reviewer)
- [ ] T060 Finalize docs/trust/threat-model.md with the device and iCloud results, the measured protection level and any accepted limits from T036 (PR 4, SC-001) (progress: the threat model draft is complete for host and simulator evidence; finalizing waits for the device (T028) and iCloud (T036, T046, T051) results)
- [X] T061 Run the quickstart's automated checks and the negative checks one at a time (PR 4): a lab dependency added to `kora-ffi`, a lab symbol in a Release app (simulated by the T024 unit test), a plain SQLite file at the vault path, a sentinel written to a temporary file; confirm each fails with its message, then undo it and confirm `git status` shows only intended changes (verified: a kora-ffi dependency on kora-trust-lab fails the guard with 'kora-ffi depends on kora-trust-lab…' (Cargo.toml and Cargo.lock restored, cmp clean); a sentinel in a temporary file fails trust_scan.py (exit 1, path and encoding only); a lab symbol in a Release binary is test_lab_symbols plus the Release check's guard; a plain SQLite file at the vault path is vault_refuses_plain_sqlite)

---

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy; don't commit unless `AGENTS.md` allows
  it.
- Maintainer and Blocked tasks (T028, T036, T046, T050, T051 and the iCloud
  experiments) stay unticked until the maintainer runs them; record them as
  Blocked, never as passed.
- Withdrawn tasks (T034 to T037 and T044, plan Revision 6) stay unticked and
  are never run or recorded as passed.

## Phase 10: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence; device rows stay Blocked until the maintainer runs them, and iCloud rows until the team and container exist (verified: plan Verification table: every row filled; host and simulator rows Pass, device and iCloud rows Blocked, SC-001, SC-008 and the construction review Pending on the maintainer)
- [X] TV02 Update directly related documentation and the changelog's Unreleased section (a short entry for the trust design and threat model; no claim that the apps encrypt or sync yet) (verified: CHANGELOG Unreleased Added: the threat model, with the prototype described as development-only; plus README, CONTRIBUTING, AGENTS.md, ADR-008 and the crate and harness READMEs; markdownlint 0 issues)
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports: status notes on R-07, R-08, R-09, R-13 and N-04 in docs/release-alpha.md linking spec 003, every gate still pending; no GitHub issue edits without authorization (verified: docs/release-alpha.md: status notes on R-07, R-08, R-09, R-13 and N-04 linking spec 003, every gate still pending; no GitHub issue edits)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none.
- **Foundational (Phase 2)**: depends on Setup; blocks every story.
- **US1 (Phase 3)**: the draft depends only on the contracts; it can start at
  once. The final version (T060) waits for US2, US3, US5 and US6 evidence.
- **US2 (Phase 4)**: host tasks depend on Foundational. Device tasks (T019
  onwards) depend on T017-T018. The harness (T019-T024) is shared by later
  device and iCloud experiments.
- **US3 (Phase 5)**: host tasks depend on Foundational (envelope, vectors).
  T033 depends on the harness and T029; T034-T037 depend on the iCloud
  prerequisites.
- **US4 (Phase 6)**: depends on Foundational only; independent of US2 and US3.
- **US5 (Phase 7)**: T042-T043 depend on US2 (vault) and US4 (tombstones);
  T044-T046 depend on T034.
- **US6 (Phase 8)**: T047-T048 depend on Foundational only; T049-T050 on the
  harness; T051 on T034 and every other experiment.
- **Polish (Phase 9)**: T053-T055 with PR 1; T056-T061 in PR 4, after the
  evidence they describe.

### Delivery order

1. **PR 1**: T001-T018, T030-T032, T038-T043, T047-T048, T053-T055 (CI only).
2. **PR 2**: T019-T029, T033, T049-T050 (harness and device proofs; ADR-014).
3. **PR 3**: T034-T037, T044-T046, T051-T052 (Blocked until the team and
   container exist).
4. **PR 4**: T056-T061, TV01-TV03.

### Within Each Story

- Write the tests first and confirm they fail; then implement until they pass.
- Rust module before its UniFFI export, before the Swift experiment that uses it.
- Experiments before the maintainer's runs, before ADR updates.

### Parallel Opportunities

- Setup: T004 and T005 in parallel after T001-T003.
- Foundational: T008 in parallel with T009-T011; T009 and T011 can be written
  together.
- After Foundational, US1 (T012-T015), US2 host (T016-T018), US3 host
  (T030-T032), US4 (T038-T041) and US6 host (T047-T048) touch different files
  and can run in parallel.
- US2 device: T020 in parallel with T019 and T021.
- Polish: T053 and T054 in parallel; T056 and T057 in parallel.

---

## Parallel Example: PR 1 after Foundational

```bash
# Tests first, in parallel:
Task: "vault_* tests in crates/kora-trust-lab/tests/vault.rs"
Task: "keys_* tests in crates/kora-trust-lab/tests/keys.rs"
Task: "merge_rules_* tests in crates/kora-trust-lab/tests/merge.rs"
Task: "merge_simulator in crates/kora-trust-lab/tests/merge_simulator.rs"
Task: "share_* tests in crates/kora-trust-lab/tests/share.rs"

# Alongside them, the threat model draft:
Task: "docs/trust/threat-model.md asset, exposure, limits and sharing sections"
```

---

## Implementation Strategy

### MVP First (PR 1)

1. Phases 1-2, then the threat model draft (US1) and the host proofs of US2,
   US3, US4 and US6, with US5's deletion rules.
2. **Stop and validate**: `cargo test -p kora-trust-lab --locked` on macOS and
   Linux in CI, the boundary guard and `cargo deny check`. This answers the
   storage, crypto, merge and sharing questions that #78 and #82 need first.

### Incremental Delivery

1. PR 1: host proofs. PR 2: device proofs and ADR-014. PR 3: iCloud proofs,
   once unblocked. PR 4: close-out and the final ADR texts.
2. Each PR records its checks; later PRs must not break earlier ones.
3. If PR 3 stays blocked, PR 4 can close out with those rows Blocked, and #83
   (sync) waits on them, not #82 (vault) or #78 (library).

---

## Notes

- [P] tasks touch different files and depend on no unfinished task.
- Never edit generated files; regenerate with `python3 scripts/apple.py lab`.
- Agents don't commit; the maintainer reviews and commits each PR.
- No real or private feed addresses, libraries or keys in tests, logs, task
  notes or evidence; sentinels only.
- The harness is a developer tool with system components. Any listener-facing
  screen (onboarding, recovery, deletion, sharing) belongs to #84, #85 and #86
  and needs rendered mockups and maintainer approval first.
- ADRs 011-015 stay Proposed until the maintainer accepts them (SC-008).
