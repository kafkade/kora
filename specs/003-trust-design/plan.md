# Implementation Plan: Trust design for the encrypted vault, devices and sync

**Branch**: None. Spec Kit's Git extension is not installed; the maintainer
chooses any branch. | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/003-trust-design/spec.md`
(accepted 2026-12-19: D1 C, D2 A, D3 A, D4 C, D5 A, D6 A)

## Summary

A design spike that proves, on a real iPhone and Mac, the decisions that #82
(vault), #78 (library), #83 (sync), #84 (backup) and #85 (deletion) will build
on. Its outputs are:

- **Threat model**: `docs/trust/threat-model.md`.
- **Five Proposed ADRs**:
  - ADR-011: storage and cryptography;
  - ADR-012: keys, devices and recovery;
  - ADR-013: merge rules, tombstones and deletion;
  - ADR-014: data protection level, completed after measurement;
  - ADR-015: listening privacy and the share contract.
  ADR-008 is updated to point to them.
- **A prototype that never ships**:
  - `crates/kora-trust-lab`: a Rust crate whose host tests cover vault
    semantics, envelopes, keys, the merge simulator and share payloads.
  - `apple/TrustLab`: a development-only harness that runs the device, Keychain,
    data protection and iCloud experiments.

The technical direction:

- **Storage and crypto**: SQLCipher on Apple's CommonCrypto for the vault,
  failing closed unless encryption is active; RustCrypto XChaCha20-Poly1305 and
  HKDF for padded sync records; and age for the recovery envelope and backups.
  Evidence beyond the 2020 audit: standard test vectors, golden format vectors
  and a review of kora's construction before sync ships.
- **Keys**: a device-local vault key, plus a versioned root key that iCloud
  Keychain synchronizes once sync is on, with an optional recovery key. Devices
  pin key versions so an older key can't be served back.
- **Merging**: an operation log ordered by Lamport clocks, with per-type rules
  and a 90-day tombstone horizon.
- **Sharing**: a pure share-payload function that can only ever contain the
  chosen item.

## Spec impact

Planning found one point that needs your acknowledgment, and three smaller
ones recorded for later issues. None weakens a guarantee.

1. **FR-012, device removal (needs acknowledgment).** With D1 C, iCloud
   Keychain delivers a rotated root key to every device in the listener's
   iCloud Keychain. A device removed in kora is therefore excluded
   cryptographically only once it has also left that iCloud Keychain: removed
   from the Apple account, or signed out of iCloud. kora must tell the listener
   this. The proposed revision adds that precondition to FR-012 and Story 3
   scenario 2. Accepting this plan accepts the revision
   ([research R4](research.md#r4-key-hierarchy-and-keychain-d1-c-fr-008-fr-011-to-fr-014)).
2. **Sharing a position**: it is shared as text ("at 12:34"), not as a link
   parameter, so kora never edits a publisher's link.
3. **Parser follow-up**: `kora-feed` doesn't yet expose item or channel links;
   the share screen (#86) needs them. The lab uses fixtures.
4. **Assurance wording**: SQLCipher and age have no public third-party audit
   that I could find. The ADRs say "widely deployed, publicly specified designs
   on audited primitives", not "audited". Only `chacha20poly1305` has a known
   audit (NCC Group, 2019-2020, five person-days, early-2020 code), so the plan
   adds test vectors and a construction review
   ([research R2](research.md#r2-cryptography-for-sync-records-and-keys-fr-004-fr-010-fr-021)).
5. **Sibling review (2026-12-19)**: rook, ldgr and toku were compared. kora
   adopts ldgr's fail-closed SQLCipher check, golden vectors, padded records and
   version pins, and rook's rule against copying advisory ignores
   ([research R12](research.md#r12-what-kora-takes-from-its-siblings)). D1 C
   stays accepted: unlike ldgr, kora's root key sits in iCloud Keychain without
   a password wrap, so an Apple-account and iCloud Keychain takeover could
   decrypt the synced library. The maintainer accepted that risk with this
   comparison, and the threat model must state it.

## Technical Context

**Language/Version**: Rust 1.100.1 (edition 2024); Swift 6; Xcode 26.6 in CI,
26.0 or later locally

**Primary Dependencies**: new, for `kora-trust-lab` only:

- `rusqlite` 0.44 with `bundled-sqlcipher`
- `chacha20poly1305` 0.11, `hkdf` 0.13, `sha2` 0.11
- `getrandom` 0.4, `zeroize` 1.9
- `age` 0.13
- `uniffi` 0.33
- `kora-feed`

Apple frameworks in the harness: Security (Keychain), CloudKit, AVFoundation
(locked playback) and Foundation (file protection).

**Storage**: prototype SQLCipher vault and prototype CloudKit records with
synthetic data only ([data model](data-model.md)). Nothing in the shipped apps
changes.

**Testing**: `cargo test` host tests, including a merge simulator with at
least 10,000 seeded runs, primitive test vectors (RFC 8439, XChaCha20-Poly1305
draft, Wycheproof) and golden format vectors; Python `unittest` for the guard
and the scan script; manual device experiments through the harness
([quickstart](quickstart.md)); a construction review before #83.

**Target Platform**: Rust host tests on Linux and macOS (the system OpenSSL
backs SQLCipher on Linux). Harness on iOS 17+ and macOS 14+ Apple Silicon
devices; the iCloud steps need the maintainer's developer team.

**Project Type**: Design spike: documents plus a non-shipping prototype

**Performance Goals**: none; record sizes are measured to review the 90-day
tombstone horizon.

**Constraints**:

- Synthetic data only.
- No plaintext private value anywhere on disk.
- Keys never stored beside ciphertext.
- The lab never reaches the shipped apps (FR-023).
- No kora server or telemetry.
- Rust owns cryptography; Swift owns the Keychain and CloudKit adapters.

**Scale/Scope**: about 6 lab modules, 2 harness targets, 1 threat model,
5 ADRs, 6 contracts and 4 PRs

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Pre-research | Post-design |
| --- | --- | --- | --- |
| I. AGENTS.md: Non-negotiable boundaries | Rust owns crypto, state and reconciliation; Swift owns Keychain, CloudKit and file protection. Audited implementations, no invented crypto. No plaintext fallback or silent replacement vault. No account, relay or telemetry. Private feed URLs treated as credentials. Legacy untouched. | Pass | Pass: R1 to R4 use maintained libraries in standard constructions. The vault never creates on open. The lab is excluded from the shipped graph by the guard. |
| I. AGENTS.md: Changes and checks | Typed, tested; the documented checks keep passing; **CI Pass** unchanged | Pass | Pass: lab host tests run inside the existing cargo jobs; `apple.py test` builds the lab and checks Release apps for lab symbols |
| I. AGENTS.md: Git and remote policy | Read-only Git | Pass | Pass: `setup-plan.sh` created no branch (current branch `main`) |
| II. Product truth and scope | R-07, R-08, R-09, R-13, N-04 (and R-10 sharing, D6); A-04 and A-05 excluded | Pass | Pass |
| III. Approval gates | Spec accepted; this plan and ADRs 011-015 await approval; tasks and implementation separately | Pass | Pass |
| IV. Evidence over claims | Every FR and SC has a named check. Device and iCloud rows are Blocked until the maintainer's team and devices are available. "Audited" is used only where an audit was found. | Pass | Pass |
| V. Git and tracker boundaries | No issue edits | Pass | Pass |
| VI. Specs are not releases | No version bump; Unreleased entries only | Pass | Pass |

**Policy changes that approving this plan approves** (not violations;
Complexity Tracking is empty):

1. **Boundary guard**: the new active package `kora-trust-lab` with the
   dependencies listed above and its own `uniffi-bindgen` binary (same rule as
   `kora-ffi`). A new rule: no other active package may depend on
   `kora-trust-lab`.
2. **`deny.toml`**: licence exceptions and build-time advisory ignores that
   `cargo deny` reports for SQLCipher's bundled source and for `age`'s
   dependencies, each with a reason (research R11).
3. **FR-012 revision**: the precondition in "Spec impact" item 1.

## Project Structure

### Documentation (this feature)

```text
specs/003-trust-design/
├── spec.md
├── plan.md              # this file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── key-lifecycle.md
│   ├── merge-rules.md
│   ├── sync-record.md
│   ├── share-contract.md
│   ├── deletion-matrix.md
│   └── trust-lab.md
├── sentinels.txt        # synthetic sentinel values (implementation)
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not created here
docs/trust/threat-model.md                       # implementation deliverable
docs/adr/011-…015-*.md                           # Proposed with this plan
docs/adr/008-encrypted-vault-and-icloud.md       # links updated (FR-022)
```

### Source Code (repository root)

```text
Cargo.toml                         # members += crates/kora-trust-lab
deny.toml                          # exceptions per R11
crates/kora-trust-lab/
├── Cargo.toml                     # publish = false; cdylib+staticlib+lib; bindgen feature
├── uniffi.toml                    # Swift module KoraTrustLabKit, FFI module KoraTrustLabFFI
├── README.md
├── src/{lib,vault,keys,envelope,merge,share,scan}.rs
├── src/bin/uniffi-bindgen.rs
└── tests/{vault,keys,envelope,merge,share,scan}.rs
apple/TrustLab/
├── project.yml                    # KoraTrustLab (iOS), KoraTrustLabMac; Debug only
├── LabKit/                        # local package: generated lab bindings + Keychain/CloudKit adapters
├── Shared/                        # experiment list and result views (developer harness)
├── iOS/ and Mac/                  # entry points, entitlements (iCloud container, background audio on iOS)
└── Resources/                     # synthetic audio clip, sentinel fixtures
scripts/apple.py                   # + lab command; test builds the lab and scans Release apps
scripts/trust_scan.py              # sentinel scan of an exported container
scripts/check-boundaries.py        # + kora-trust-lab rules
scripts/test_boundaries.py, scripts/test_apple.py, scripts/test_trust_scan.py
```

**Structure Decision**: the lab is a separate crate with its own UniFFI
namespace and a separate harness project. The shipped `Kora` and `KoraMac`
apps can't link it, and the guard enforces that `kora-ffi` never depends on it
(D5 A).

### Delivery (one PR each, in order)

1. **PR 1, host proofs (Stories 1, 4, 6; part of 2)**: the guard and
   `deny.toml` changes, and the lab crate's `vault`, `keys`, `envelope`,
   `merge` (with simulator), `share`, `scan` and `vectors` modules with their
   tests. Also
   the threat model draft, ADR-013 and ADR-015 evidence, and `trust_scan.py`.
   Runs entirely in CI.
2. **PR 2, device proofs (Story 2, part of 3)**: the `apple/TrustLab` harness
   with sentinel sessions, key-failure cases, locked-playback measurements and
   Keychain behaviour, plus `apple.py lab`. This PR completes ADR-014.
3. **PR 3, iCloud proofs (Stories 3 and 5)**: CloudKit zone and records, the
   lifecycle walk-through, record inspection, deletion matrix runs and the
   network audit. **Blocked** until the maintainer's developer team and
   container exist.
4. **PR 4, close-out**: final ADR texts, the ADR-008 update, the threat model's
   final version, the FR-012 revision, and the Verification table.

## Complexity Tracking

No violations.

## Architecture decisions

All five are Proposed with this plan; accepting the plan doesn't accept them
unless you say so.

- [ADR-011](../../docs/adr/011-vault-storage-and-cryptography.md): SQLCipher on
  CommonCrypto; XChaCha20-Poly1305 and HKDF; age for recovery and backups.
- [ADR-012](../../docs/adr/012-keys-devices-and-recovery.md): device-local key,
  synchronized versioned root key, optional recovery key, and removal by
  rotation with the iCloud Keychain precondition.
- [ADR-013](../../docs/adr/013-merge-rules-tombstones-and-deletion.md): Lamport
  ordering, per-type rules, a 90-day tombstone horizon, and the deletion
  matrix.
- [ADR-014](../../docs/adr/014-vault-data-protection-level.md): pending
  measurement; expected "until first unlock".
- [ADR-015](../../docs/adr/015-listening-privacy-and-sharing.md): listening
  data never leaves the vault, plus the share contract.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: the prototype formats are versioned and
  hold synthetic data only. Nothing in the shipped apps changes or persists.
  #82 decides which formats to keep (D5 A). The key hierarchy is settled before
  any listener data exists.
- **Failure and interruption handling**:
  - **Vault**: opens without creating, and fails closed to `unavailable` or
    `damaged` with the ciphertext preserved.
  - **Crashes**: a simulated crash mid-transaction is part of the sentinel
    session.
  - **Key rotation**: retried, and the old version stays readable.
  - **Cloud deletion**: shown as done only after CloudKit confirms it.
  - **Long-offline devices**: past the horizon they take a snapshot instead of
    replaying.
- **Security boundaries**:
  - **Keys**: generated in Rust from the OS random source, and held only in
    Keychain items with the accessibility in the
    [key lifecycle](contracts/key-lifecycle.md).
  - **Across the FFI**: keys cross only between the lab library and the
    harness's Keychain adapter, in memory.
  - **iCloud**: records carry only ciphertext, plus the metadata listed in
    [sync-record.md](contracts/sync-record.md).
  - **Sharing**: shares follow [share-contract.md](contracts/share-contract.md).
  - **Diagnostics**: no logging of titles, addresses, positions or keys.
    Sentinels make any leak detectable.
- **Unchanged guarantees**:
  - The shipped apps don't change and can't link the lab.
  - `kora-feed` and `kora-ffi` keep their allowlists.
  - No publishing.
  - **CI Pass** and its jobs keep their names.
  - No telemetry.

## Verification *(mandatory)*

Test names are planned; `/speckit-tasks` fixes them. Device and iCloud rows
follow the [quickstart](quickstart.md) and stay Blocked until run.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | Review `docs/trust/threat-model.md` asset table against FR-001's list | Pass (draft); final review pending | docs/trust/threat-model.md asset table covers all 13 FR-001 assets with protection, attacker and residual risk |
| FR-002 | Review the threat model's exposure table (feed host, redirector, directory, Apple, recipient, publisher) | Pass (draft) | Exposures table: feed host, enclosure host and redirectors, search directory, Apple (CloudKit, iCloud Keychain), share recipient, publisher; kora telemetry None in every row |
| FR-003 | Review the threat model's limits section, including the accepted D1 C residual risk (Apple-account and iCloud Keychain takeover) and rollback on never-synced devices | Pass (draft) | Limits section includes the D1 C takeover risk, the FR-012 precondition and no rollback detection on never-synced devices |
| FR-004 | ADR-011 with sources and the precise audit scope; `cargo test -p kora-trust-lab vectors_`; `cargo deny check` | Pass (host) | ADR-011 Evidence; `cargo test -p kora-trust-lab --test vectors`: 7 passed (RFC 8439, XChaCha draft, RFC 5869, Wycheproof 325 + 315, golden valid and 6 invalid); cargo-deny 0.22.3 ok |
| FR-005 | Quickstart sentinel session with crash (device); `cargo test -p kora-trust-lab vault_no_temp_files` | Pass (host, iOS simulator); device Blocked | `vault_no_temp_files`, `vault_files_hold_no_sentinel` passed; iOS 27.0 simulator: `--simulate-crash`, then `trust_scan.py` on the container found 0 matches |
| FR-006 | `cargo test -p kora-trust-lab vault_missing_or_wrong_key_never_creates` and `vault_refuses_plain_sqlite`; device key-failure cases | Pass (host, iOS simulator); device Blocked | `vault_missing_or_wrong_key_never_creates`, `vault_refuses_plain_sqlite`, `vault_refuses_unless_sqlcipher_is_active`; simulator key-failure cases 4/4, bytes unchanged |
| FR-007 | `cargo test -p kora-trust-lab vault_damaged_is_preserved` | Pass (host, iOS simulator) | `vault_damaged_is_preserved` (truncated mid-page, to one page, flipped page, flipped header); simulator truncated and flipped: damaged, bytes unchanged |
| FR-008 | Key lifecycle review; device check that no key file exists in the container | Pass (iOS simulator); device Blocked | Harness: DLK bytes, raw or hex, found in 0 of 8 container files; the key check holds only a tag (plan Revisions 1) |
| FR-009 | Locked-playback measurements per level (device) | Blocked | Locked-playback experiment built (iOS/LockedPlayback.swift); needs a physical iPhone with a passcode |
| FR-010 | `cargo test -p kora-trust-lab keys_rotation_keeps_old_versions_readable` | Pass (host) | `keys_rotation_keeps_old_versions_readable`, `keys_rollback_refused` (plan Revisions 2) |
| FR-011 | Lifecycle "second device" rows (device + iCloud) | Withdrawn (Revision 6) | Lifecycle screen ready; needs iCloud and the maintainer's devices |
| FR-012 | Lifecycle "remove a device" row, with the iCloud Keychain precondition | Pass (host); device Blocked | `keys_removal_rotates` (rotation, rewritten envelope, AlsoRemoveFromAppleAccount notice, removal final); lifecycle row Withdrawn (Revision 6) |
| FR-013 | Lifecycle sign-out, account switch, keychain off, reinstall and OS-backup rows | Withdrawn (Revision 6) | Keychain behaviour experiment ready; simulator shows the DLK as device-only AfterFirstUnlock |
| FR-014 | `cargo test -p kora-trust-lab keys_recovery_envelope`; lifecycle "lose every device" rows | Pass (host); device Withdrawn (Revision 6) | `keys_recovery_envelope`, `keys_wrong_recovery_key` (plan Revisions 3, 4) |
| FR-015 | Lifecycle walk-through on iPhone and Mac | Withdrawn (Revision 6) | Needs a paid team, the container and the maintainer's devices |
| FR-016 | `cargo test -p kora-trust-lab merge_simulator` | Pass | `merge_simulator`: 10,000 seeded runs, 0 failures; a mutation of the seek rule fails at seed 5 |
| FR-017 | `cargo test -p kora-trust-lab merge_rules_progress`, `merge_rules_played`, `merge_rules_no_autoplay` | Pass | `merge_rules_progress`, `merge_rules_played`, `merge_rules_no_autoplay` |
| FR-018 | `cargo test -p kora-trust-lab merge_rules_ignore_wall_time` (skewed clocks) | Pass | `merge_rules_ignore_wall_time` (±3 days of skew) |
| FR-019 | `cargo test -p kora-trust-lab merge_horizon_snapshot` | Pass | `merge_horizon_snapshot`; record sizes in ADR-013 |
| FR-020 | Deletion matrix runs (device + iCloud) | Pass (host); device Blocked; iCloud Withdrawn (Revision 6) | `deletion_*` (4 tests); deletion matrix screen ready |
| FR-021 | `cargo test -p kora-trust-lab envelope_` (padding buckets, tamper, swap, truncation, rollback); record inspection (SC-006) | Pass (host); records Withdrawn (Revision 6) | `envelope_*` 12 passed (buckets, tamper, swap, truncation, unknown format, rollback, bad length or padding) |
| FR-022 | ADRs 011-015 present; ADR-008 links them | Pass | ADRs 011-015 present (Proposed) with Evidence sections; ADR-008 links them |
| FR-023 | Guard rule and test; Release symbol scan in `apple.py test` | Pass | Guard rule plus `test_lab_stays_out_of_shipped_packages`; `apple.py test` Release checks: no lab symbols in Kora or KoraMac; negative check failed as expected |
| FR-024 | Network audit (SC-010); review that no Swift or Rust code sends listening data | Pass (review); audit Blocked | Source review found no networking but CloudKit and no logging (T052); network audit Blocked |
| FR-025 | `cargo test -p kora-trust-lab share_*` | Pass | `share_contract_cases`, `share_position_only_when_chosen` |
| FR-026 | `cargo test -p kora-trust-lab share_never_includes_private_or_tracking` | Pass | `share_never_includes_private_or_tracking` |
| FR-027 | Device share cases: only the share sheet receives content; no share record outside the vault | Pass (simulator); device Blocked | The harness passes the share sheet only the contract items; nothing logged |
| FR-028 | Threat model sharing section | Pass (draft) | Threat model Sharing section |
| SC-001 | Maintainer review of the threat model | Pending | Maintainer review of docs/trust/threat-model.md |
| SC-002 | Quickstart step 1 on iPhone and Mac | Pass (iOS simulator); device Blocked | Simulator crash and relaunch: 0 matches in 26 container paths and in trust_scan.py |
| SC-003 | `vault_*` tests plus quickstart step 2 | Pass (host, iOS simulator) | 0 replacement vaults, 0 plaintext copies, bytes unchanged in every case |
| SC-004 | `merge_simulator` (at least 10,000 runs, 0 failures) | Pass | 10,000 runs, 0 failures (`merge_simulator`) |
| SC-005 | Quickstart step 4 | Withdrawn (Revision 6) | Needs iCloud |
| SC-006 | Quickstart step 5 | Withdrawn (Revision 6) | Needs iCloud |
| SC-007 | Quickstart step 3 | Blocked | Needs a physical iPhone |
| SC-008 | Maintainer accepts or rejects ADRs 011-015 | Pass | All five accepted by the maintainer on 2026-12-25 (ADR-014 ahead of its device measurements) |
| SC-009 | `share_*` tests plus quickstart step 6 | Pass (host, simulator); device Blocked | `share_*` and the harness share cases |
| SC-010 | Quickstart step 7 | Blocked | Full-session mode ready; needs iCloud and a network monitor |
| Construction review | A focused review of kora's envelope, nonces, associated data and key derivation (maintainer, a second model or an external reviewer) before #83 | Pending | Brief in construction-review.md; the maintainer names the reviewer |
| `cipher_memory_security` | Lab timings on iPhone with it on and off; keep it only if acceptable | Partial | iOS simulator: on ≈3.0/3.7/1.4 ms, off ≈2.7/2.8/1.2 ms (open, 1,000 writes, query); iPhone measurement Blocked |
| Repository checks | All commands in AGENTS.md "Changes and checks" | Pass | See tasks.md T055 |

## Revisions

<!-- Append approved changes to the plan here instead of rewriting it. -->

Found during implementation (2026-12-19); all four accepted by the maintainer
on 2026-12-25 and implemented. Items 1-3 clarify details the plan left open;
item 4 changes an approved choice.

1. **Vault key check** (clarification). SQLCipher reports a wrong key and a
   damaged first page with the same error, but the data model separates
   `unavailable` from `damaged`. The lab writes `<vault>.keycheck`: an
   XChaCha20-Poly1305 tag over a fixed message, under a key derived with
   HKDF-SHA256 (`kora/vault-check/v1`) from the vault key. It holds no usable
   key (FR-008). With a verified key, any decryption or integrity failure is
   `damaged`; with no key check, an unreadable vault is `unavailable`.
2. **Which records the rollback pin applies to** (clarification). FR-010 keeps
   records sealed under an older root key readable, while the sync record
   contract refuses records below the pin. The lab applies the pin to the
   records that carry key state (device registry, kind 3; recovery envelope,
   kind 4) and to root keys received from iCloud Keychain. Change batches and
   snapshots sealed under an older version stay readable; replaying an old
   change is harmless because merging is idempotent.
3. **Recovery envelope outer layer** (clarification). A device that has lost
   everything has no root key, so a kind 4 record can't be sealed under a
   root-derived key. Its outer layer uses a key derived with HKDF-SHA256
   (`kora/recovery-record/v1`) from the recovery recipient, which the
   listener's recovery key can recompute. The recipient is stored only inside
   encrypted records, so Apple can't open this layer.
4. **Post-quantum recovery key** (accepted and implemented 2026-12-25). age 0.13
   deprecates X25519 recipients in favour of `age::pq` (ML-KEM-768 hybridized
   with X25519). The recovery envelope may sit in iCloud for years, so a
   harvest-now, decrypt-later attack is relevant to it. The switch is a
   one-type change (same API; identities start `AGE-SECRET-KEY-PQ-1`).
   `RecoveryKey` and `wrap_root` now use `age::pq`; classic X25519 identities
   are refused, and the envelope pads to the 2 KiB bucket (2,093 bytes).
5. **Shared kafkade vault format** (accepted 2026-12-26, not implemented).
   [ADR-016](../../docs/adr/016-shared-vault-format.md) moves kora to the
   [shared vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md).
   It replaces the sync record contract's envelope, the vault key check, the
   recovery envelope and the backup key, and changes D1 C: the root key stays
   on the device unless the listener turns on iCloud Keychain, and a second
   device joins with the recovery code or a device QR code. The lab keeps its
   own formats as prototype evidence.
6. **Device tasks that test the replaced format are withdrawn** (2026-12-26,
   not implemented). The maintainer kept only the experiments that agree with
   the shared vault format. Withdrawn: T034 to T037 (kora's own CloudKit zone
   and random record names, and the key walk-through with a root key synced by
   default) and T044 (inspecting kora's own records). T045 and T046 keep only
   their on-device rows. Kept: T028 and T029 (the library at rest, file
   protection and memory), T050 (sharing), T051 (network audit, without the
   withdrawn sync steps) and T060. The shared format's sync, key changes and
   record inspection are proved in kafkade-core's Phase 3.

## Approval

<!--
  Only the maintainer approves. Implementation needs its own explicit
  authorization, recorded as a separate row.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-19 | Plan | Accepted by the maintainer, including the policy changes listed under Constitution Check (the `kora-trust-lab` guard rules and dependencies, `deny.toml` exceptions judged for kora, the FR-012 revision) and the sibling-review additions, with D1 C kept. ADRs 011-015 stay Proposed until the maintainer accepts them explicitly. Tasks and implementation not yet authorized. |
| 2026-12-19 | Implementation | Tasks accepted and implementation authorized by the maintainer (`/speckit-implement`). Device and iCloud tasks stay Blocked until the maintainer runs them. |
| 2026-12-25 | ADRs and Revisions | ADRs 011-015 accepted by the maintainer, ADR-014 ahead of its device measurements; plan Revisions 1-4 accepted, with Revision 4 (post-quantum recovery key) implemented. Device runs that need the developer team are deferred until the maintainer's enrollment is ready. |
| 2026-12-26 | Revision 5 | ADR-016 accepted by the maintainer: kora adopts the shared kafkade vault format, partly superseding ADRs 011 and 012 and amending ADR-014. |
| 2026-12-26 | Revision 6 | Accepted by the maintainer: keep only the device tests that agree with the shared vault format. |
