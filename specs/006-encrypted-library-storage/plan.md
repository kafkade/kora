# Implementation Plan: Encrypted library storage on kafkade-core

**Branch**: `006-encrypted-library-storage` | **Date**: 2026-12-29 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/006-encrypted-library-storage/spec.md`
(accepted 2026-12-29, decisions D1 to D4 as option A)

## Summary

Keep spec 004's library on the device, always encrypted, through kafkade-core
v0.3.0 (Revision 2, proposed; first planned on v0.2.2), without changing a rule
or screen:

- **Store**: a new Rust crate, `kora-store`, implements spec 004's `LibraryStore`
  over `kafkade-store` (SQLCipher on CommonCrypto, inspecting before deciding,
  creating a library that appears only once migrated, safe opening, kora's
  schema as a migration set) and passes the same conformance suite, which moves into an
  opt-in module of `kora-library` so both stores run it.
- **Launch**: Rust makes the library id and key with `kafkade-crypt` and decides
  every launch step; Swift keeps the key with `KafkadeKeychain`, protects the
  folder with `KafkadeProtection`, and writes one plain pointer that names the
  library. A library that can't be opened is reported with its own message and
  never replaced.
- **Apps**: an encrypted `Library` constructor, startup states, refusal messages
  with only Try again and Get help, the app switcher cover on iPhone, and FR-005's
  wording in place of spec 004's notice.
- **Checks**: the four shared checks in Rust on every pull request, at least
  1,000 abrupt stops as evidence, `kafkade-scan` over the simulator container, and
  Release checks that no OpenSSL or test code ships.

Three pull requests. The third, which makes the apps save, merges only once
issue #105 is closed (FR-017).

**Spec impact**: none to this spec. Spec 004 gets the revision D1 A asks for:
Story 7, FR-037 to FR-041 and SC-009 to SC-011 point here, and its data model's
Stage 2 note on the unsubscribe marker moves to #83
([research R4](research.md#r4-koras-schema-and-the-seven-guarantees)). That
revision is made in PR 1, after `main` is merged in.

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned, edition 2024); Swift 6 language mode;
Xcode 26.0 or later; Python 3.11+ for scripts. All unchanged.

**Primary Dependencies**: kafkade-core `v0.3.0` from its Git tag (Revision 2;
the plan was first accepted on `v0.2.2`): `kafkade-crypt`,
`kafkade-store` (feature `sqlcipher`), `kafkade-testkit` (tests only), and the
Swift products `KafkadeKeychain`, `KafkadeProtection` and `KafkadeTestSupport`
(tests only). `rusqlite` 0.44 with `bundled-sqlcipher` (SQLCipher 4.21.0), already
locked by the trust lab; v0.3.0 changes neither, and its Swift modules are
unchanged from v0.2.2 ([R45](research.md#r45-taking-kafkade-core-v030)). No other
new package.

**Storage**: One SQLCipher 4 library per device in the shared
[vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library),
version 0, with kora's data version 1; a plain pointer file; one device-only
Keychain item ([data-model.md](data-model.md)).

**Testing**: `cargo test`, including spec 004's conformance suite and generated
sequences over the encrypted store, the refusal table and launch tables A and B, and
`kafkade-testkit`'s C1 to C4; Swift Testing for `KoraKit` with the Keychain
double; XCUITest on iPhone; `kafkade-scan` and `trust_scan.py` over the simulator
container; manual checks in [quickstart.md](quickstart.md), some on a device.

**Target Platform**: iPhone on iOS 17.0+, Mac on macOS 14.0+, Apple Silicon.
Unchanged. The Rust crates still build and test on Linux, with the system OpenSSL.

**Project Type**: Native mobile and desktop apps over a shared Rust library

**Performance Goals**: None set. SC-007 records how long a library of 200 shows and
50,000 episodes takes to open, as an N-02 baseline.

**Constraints**: Encryption always on, no fallback; a refusal changes nothing; no
key, path, title, address or listening state in any message, log or error;
temporary storage in memory; no network at launch; no Face ID (D2 A).

**Scale/Scope**: 1 new crate, 1 migration step of 8 tables, 7 new exports, a
startup flow with 23 refusal categories and 3 notices (Revision 2 removes
`IncompleteLibrary`; the earlier figure of 20 was a miscount), 3 pull requests

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Pre-research | Post-design | Revision 2 (proposed), pre and post design |
| --- | --- | --- | --- | --- |
| I. AGENTS.md: Non-negotiable boundaries | Rust owns state, crypto choices and decisions; Swift owns Keychain, files and UI. Encryption always on, no plaintext fallback, no replaced vault. Shared format linked, not copied. Private feeds are credentials. `kora-feed` and `kora-library` stay free of I/O; legacy and trust lab stay out | Pass | Pass: [ADR-018](../../docs/adr/018-encrypted-library-store.md), [launch](contracts/launch.md), [refusals](contracts/refusals.md), [R5](research.md#r5-keys-across-rust-and-swift) | Pass: decisions still in Rust (tables A and B); the vault format's key-reuse rule is linked and applied, not copied ([R48](research.md#r48-reusing-a-saved-key-fr-004)); the store's names only through its API ([R50](research.md#r50-the-stores-names-only-through-its-api)); no plaintext path added |
| I. AGENTS.md: Changes and checks | Typed boundary, table-driven tests, documented commands, `cargo deny` licences, existing CI jobs | Pass | Pass: new checks run inside existing commands; no new CI job | Pass: one dependency tag changes; no new package, licence or job; tests renamed or added inside existing commands |
| I. AGENTS.md: Git Policy | Agents stage and propose commits | Pass | Pass | Pass: Revision 2 is left unstaged for review; nothing committed |
| II. Product truth and scope | R-07 and N-04; with spec 004, R-03, R-06 and N-03. Sync, backups and deletion stay out | Pass | Pass: no sync key, recovery code or erase action | Pass: scope unchanged |
| III. Approval gates | Spec accepted 2026-12-29; plan, ADR-018, tasks and implementation separately | Pass | Pass | Pass: Revision 2, its spec changes and Q9 await the maintainer; no approval recorded |
| IV. Evidence over claims | Every FR and SC has a named check; device and #105 items are Blocked | Pass | Pass | Pass: Verification rows updated; each v0.3.0 claim checked against the tag's source |
| V. Git and tracker boundaries | No issue changes; the pilot report is posted by the maintainer | Pass | Pass | Pass |
| VI. Specs are not releases | `Unreleased` entries only; no release before #105 | Pass | Pass | Pass |

**Policy changes that approving this plan approves** (none is a violation, so
Complexity Tracking is empty):

1. `scripts/check-boundaries.py`: a fifth active package, `kora-store`, with the
   direct dependencies in ADR-018; `kora-store` added to `kora-ffi`; no file,
   network or process access in `kora-store`'s sources outside `src/tests/`;
   `kafkade-testkit` and `kora-library`'s `conformance` feature only as
   dev-dependencies.
2. Workspace `Cargo.toml` gains `[workspace.dependencies]` for kafkade-core by
   tag; `deny.toml`'s Git source comment and the `sqlcipher-src` and `foldhash`
   comments name `kora-store`.
3. `scripts/apple.py`: Release checks for OpenSSL, `KafkadeTestSupport`,
   `kafkade_testkit`, the conformance module, the UI test key support and, from
   PR 3, the in-memory constructor; `test` runs `kafkade-scan`, installed from the
   `v0.3.0` tag.
4. Both apps gain a Keychain access group entitlement and its Info.plist copy.
5. `apple/KoraKit/Package.resolved` becomes a tracked file.
6. Wording in AGENTS.md, PRODUCT.md, `docs/release-alpha.md` and
   `docs/trust/threat-model.md` about what saves, reviewed with PR 3.

## Project Structure

### Documentation (this feature)

```text
specs/006-encrypted-library-storage/
├── spec.md
├── plan.md                    # this file
├── research.md                # Phase 0
├── data-model.md              # Phase 1
├── quickstart.md              # Phase 1
├── contracts/
│   ├── storage.md             # EncryptedStore on kafkade-store
│   ├── launch.md              # finding, creating and opening the library
│   ├── library-boundary.md    # Rust ↔ Swift: keys, constructors, KoraKit
│   ├── refusals.md            # each refusal, its message and actions
│   └── shared-checks.md       # C1 to C4, SC-002 and the app scan
├── checklists/requirements.md
├── pilot-report.md            # PR 1 onwards, for kafkade-core#25
└── tasks.md                   # /speckit-tasks, not created here
docs/adr/018-encrypted-library-store.md   # Proposed with this plan
```

### Source Code (repository root)

```text
Cargo.toml                          # members += crates/kora-store; [workspace.dependencies]
deny.toml                           # comments only
crates/kora-library/
├── Cargo.toml                      # feature conformance = []
├── src/conformance.rs              # the suite, sequences generator and model, moved
└── tests/store_conformance.rs      # invokes the module for MemoryStore and the wrapper
crates/kora-store/
├── Cargo.toml                      # publish = false
├── README.md
├── migrations/001_initial_schema.sql
├── src/
│   ├── lib.rs                      # EncryptedStore, Refusal, OpenNotices
│   ├── schema.rs                   # the migration set
│   ├── store.rs                    # LibraryStore queries and commit
│   ├── launch.rs                   # plan_launch (table A), LaunchFacts, LaunchStep
│   ├── inspection.rs               # table B over kafkade_store::inspect
│   ├── pointer.rs                  # the pointer's bytes
│   ├── codec.rs                    # row codec: addresses, codes, chapters
│   ├── keys.rs                     # ids and keys from kafkade-crypt
│   └── tests/                      # cfg(test): conformance (with the store's own fault),
│                                   # shared checks, refusal builders
└── tests/                          # reopening, launch table, round-trips, sequences
crates/kora-ffi/
├── Cargo.toml                      # + kora-store; feature memory-backend (PR 3)
├── src/library.rs                  # Store enum; create/open constructors, notices
└── src/launch.rs                   # read_pointer, pointer_bytes, plan_launch, new ids and keys
apple/
├── project.yml                     # entitlements, Info.plist key
├── Kora/Kora.entitlements          # keychain-access-groups
├── KoraMac/KoraMac.entitlements    # + keychain-access-groups
├── KoraKit/Package.swift           # + KafkadeKit 0.3.0, Security, CoreFoundation
├── KoraKit/Package.resolved        # tracked
├── KoraKit/Sources/KoraKit/        # LibraryLock, LibraryVault, FolderProtection, LibraryItems,
│                                   # startup in LibraryModel, messages, UI test fixture
├── KoraKit/Tests/KoraKitTests/     # LibraryVaultTests, messages, secrecy
├── Shared/                         # StartupView, RefusalView, GetHelpView, KoraCover,
│                                   # KoraSheet, NoticeBanner; FR-005 wording (PR 3)
└── KoraUITests/                    # reopen, interruption, cover; sentinels
scripts/                            # policy changes above, with tests
docs/trust/threat-model.md          # backups excluded, rollback journal (PR 3)
```

**Structure Decision**: One new crate keeps saving apart from the rules (ADR-017)
and from UniFFI; the Apple layout from specs 002 and 004 is unchanged.

### Delivery

| PR | Content | Done when |
| --- | --- | --- |
| 0 | The maintainer merges `main` (with #121) into this branch | `kora-library` and the `Library` object exist here |
| 1 | `kora-store`: schema, `EncryptedStore` with `MemoryStore` parity, the inspect-first create and open (table B), launch decisions (table A, fail closed), pointer, keys; the suite moved into `kora-library`'s `conformance` module; refusal and launch tables; concurrency of first launch (lock file, in Rust tests); C1 to C4 in Rust with kora-owned points and outcome oracles; `kora-store`'s own diagnostics tests; guard, Cargo and deny changes; spec 004's revision; ADR-018; `pilot-report.md` | Rust checks pass on Linux and macOS; the SC-002 evidence command totals at least 1,000 qualifying stops on each. No `kora-ffi` or app change |
| 2 | `kora-ffi`: the exports, the `Store` enum, its diagnostics tests, and `kora-store` in its allow-list with a regression test; `KoraKit`: `LibraryLock`, `LibraryVault`, `FolderProtection`, startup states, messages, Get help, notices, `KoraSheet` and cover; KafkadeKit; entitlements; Release checks on linked inputs; `kafkade-scan` as plumbing. The apps still start in memory | `apple.py test` passes; `KoraKit`'s launch and refusal tests pass; no app saves yet |
| 3 | The apps open the encrypted library; `in_memory()` removed and `memory-backend` test-only, with `kora-ffi` and `KoraKit` tests moved to encrypted fixtures; spec 004's notice replaced (FR-005); saving-app UI tests (reopen, refusal, interruption and scan); docs and threat model; device evidence; changelog | **Merge**: only after #105 closes with its ADR accepted (FR-017). **Evidence**: each item Pass or Blocked with its gate (quickstart § Evidence gates). **Distribution**: none (R-12); saving builds only on the maintainer's devices with the maintainer's own test data until kafkade-core's Phase 4 (Q3), confirmed by the maintainer on PR 3's checklist |

Spec 004's PRs 3 and 4 merge on their own schedule; this spec's app evidence for
import, Up Next and played state waits for them (quickstart § Evidence gates).
Whichever of spec 004 PR 3 and this PR 3 merges second adds the export sentence
to the FR-005 notice, with its test.

### Open questions

Q1 to Q8 were answered by the maintainer on 2026-12-29. Q9 is new in Revision 2
and open ([below](#revision-2-proposed-2026-12-29-not-yet-accepted)).

| # | Question | Proposal | Source |
| --- | --- | --- | --- |
| Q1 | Continuing an unfinished creation may reuse the key item that creation saved, although FR-004 says "never while either exists" | **Decided 2026-12-29 (maintainer: the safest option against leakage):** allow it only for a pointer marked `creating` for the same library id, with no database, since no data was ever encrypted with that key; refusing would strand that key, and a second key would orphan it. FR-004 clarified to match | [R6](research.md#r6-finding-the-library-at-launch-and-when-to-create-one) |
| Q2 | How to keep saving from shipping before #105 | **Decided 2026-12-29 (maintainer):** the merge-order gate: PR 3 merges only after #105 closes; no build switch | [R11](research.md#r11-ordering-and-the-105-gate) |
| Q3 | The vault format is version 0, "for test data only", and the threat model wants kafkade-core's outside review before real data | **Decided 2026-12-29 (maintainer):** yes; saving builds are for the maintainer's own testing until kafkade-core's Phase 4 | R11 |
| Q4 | The Mac's Keychain access group needs a team-signed app; CI builds it unsigned | **Decided 2026-12-29 (maintainer):** wait for the maintainer's team ID; until then CI and local checks use unsigned builds, and the Mac Keychain access-group path stays a blocked manual check | [R9](research.md#r9-the-apps) |
| Q5 | What Get help shows | **Decided 2026-12-29 (maintainer):** Get help links to kora's wiki at `https://kora.kafkade.com`, to be built in kafkade/app-sites; nothing is sent | [R10](research.md#r10-refusals-and-messages) |
| Q6 | A known key for the app container scan | **Decided 2026-12-29 (maintainer):** yes, as proposed | [R8](research.md#r8-the-shared-checks-and-their-cost) |
| Q7 | `deny.toml` asks that kafkade-core's version check cover kora before kora depends on it | **Decided 2026-12-29 (maintainer):** confirmed; kafkade-core's version check covers kora | [R2](research.md#r2-taking-kafkade-core-v022) |
| Q8 | Disk full during a commit closes the store until the next launch | **Decided 2026-12-29 (maintainer):** accepted for alpha | [storage](contracts/storage.md) |
| Q9 | What on this device proves a first creation is unfinished, so a pointer restored from a backup can't pass for one | **B** (maintainer, 2026-12-29, with Revision 2): the library's folder itself, made before the key is saved and excluded from backups; the separate marker file goes | [R49](research.md#r49-the-local-record-of-an-unfinished-creation-q9) |

## Complexity Tracking

No violations. The policy changes above are explicit approvals, not exceptions to a
principle.

## Architecture decisions

- [ADR-018](../../docs/adr/018-encrypted-library-store.md) (Accepted 2026-12-29): the
  encrypted store is a new crate, `kora-store`, over kafkade-core v0.3.0 by tag;
  SQLCipher on CommonCrypto in the apps and the system OpenSSL only for Linux
  tests; Rust decides launch steps and Swift moves bytes; one library per device,
  found through a plain pointer.
- ADR-014, ADR-016 and ADR-017 are used as they are. ADR-014's level is confirmed
  on a device in PR 3; a contrary result reopens it.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: The first saved kora format: the vault
  format's local library at version 0, kora's migration set `kora-library` at
  step 1, and the pointer at version 1 ([data-model.md](data-model.md)). Nothing
  exists to migrate: spec 004's builds save nothing. A newer data version or
  pointer is refused, never opened or changed (FR-010). Step 1 may still change
  until PR 3 merges; afterwards a fingerprint test freezes it and changes are new
  steps. Sync adds its operation log as a later step. kafkade-core's Phase 4 will
  move the vault format to version 1 and refuse version 0 (Q3).
- **Failure and interruption handling**:

  | Interruption or failure | State left behind |
  | --- | --- |
  | Stop during a commit | The change is absent; SQLite's journal rolls it back at the next open (repair, with a notice) |
  | Stop during first creation | Pointer `creating`; the next launch continues or opens it ([launch](contracts/launch.md) rows A16, A18, A19, A21) |
  | Key item missing, unreadable or wrong | Refused; files and item unchanged |
  | Device not unlocked since restart | Waits; opens when protected data is available |
  | Library damaged, wrong key, unknown | Refused; files unchanged |
  | Newer kora's library | Refused; files unchanged, except after a needed rollback (FR-008's exception, P9) |
  | Protection or exclusion doesn't read back | Refused before anything is written |
  | Two processes at first launch, or a second copy while one is open | The library lock, held while a process has the library, lets one in; the other gets `Busy` |
  | A failure after an accepted library begins maintenance | The library closes; only the changes refusals.md § After maintenance began lists |
  | Finishing a creation fails before the pointer is durably `created` | The library is never handed to the app; the next launch opens it (row A16) |
  | Library files without a pointer, or unknown files | Refused; nothing created |
  | Leftovers of an interrupted creation or key-check write | Never a library; the store removes its own; kora decides from the library's files (vault format) |
  | Disk full during a change | The change is absent; the store closes; the library opens at the next launch |
  | Another copy of kora holds it | Busy, after one retry |
  | New device restored from a backup | A new, empty library, with a notice kept until dismissed |
  | Same device restored from its own encrypted backup | Key item without folder: refused as `LibraryMissing`; deleting kora is the way out until #85 |

- **Security boundaries**:
  - Keys: made by `kafkade-crypt` in Rust, kept only in a device-only Keychain
    item (`AfterFirstUnlockThisDeviceOnly`, no Face ID, never synced). They cross
    UniFFI as 32 bytes at most twice a launch; Rust zeroizes its copies; the
    UniFFI and Swift copies aren't zeroed (pilot report P2).
  - Everything in the library, including private feed addresses, is encrypted by
    SQLCipher; temporary storage stays in memory; journals are encrypted pages.
  - The library folder is excluded from device backups. The pointer, holding only
    a random id, isn't.
  - Errors are categories. No path, key, id or content in a message, log or error;
    `secrecy::check` and the scans prove it.
  - The iPhone app switcher shows a cover; the Mac restores no window.
- **Unchanged guarantees**: spec 004's rules, screens and conformance suite; no
  telemetry or account; no network at launch; `kora-feed` and `kora-library` do no
  I/O; the trust lab and legacy code stay out of the apps; no publishing; **CI
  Pass** and existing job names.

## Verification *(mandatory)*

Test names are planned; `/speckit-tasks` fixes them. "Store" is
`cargo test -p kora-store --locked`; "Apple" is `python3 scripts/apple.py test`;
"Manual n" is a step in [quickstart.md](quickstart.md).

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `python3 scripts/check-boundaries.py`; review: no crypto, key derivation or Keychain code in kora; Store `provider_is_commoncrypto` (macOS); Apple Release check on resolved features, native link inputs and both final apps (no OpenSSL); `Cargo.lock` and `Package.resolved` at `v0.3.0` | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `python3 scripts/check-boundaries.py` passed; `provider_is_commoncrypto` passed; `python3 scripts/apple.py test` passed (87 KoraKit tests on the Mac and the Simulator, 19 iPhone UI tests, the stopped-write sequence, the Release checks and both container scans), its Release check covering resolved features, link inputs and both final apps; `Cargo.lock` and `apple/KoraKit/Package.resolved` take kafkade-core `v0.3.0` |
| FR-002 | Store: `conformance` over `EncryptedStore` (all seven); `parity` tests against `MemoryStore` including `repeated_show_write_uses_the_last`; `cargo test -p kora-library --all-features --locked` unchanged results | Pass on macOS (2026-12-29, PR 1) and Linux (CI's Validate (ubuntu-24.04) job on #122's merge, `f474494`, run 52683631530) | macOS 27.3, Apple Silicon, Rust 1.100.1: `cargo test -p kora-store --locked` passed, 72 tests (`tests::conformance::encrypted_store::*` all 7, `--test parity` 3); `cargo test -p kora-library --all-features --locked` passed, 44 tests, the same list and results as before the suite moved, in both `--no-default-features` and `--all-features` (T007); `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` and `cargo fmt --all -- --check` passed |
| FR-003 | Store: `reopening_keeps_everything`, generated sequences reopened; Manual 1, 2 | Blocked: device (Manual 1, 2) | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `reopening_keeps_everything` and the generated sequences reopened passed; UI tests `testLibrarySurvivesRelaunch` (shows, episodes and a dropped episode's state after relaunching offline) and `testRemovedShowStaysRemoved` passed in the Simulator |
| FR-004 | Store: `launch` tests (rows A4, A5, A11–A22, `fail_closed`, `restored_creating`, `leftovers_never_decide`), `inspection_table` (B3, B4), `concurrent_first_launch`, `shared_checks::creation` (incl. `leftover_does_not_block_key_reuse`), `failure_phases` (each `CreateError`); Apple: `LibraryVaultTests.createsOnlyWhenNothingExists`, `finalizationFailureClosesBeforeHandOff`, `LibraryLockTests` (two processes); Manual 5 | Blocked: device (Manual 5) | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: every named `kora-store` test passed in both workspace runs; `createsOnlyWhenNothingExists`, `finalizationFailureClosesBeforeHandOff` and `LibraryLockTests` (two processes) passed; `launchMakesNoRequests` now creates and opens the library through `LibraryVault` |
| FR-005 | Apple: UI test `testLibraryLivesOnThisDevice`; source check that spec 004's notice text is gone; Manual 4 | Blocked: device (Manual 4) | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: UI tests `testLibraryLivesOnThisDevice`, `testEmptyStateSaysWhereTheLibraryIsKept` and `testNoticeIsShown` passed; `apple.py`'s source check rejects spec 004's notice text (`RetiredNoticeTests`) and passed |
| FR-006 | Store: `shared_checks::changes::*` with outcome oracles; `commit_is_all_or_nothing`; Apple: the host-controlled refresh sequence (`testRefreshPausesInWrite`, scan, `testRecoverAfterPause`); the import sequence | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `shared_checks::changes::*` and `commit_is_all_or_nothing` passed; `apple.py`'s stopped-write sequence passed for a refresh and an import: each paused write left a non-empty journal and a changed database, kora had exited, both scans found nothing, and `testRecoverAfterPause` and `testRecoverAfterImportPause` found exactly the earlier state |
| FR-007 | Store: `journal_repaired_only_with_matching_key_check` (B10, B11), `key_check_repaired_after_classification` (a failed repair closes the library as `maintenance_failed`), `key_check_newer_during_repair`, `migration_stop_after_key_check_repair`; `failure_phases`; Apple: `repairNoticeIsShown`, `startedAgainSurvivesAStop`, `LibraryVaultTests.failurePhases` | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: the named `kora-store` tests and `failure_phases` passed; `repairNoticeIsShown`, `startsAgainWithTheNoticeUntilDismissed` (for the unwritten `startedAgainSurvivesAStop`, Revision 6 item 7) and `failurePhases` passed; both recoveries show the repaired-write notice |
| FR-008 | Store: `refusal_table` and `inspection_table` (byte-for-byte, classify phase), `refused_after_rollback` and `not_started_hot_journal` (the stated exception, `rolled_back` set), `incoming_wal_vault_is_refused_unchanged` (byte-identical, L21, L27); `failure_phases` (creation and maintenance failures, including the failing step's cleanup); Apple: `everyRefusalHasItsOwnMessage`; Manual 6 | Blocked: device (Manual 6) | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `refusal_table`, `inspection_table`, `refused_after_rollback`, `not_started_hot_journal`, `incoming_wal_vault_is_refused_unchanged` and `failure_phases` passed; `everyRefusalHasItsOwnMessage` passed; UI test `testRefusalShowsItsActions` (key missing) passed |
| FR-009 | Store: `launch` tests (no refusal row writes); Apple: `refusalOffersOnlyTryAgainAndHelp`; Release check: no in-memory constructor or `MemoryStore` linked (PR 3) | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: the `launch` tests passed; `refusalOffersOnlyTryAgainAndHelp` and UI test `testRefusalShowsItsActions` (Get help only, no library made in its place) passed; the Release check found no `inMemory` or `memory_with_ids` in either final app, Debug or Release, and no `MemoryStore` in the Release apps, and no Apple build resolves `memory-backend` |
| FR-010 | Store: `newer_library_is_refused` (standing `Newer`, newer pointer), `newer_key_check_is_refused` (L11, B15), `key_check_newer_during_repair` (L17), `refused_after_rollback` | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `newer_library_is_refused`, `newer_key_check_is_refused`, `key_check_newer_during_repair` and `refused_after_rollback` passed |
| FR-011 | Store: `c1_*`, `c2_*`, `shared_checks::{changes, creation, opening}`; Apple: `kafkade-scan` after a non-empty `library.db` is seen | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `c1_*`, `c2_*` and `shared_checks::{changes, creation, opening}` passed; `apple.py` scans only after finding a non-empty fixture database (T088), and kafkade-scan found nothing after the UI tests and while each write was stopped |
| FR-012 | Store: `c2_no_key_in_files_or_text` with content and path sentinels; `cargo test -p kora-ffi --locked` `errors_carry_no_text`; Apple: `messagesCarryNoContent`, source check | Pass (2026-12-30, PR 2) | macOS 27.3, Apple Silicon: `cargo test -p kora-store --locked --lib tests::scans` passed (PR 1); `cargo test -p kora-ffi --locked --test diagnostics` 3 passed (`errors_carry_no_text` over every `KoraError` and `OpenFailure`, `launch_values_carry_no_ids_or_names`, `a_failed_open_reports_no_path`); `swift test` `DiagnosticsTests` 2 passed (`messagesCarryNoContent`, `aRefusedOpenCarriesNoPath`); `apple.py`'s source check forbids logging. Review (T086): no logging outside `kora-store`'s test code; every upstream and Foundation error is reduced to a category where it is caught; KoraKit opens the lock, the pointer and folders, never a library file |
| FR-013 | Apple: `FolderProtectionTests` (fail closed: empty or rootless inspection, Mac exclusion, Simulator recorded apart), `LibraryVaultTests.protectionRunsWithoutAConnection`; Manual 7 | Blocked: device (Manual 7) | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, 2026-12-31, PR 3: `FolderProtectionTests` and `LibraryVaultTests.protectionRunsWithoutAConnection` passed; the Simulator reports no protection class, recorded apart and never device evidence |
| FR-014 | Apple: `LibraryItemsTests.itemIsDeviceOnlyAfterFirstUnlock`; review: no `replacing: true`, no synchronizable item; signed Mac path | Blocked: signed Mac path until the team ID (Q4) | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, 2026-12-31, PR 3: `LibraryItemsTests.itemIsDeviceOnlyAfterFirstUnlock` passed; review: every save uses `replacing: false` and no item is synchronizable |
| FR-015 | Apple: UI test `testAppSwitcherShowsCover` (root, each sheet, remove alert); source check for `KoraSheet`; Manual 9 | Blocked: device (Manual 9) | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, 2026-12-31, PR 3: UI test `testAppSwitcherShowsCover` and `apple.py`'s `KoraSheet` source check passed |
| FR-016 | Store: `temporary_storage_stays_in_memory`; `refusal_table` L19, L20 via the mapping; boundary check: no `temp_store` in kora | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `temporary_storage_stays_in_memory` and `refusal_table` passed; `python3 scripts/check-boundaries.py` (no `temp_store` in kora) passed |
| FR-017 | Merge record: #105 closed with its ADR accepted before PR 3 merges | Pass | #105 closed on 2026-12-31 with ADR-019 accepted on 2026-12-30, before PR 3 merges; its identity rules are built into migration step 1 (T101, Revision 5) |
| FR-018 | `pilot-report.md` lists P1 to P15, each with its status in v0.3.0 ([R53](research.md#r53-the-pilot-report-against-v030)), and any later cases; posted to kafkade-core#25 by the maintainer | Pending: the maintainer posts to kafkade-core#25 | `pilot-report.md` lists P1 to P15 with their status in v0.3.0, and P16 to P23 found while implementing (2026-12-31, PR 3) |
| SC-001 | Store: `reopening_keeps_everything`; Manual 1, 2 on iPhone and Mac (both restarts) | Blocked: device (Manual 1, 2) | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `reopening_keeps_everything` passed; UI tests `testLibrarySurvivesRelaunch` and `testRemovedShowStaysRemoved` passed in the Simulator |
| SC-002 | `KAFKADE_TESTKIT_RUNS=128 cargo test -p kora-store --locked --lib shared_checks::changes -- --show-output` on macOS and on Linux; the printed `points` and `runs` of qualifying tests sum to ≥ 1,000 each | Pass on macOS (2026-12-29, PR 1) and Linux (2026-12-30) | macOS 27.3, Apple Silicon: 11 qualifying tests passed, each `points=4 runs=128`, so 44 points + 1,408 runs = **1,452 stops**, in 31.6 s. Ordinary CI (32 runs per test): 44 + 352 = 396 stops, 6.5 s on the same Mac. Stop points are named `kora.before-commit` and so on (pilot report P16). Linux: Ubuntu 24.04.5 LTS (aarch64, `ubuntu:24.04` container under Podman on the Mac, `libssl-dev` as on CI's runner), Rust 1.100.1, `main` at `07c2282`: the same 11 tests passed, each `points=4 runs=128`, so **1,452 stops**; the test binary ran in 8.44 s |
| SC-003 | Store: `refusal_table`, `inspection_table` and `launch` byte-for-byte comparisons of folder, pointer and key item; `refused_after_rollback` and `not_started_hot_journal` as the exception; creation and maintenance failures checked against their listed changes | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `refusal_table`, `inspection_table` and the `launch` tests compare folder, pointer and key item byte for byte; `refused_after_rollback` and `not_started_hot_journal` hold the stated exception; `failure_phases` checks creation and maintenance failures against their listed changes; all passed |
| SC-004 | Store: `c1_*`, `shared_checks::*` scans; Apple: `kafkade-scan` and `trust_scan.py` after the scripted and interrupted UI sessions | Pass | macOS 27.3.1, Apple Silicon, Xcode 27.3, the `kora tests` iPhone Simulator, Rust 1.100.1, 2026-12-31, PR 3: `c1_*` and `shared_checks::*` passed; kafkade-scan and `trust_scan.py` found nothing after the scripted UI tests and while each stopped write's journal was on disk |
| SC-005 | Manual 7 on an iPhone device, the Simulator (recorded apart) and the Mac | Blocked: device (Manual 7) | |
| SC-006 | kafkade-core#25 records kora as passing | Blocked: maintainer posts the evidence and kafkade-core records the result (Manual 12) | |
| SC-007 | Manual 11 on the maintainer's iPhone and Mac | Blocked: device (Manual 11) | |

## Revisions

<!-- Append approved changes to the plan here instead of rewriting it. -->

### Revision 1 (proposed 2026-12-29 after independent review; not yet accepted)

An independent review (`/speckit-analyze` and a second model) found two critical,
many high and some medium issues. Every finding was checked against the
documents, kafkade-core `v0.2.2` and kora's `main`; all stand, except one claim in
C6 (below). D1–D4, FR-004 as clarified by Q1, and Q1–Q8 are unchanged. Research
items R13–R20 hold the reasoning; this table says what changed and where.

| Finding | Change | Where |
| --- | --- | --- |
| D1 | Discovery fails closed: first creation only with no pointer and nothing in `libraries/`; starting again only with no library file and no key item; any other evidence of a library is opened or refused; unreadable facts are their own values | research R13; contracts/launch.md (rows 1–21); data-model.md `LaunchFacts`, `Library folder.entries`; refusals `LibraryWithoutPointer`, `UnexpectedFiles` |
| D2 | An exclusive lock file held from the first read to the end of the step; the `creating` pointer synced before the key is saved; concurrent first-launch test | R13; launch.md § The lock; data-model.md `Launch lock`; boundary `LaunchLock`; quickstart |
| F1 | Classify before writing: read-only facts, refusals before any write, `open` with `Repair::Refuse` then the runner's read-only check before protection, migration or repair; the hot-journal newer-or-foreign case is the stated exception (P9); a failed creation is resumable, not a refusal | R20; launch.md § Steps; refusals § Rules; proposed spec change below |
| F2 | Commit parity with `MemoryStore`: `Unsubscribe` and `Subscribe` semantics, episode-only register updates, final-state feed-key uniqueness; parity tests | R14; data-model.md § Commit; storage.md |
| F3 | Outcome oracles per operation; only changes to an existing library count toward SC-002; refusals fail those runs | R15; shared-checks.md |
| C1 | Kora-owned `cfg(test)` stop points around create, open, migration and commit, ticks on kora's connection, upstream internals cited not claimed, first launch simulated with `may_be_empty` | R15; shared-checks.md |
| F4 | The library id isn't a scan secret; pointer and names validated exactly; the id checked in diagnostics | R16; shared-checks.md § Made-up data |
| F5 | One authoritative interface (contracts/library-boundary.md); staged `read_pointer`; pure `plan_launch` that makes nothing; `new_library_id()`/`new_database_key()` on request, failure `NoRandomness`; one constructor form; `Open.mark_created`; `NewLibrary` withdrawn | R17; boundary; launch; data-model.md `PointerRead`, `LaunchFacts`, `LaunchStep` |
| F6 | Store notices (`OpenNotices`) apart from the startup notice (`StartupNotice.started_again`), kept in the pointer until dismissed | R17; data-model.md; refusals § Notices |
| C2 | `kora-ffi`'s `Store` enum (encrypted or memory); from PR 3 memory only with the test-only `memory-backend` feature, checked in linked inputs and final apps | R19; boundary § The `Library` object's store |
| C3 | `FolderProtection` defined: read-only `check` (root entry required; empty map is unreadable; Mac exclusion checked; Simulator recorded apart), `apply` only on open or create steps | R18; boundary; data-model.md `Library folder.protection`, `Library folder.excluded_from_backup` |
| E1 | `library.id` and the chapter columns given exact rules | data-model.md `library`, `chapter` |
| E2 | Canonical `Entity.field` names for the folder, pointer, lock, key item, fixture, launch values, notices and startup state | data-model.md |
| F7 | PR scopes: `kora-store` diagnostics in PR 1, `kora-ffi` and KoraKit diagnostics in PR 2, saving-app UI tests in PR 3 | Delivery table; tasks |
| F8 | Debug fixture in its own namespace, reset only by a test's explicit setup; PR 2 scan labelled plumbing; PR 3 scan only after a non-empty `library.db` is seen | R16; data-model.md `UI test fixture`; shared-checks.md |
| F9 | Evidence gates on spec 004 PRs 3 and 4 and #79; no use of the display-only position hook as evidence; Mac restart in Manual 2 | R19; quickstart § Evidence gates; Verification |
| F10 | FR-005's notice is unconditional; the export sentence is added by whichever of spec 004 PR 3 and this PR 3 merges second | R19; refusals § Notices; Delivery; proposed spec change below |
| F11 | Release checks on linked inputs (`cargo tree`, `Package.swift` targets) and symbols in both final apps; Debug presence only for deliberate Debug hooks; positive fixtures for the scanners | R19; boundary § Package and build changes |
| F12 | Exact upstream types: `create` returns `kafkade_store::Library`; repair notice only on `Ok(())`; runner errors by variant, SQLite code only; the `Busy` retry in `LibraryVault` | R17; refusals; storage.md |
| F13 | One filter per Cargo command; stops are `points + runs`; Manual 10 assigned; SC-006 pending until kafkade-core records the result | R15; quickstart; shared-checks.md; Verification |
| C4 | Inbound key bytes zeroized on every path; no key `Data` kept across calls or retries; copies counted per attempt | R17; boundary § Keys |
| C5 | Staged discovery with explicit unreadable facts and a fail-closed default; platform unlock wording | R17; launch.md; refusals § Waiting |
| C6 | Partly rejected: `libraryPresentations()` exists (`apple/Shared/LibraryView.swift:289` on `004-podcast-library`, used at `apple/Kora/KoraApp.swift:16` and `apple/KoraMac/KoraMacApp.swift:35`). Accepted: the sheets and alerts are named, a `KoraSheet` wrapper with a source check covers later sheets, and alerts naming content are dismissed when inactive | R18; boundary `KoraSheet`; Verification FR-015 |
| E3 | Diagnostics tests with content and path sentinels, nested errors and UI text; upstream and Foundation errors reduced at once | R16; shared-checks.md; refusals § Rules |
| B1 | Merge, evidence and distribution recorded apart; maintainer-only use until Phase 4 confirmed on PR 3's checklist; the signed Mac path Blocked | R19; Delivery; Verification FR-014 |
| B2 | Q1's "no database" defined, including kafkade-store's scratch files; any key check or journal without a database is evidence of a lost library | R13; launch.md rows 13, 16, 19–21 |
| B3 | One message per category with intentional groups; Get help always, Try again only where it can help; Get help copy claims nothing unverified | R20; refusals.md |
| B4 | The pointer documented as correlatable metadata; new-device and same-device restores told apart and checked on real backups | R13; data-model.md `Library pointer.backup`; quickstart Manual 10; proposed spec change below |
| B5 | Ordinary CI at the default count, measured; the ≥1,000-stop run a named evidence command per platform, not in every CI leg | R15; shared-checks.md |
| A1 | One interrupted app scenario for recovery and scan | shared-checks.md § In the apps; tasks |
| A2 | One evidence owner per Verification row; TV01 audits completeness | tasks |

**Proposed spec changes** (minimal; not accepted until the maintainer says so):

1. FR-008 and SC-003: the one rollback exception (F1).
2. Edge case on restores: a same-device restore can bring the key item back
   without the folder, which is the "key item exists but folder doesn't" case (B4).
3. Assumption on export: "once it ships" (F10).

**New pilot report entries**: P9 to P13 (research R12 addendum).

### Revision 1, round 2 (proposed 2026-12-29; not yet accepted)

The second review round reported nine blocking and four important findings.
Each was checked against its cited source and stands; none is rejected. D1–D4,
FR-004 as clarified by Q1, and Q2–Q8 are unchanged; item 3 narrows Q1's
conditions without changing the decision. Research R21–R27 hold the reasoning.

| Finding | Change | Where |
| --- | --- | --- |
| 1 (F1, maintenance before refusal) | Opening has a classify phase that writes nothing and a maintain phase for accepted libraries; protection applied only if not held, after maintenance; failures after maintenance began aren't refusals and list what may have changed; fault tests for partial protection, a failing migration step, key-check repair and the fill | R21; launch.md § Steps; refusals.md § After maintenance began; storage.md; proposed spec change 4 |
| 2 (F1, `Repair::Refuse` not read-only) | kora libraries are always rollback-journal: WAL sidecars refused before opening, a `wal` journal mode refused after opening without a write; `incoming_wal_vault_is_refused_unchanged` decides whether that case is byte-identical; P14 asks for a read-only classification API | R21; launch.md rows 7 and classify step 2; refusals.md § Rules; possible spec change 5 |
| 3 (D1/B2, restored `creating`) | A creation marker, `kora-creating`, inside the backup-excluded folder, written before the key is saved and removed after `created`; Q1's continue needs it; a `creating` pointer without it is a restored one (key: `LibraryMissing`; no key: start again); scratch without a key is `KeyMissing` | R22; data-model.md `Library folder.creation_marker`; launch.md rows 19–24 |
| 4 (key-check leftover) | `library.db.kchk.tmp-<16 hex>` is a known name: beside a database the library opens; without one, `LibraryMissing`; test with the exact upstream name | R23; data-model.md `Library folder.entries`; launch.md rows 13, 18 |
| 5 (lock released after open) | The launch lock becomes the library lock, held while the process has the library; a second copy gets `Busy`; two-process tests against idle, writing and dead holders | R24; data-model.md `Library lock`; launch.md § The lock; boundary `LibraryLock`, `KoraKitProbe` |
| 6 (F2, repeated writes) | Commit reduces writes to the last per id before checking and writing; parity test | R25; data-model.md § Commit step 0; storage.md |
| 7 (F7, `kora-ffi` allow-list) | PR 2's boundary task updates `kora-ffi`'s allow-list with its regression test; the guard passes on each PR | R26; boundary § The `Library` object's store; Delivery; tasks |
| 8 (C2, memory constructors in tests) | PR 3 moves `kora-ffi` tests to the encrypted backend (both workspace runs) and keeps only fault tests behind `memory-backend`; `KoraKit` tests use encrypted fixtures; both runs and `apple.py test` verified with no memory path in either final app | R26; boundary; Delivery; tasks |
| 9 (F7/F8/F9, app interruption) | Refresh and import evidence split, import gated on spec 004 PR 3; a Debug-only write rendezvous inside the commit with `ui_test_write_paused()`; `apple.py` runs start-and-terminate, scan, then relaunch as separate steps | R27; shared-checks.md § In the apps; data-model.md `UI test fixture.rendezvous`; boundary |
| Important: F9 (SC-001 procedure) | Manual 1 and 2 import, set a position, and compare a recorded before-and-after list per show and episode, step by step as gates open | quickstart Manual 1, 2 |
| Important: D2/F13 (Swift executor, busy command) | Two-process tests of the real `LibraryLock` and `LibraryVault` through `KoraKitProbe` (first launch, start again, death); `--test busy` with a non-zero test count | shared-checks.md § Two processes; quickstart |
| Important: F11 (features and link inputs) | Release checks read resolved features and build-script link inputs per Apple target and variant, keep final-binary checks, and have positive fixtures for a forbidden feature | boundary § Package and build changes; tasks |
| Important: A2 (TV01) | TV01 only audits: every row filled by its owner, and every Blocked entry names its gate | tasks |

**Proposed spec changes** (in addition to Revision 1's three):

- **4.** SC-003: a refusal is decided before kora writes; a failure after an accepted
   library begins upkeep isn't a refusal and changes only what the plan lists
   (finding 1). Made in spec.md.
- **5.** FR-008's exception: extended to a WAL-mode library with no sidecar files only
   if `incoming_wal_vault_is_refused_unchanged` shows its bytes change (finding
   2). Not made yet; decided by that test.

**New pilot report entry**: P14 (research R12 addendum, round 2).

### Revision 1, round 3 (proposed 2026-12-29; not yet accepted)

The third review round reported six blocking and three important findings. Each
was checked against its cited source and stands; none is rejected. Research
R28–R33 hold the reasoning. D1–D4 and Q2–Q8 are unchanged; item 1 keeps Q1's
decision but needs FR-004's wording refined (proposed spec change 6).

| Finding | Change | Where |
| --- | --- | --- |
| 1 (Q1 and the scratch database) | Reuse kept; the key may have encrypted only kafkade-store's own unpublished scratch database, which `create` removes, with its journal, before it makes a new one (`create.rs:38`); `scratch_is_discarded_before_retry` proves it with a real scratch database; any published database, key check or journal still refuses | R28; launch.md § Steps; shared-checks.md § First creation; proposed spec change 6 |
| 2 (phases at the boundary; L10) | `OpenFailure` carries `refused`, `creation_failed` or `maintenance_failed` with a category through Rust and Swift; phase-framed messages; before-and-after tests per phase. A failed key-check repair now closes the library (`maintenance_failed`) before any other write, because kafkade-store repairs a journal only with a matching key check (`open.rs:41–50`) | R29; data-model.md `OpenFailure`, `StartupState.phase`; boundary; refusals.md § Rules, L10, § After maintenance began; launch.md |
| 3 (`kora-ffi` tests and memory constructors) | Rust-only `Library::open_with_ids` (encrypted, every build) for the ID-allocation tests and `Library::memory_with_ids` (`memory-backend` only) for the fault test; the tests each Cargo run must run are named | R30; boundary § The `Library` object's store |
| 4 (rendezvous on every write; journal) | The rendezvous is armed by `--kora-ui-test-arm-pause` after a baseline launch and fires once; the ordered tests are skipped by the ordinary UI run; `apple.py` requires the process to have exited and a non-empty database and its journal before scanning; the relaunch compares every refresh-changeable field with the known before and after states | R31; shared-checks.md § In the apps; data-model.md `UI test fixture.rendezvous` |
| 5 (non-throwing export) | `ui_test_write_paused()` returns `Result<bool, KoraError>`, introduced in PR 3 with its Swift caller; `read_pointer`, `pointer_bytes` and `plan_launch` also return `Result`, which the plan had as non-throwing | R31; boundary § Rust exports |
| 6 (creation oracle) | Ten stops in protocol order, both marker boundaries included, each with its exact next step and final library and key counts | R32; shared-checks.md § First creation, stop by stop |
| Important: WAL transient sidecars | The WAL test also fails on any sidecar seen at a point between classify steps; P14 records transient and final results apart | R33; quickstart |
| Important: SC-001 | Manual 2 confirms networking is off before the first post-restart launch on each device; each sub-case keeps its own Blocked status | R33; quickstart Manual 1, 2 |
| Important: SC-002 evidence | Each qualifying test prints its `points` and `runs`; the command uses `-- --show-output` | R33; shared-checks.md; Verification SC-002 |

**Proposed spec change 6** (FR-004; not made in spec.md, for the maintainer's
approval, because FR-004 as clarified by Q1 is a fixed input). Replace the
sentence beginning "One exception" with:

> One exception, to leave no unused secret behind: an interrupted first creation
> MAY finish with the key item it already saved, only when kora's own record on
> this device marks that creation unfinished for the same library and no
> database, journal or key check for it exists. That key may have encrypted only
> the shared code's own unpublished scratch database, which holds no library
> content and is discarded before the retry. Any other combination is refused,
> and kora never makes a second key beside an existing one.

**All proposed spec changes so far** (none accepted yet):

| # | Round | Requirement | Change | In spec.md |
| --- | --- | --- | --- | --- |
| 1 | 1 | FR-008, SC-003 | The one rollback exception: a library needing journal repair and then found newer or not kora's is refused after the rollback | Made |
| 2 | 1 | Edge case on restores | A same-device restore can bring the key item back without the folder: the "key item exists but folder doesn't" case | Made |
| 3 | 1 | Assumption on export | "once it ships" | Made |
| 4 | 2 | SC-003 | A refusal is decided before kora writes; a failure after upkeep begins isn't a refusal and changes only what the plan lists | Made |
| 5 | 2 | FR-008 | Extend the exception to a WAL-mode library with no sidecar files, only if `incoming_wal_vault_is_refused_unchanged` shows a change | Not made; decided by that test |
| 6 | 3 | FR-004 | The wording above: the reused key may have encrypted only the discarded scratch database | Not made; for approval |

### Revision 1, round 4 (proposed 2026-12-29; not yet accepted)

The fourth review round reported three blocking and five important findings.
Each was checked against its cited source and stands; none is rejected. Research
R34–R39 hold the reasoning. D1–D4 and Q2–Q8 are unchanged.

| Finding | Change | Where |
| --- | --- | --- |
| 1 (key check before any write; L11) | Maintenance starts by establishing a matching key check; migration, the fill and listener writes come after it. A newer key check is refused as `NewerKora` with nothing written, because kafkade-store can't repair a journal without a matching key check and kora has no read-only library to offer. Tests: a stop during migration after a repair; a newer key check refused byte for byte | R34; launch.md § Steps; refusals.md L11, § After maintenance began |
| 2 (resume creation vs ordinary open) | `Library.open(folder, key, mode)`: `resume_creation` only for a `creating` pointer with the creation marker (row 16), `ordinary` otherwise; `Progress::Empty` accepted only by `resume_creation` and `Library.create`, otherwise refused as the new category `IncompleteLibrary`; a `creating` pointer with a database and no marker is refused (row 16a). Tests: the stop just after publication; the same blank database behind `created` | R35; data-model.md `LaunchStep.mode`; launch.md; refusals.md; boundary; storage.md; shared-checks.md |
| 3 (side effects of the failing step) | Failure contracts list each failing step's own possible side effects, including a database or key check published before a sync error; retries always re-read the disk under the lock. Tests construct each post-failure state, before and after publication | R36; refusals.md § When creating fails, § After maintenance began; launch.md § Steps |
| Important: FR-004 wording | Names the paths that must be absent and permits only kafkade-store's recognized scratch database and its journal | Proposed spec change 6, updated below |
| Important: conformance in every run | `kora-library`'s integration tests enable `conformance` through a dev-dependency on the crate itself, so `--no-default-features` keeps the same tests; T007 compares both runs' test lists | R37; tasks |
| Important: WAL observation | The test claims only its checkpoints and the final comparison; files inside one kafkade-store call stay unverified (P14) | R38; quickstart |
| Important: finishing an open | A failed pointer rewrite or marker removal after a successful open keeps the library open; the next launch retries; Swift tests | R39; launch.md maintain step 4; refusals.md |
| Important: app rendezvous | In rendezvous builds the paused commit first writes pages to the database file, so the relaunch must show the `journal_repaired` notice and exactly the state before; import has its own OPML trigger | R39; data-model.md `UI test fixture.rendezvous`; shared-checks.md § In the apps |

**Proposed spec change 6, updated** (FR-004; replaces round 3's text; not made in
spec.md). Replace the sentence beginning "One exception" with:

> One exception, to leave no unused secret behind: an interrupted first creation
> MAY finish with the key item it already saved, only when kora's own record on
> this device marks that creation unfinished for the same library, and the
> library's folder holds none of `library.db`, `library.db-journal` and
> `library.db.kchk`. The only other files it may hold are the shared code's
> unpublished scratch database (`library.db.creating-*`) and that database's
> journal, which hold no library content and are discarded before the retry; that
> scratch database is the only thing the key may have encrypted. Any other
> combination is refused, and kora never makes a second key beside an existing
> one.

**All proposed spec changes so far** (none accepted yet):

| # | Round | Requirement | Change | In spec.md |
| --- | --- | --- | --- | --- |
| 1 | 1 | FR-008, SC-003 | The one rollback exception | Made |
| 2 | 1 | Edge case on restores | A same-device restore can bring the key item back without the folder | Made |
| 3 | 1 | Assumption on export | "once it ships" | Made |
| 4 | 2 | SC-003 | A refusal is decided before kora writes; failures after upkeep begins change only what the plan lists | Made |
| 5 | 2 | FR-008 | Extend the exception to a WAL-mode library with no sidecar files, only if its test shows a change | Not made; decided by that test |
| 6 | 3, 4 | FR-004 | The wording above | Not made; for approval |
| 7 | 4 | FR-008 (vault-format L11) | A library with a newer key check is refused, though the shared format allows opening it, because a write could then not be recovered after a stop | Not made; for approval (FR-008 lists cases "that must be refused"; this adds one kora refuses by choice) |

### Revision 1, round 5 (proposed 2026-12-29; not yet accepted)

The fifth and final review round reported five blocking findings and one
important. Each was checked against its cited source and stands; none is
rejected. Research R40–R44 hold the reasoning; every place each changed concept
appears was re-read and aligned (launch, refusals, data-model, research,
shared-checks, storage, boundary, quickstart, spec, tasks, Verification). D1–D4
and Q2–Q8 are unchanged.

| Finding | Change | Where |
| --- | --- | --- |
| 1 (`KeyCheckNewer` during repair) | `KeyCheckNewer` from `repair_key_check` closes the library as `maintenance_failed`, `NewerKora`, before any migration or listener write; `KeyCheckFine` continues without a notice; test `key_check_newer_during_repair` | R41; launch.md maintain step 1; refusals.md L17, L18, § After maintenance began; tasks |
| 2 (cleanup by the failing step) | Failure contracts permit the partial or complete removal of the recognized leftovers each step clears first; the phase summaries say a failing step may leave its own effects; test after cleanup with leftovers present | R43; refusals.md § Rules, § When creating fails, § After maintenance began; launch.md; proposed spec change 4 widened |
| 3 (FR-004 wording omits the marker) | The proposed text requires `kora-creating` and allows only the exact scratch names besides it | Proposed spec change 6, final text below |
| 4 (writable library before a durable `created`) | Replaces R39's open finalization: the library reaches the app only after the pointer is durably `created`; a failure before the rename closes it and the next launch resumes; after the rename a failed folder sync is retried, and the marker is removed only after it; tests at both points | R40; launch.md create steps 4–6, maintain steps 4–5; refusals.md; quickstart; tasks |
| 5 (blank library behind a hot journal in an ordinary open) | Joins the rollback exception; `OpenFailure.rolled_back` makes the message say the rollback happened; the same fixture tested in both modes | R42; data-model.md `OpenFailure.rolled_back`; launch.md classify step 5; refusals.md; spec.md FR-008 and SC-003 (proposed spec change 1 widened); shared-checks.md |
| Important: proving the app's spill | The rendezvous finalizes statements and calls `Connection::cache_flush()`; `apple.py` requires `library.db`'s hash to differ from the baseline's, a non-empty journal and the process gone; the oracle stays the repair notice and the state before | R44; data-model.md `UI test fixture.rendezvous`; shared-checks.md § In the apps |

**Proposed spec change 6, final** (FR-004; not made in spec.md). Replace the
sentence beginning "One exception" with:

> One exception, to leave no unused secret behind: an interrupted first creation
> MAY finish with the key item it already saved, only when kora's own record on
> this device marks that creation unfinished for the same library, the library's
> folder holds kora's creation marker (`kora-creating`), and it holds none of
> `library.db`, `library.db-journal` and `library.db.kchk`. Besides the marker,
> the folder may hold only the shared code's unpublished scratch database
> (`library.db.creating-<16 hexadecimal characters>`) and its journal (the same
> name followed by `-journal`), which hold no library content and are discarded
> before the retry; that scratch database is the only thing the key may have
> encrypted. Any other combination is refused, and kora never makes a second key
> beside an existing one.

**All proposed spec changes, final** (none accepted yet):

| # | Rounds | Requirement | Change | In spec.md |
| --- | --- | --- | --- | --- |
| 1 | 1, 5 | FR-008, SC-003 | The rollback exception: a library needing journal repair and then found newer, not kora's, or (ordinary open) never finished is refused after the rollback, and its message says so | Made |
| 2 | 1 | Edge case on restores | A same-device restore can bring the key item back without the folder | Made |
| 3 | 1 | Assumption on export | "once it ships" | Made |
| 4 | 2, 5 | SC-003 | A refusal is decided before kora writes; a failure while creating or after upkeep begins isn't a refusal and changes only what the plan lists for the failing step and those before it | Made |
| 5 | 2 | FR-008 | Extend the exception to a WAL-mode library with no sidecar files, only if its test shows a change | Not made; decided by that test |
| 6 | 3, 4, 5 | FR-004 | The wording above | Not made; for approval |
| 7 | 4, 5 | FR-008 (L11, L17) | A library with a newer key check, found at classification or during the key-check repair, is refused, though the shared format allows opening it | Not made; for approval |

**New pilot report entry**: P15 (research R12 addendum, round 5).

### Revision 2 (proposed 2026-12-29; not yet accepted)

**Why.** kafkade-core v0.3.0, released 2026-12-29, adds `inspect`, which reports
what is at a library's path without changing any file; makes `create` take the
app's migration set and step and put a library at its path only once migrated,
with a `CreateError` that says what the call left; names a library's files and
the store's leftovers (`LibraryPaths`, `Leftover`); and states when an app may
reuse a key it saved before an interrupted creation. Revision 1 had built around
v0.2.2's gaps: a classify probe on a writable connection, a `resume_creation`
mode with its `IncompleteLibrary` category, a creation marker file, kora's own
list of the store's file names, and a write-ahead-log case left to a test. This
revision moves to v0.3.0 and removes what it makes unnecessary. D1–D4 and Q1–Q8
are unchanged; Q9 is new and open. Research
[R45 to R53](research.md#revision-2-proposed-2026-12-29-not-yet-accepted) hold
the reasoning; every v0.3.0 claim was checked against the `v0.3.0` tag's source
(`b8be654`), not only its release notes.

**Analysis findings** (from `/speckit-analyze` on 2026-12-29):

| Finding | Resolution | Where |
| --- | --- | --- |
| D1 (HIGH): `v0.2.2` pinned throughout | Every current reference moves to `v0.3.0` (tag and version `0.3.0`), `KafkadeKit` `exact: "0.3.0"` and `kafkade-scan`'s tag included. SQLCipher stays 4.21.0: kafkade-store's `rusqlite` and kora's lock are unchanged. Remaining `v0.2.2` mentions are history: Revision 1's text, superseded research items, the accepted D4 record and when FR-016's behaviour began | R45; spec; plan; research; data-model; contracts; ADR-018 |
| D2 (HIGH): create, then migrate, with a resume mode | `Library.create` inspects, then calls `create(…, &SET, SET.last_step())`; each `CreateError` variant handled (`NotCreated`, `Migration`: nothing put at the path, decide again next launch; `PublishedWithoutKeyCheck`, `Published`: opened in the same call, key check repaired first). `resume_creation` and `IncompleteLibrary` removed: a library at the path is always migrated. Standing mapped explicitly: `Complete`, `PartWay` accepted; `Newer` is `NewerKora`; `NotStarted`, `AnotherSet`, `UnmarkedNotEmpty`, `UnmarkedNumbered` are `NotKoraLibrary` | R46, R47; launch.md tables A and B; data-model.md; storage.md; boundary; refusals.md |
| D3 (HIGH): FR-004 wording tied to kora's marker and the store's names | FR-004 restated on the vault format's rule with Q1: reuse only when kora's own record on this device says the first creation is unfinished and an inspection after the failed attempt finds no library file; otherwise open or refuse | R48; spec.md FR-004 (proposed spec change 6, below) |
| D4 (MEDIUM): launch table built around v0.2.2 | Rebuilt as table A (22 rows over key-free facts, the last being every unlisted combination, `Failed`) and table B (16 rows over `Inspection`), with a row-by-row map from Revision 1's 25 rows and 10 steps | launch.md; data-model.md `LaunchFacts`, `LaunchStep`, "Inspection, as kora reads it" |
| D5 (MEDIUM): the `kora-creating` marker | Still a real need: a backup taken mid-creation, restored to the same device, brings back a `creating` pointer and the key item, not the folder. Recommended: the folder itself is the record (made and synced before the key is saved, excluded from backups); the marker goes. Recorded as open question Q9; the design follows the recommendation | R49; Q9 below |
| D6 (MEDIUM): hard-coded store names | kora sorts names only through `LibraryPaths` and `leftover`, and table B reads `Present`; no design text matches `.creating-` or `.kchk.tmp-` any more. Other names stay refused (`UnexpectedFiles`), because start again and key reuse rely on the folder holding only the store's names. kora's own files are the pointer and the lock, outside `libraries/` | R50; data-model.md `Library folder.entries`; launch.md |
| D7 (MEDIUM): kora's own read-only preflight | `inspect` and `Header::standing` classify; `open` with `Repair::AllowIfKeyCheckMatches` only for `NeedsRepair(RollbackJournal)` with a matching key check, then a second inspection; the rollback exception stays (spec change 1). `NeedsRepair(LogIndex)` is `NotKoraLibrary` | R46, R51; launch.md B9–B11 |
| D8 (LOW): spec change 5 pending its test | Dropped: L21 and L27 show inspecting and opening a write-ahead-log library change no file, and kora refuses it from its inspection before any open | R51 |
| D9 (MEDIUM): pilot report status | P14 and P15 fixed; P4, P9 and P10 partly; P11 answered as a documented rule; P1–P3, P5–P8, P12, P13 unchanged. For kafkade-core#25 | R53 |
| Opening outside SQLite | v0.3.0 fixed `open`; kora's design never opens a library file itself: Swift lists names, `kora-store` does no file I/O, scans run after kora exits, and `FolderProtection` runs only with no connection open (its after-open step removed). kora's lock is a `flock` on a separate file, so it never depended on SQLite's locks | R52; launch.md § The lock; boundary `FolderProtection`; shared-checks.md |

**Changes by document**:

| Document | Change |
| --- | --- |
| spec.md | A "Pending revision" note; proposed spec changes 1, 6 and 8 made in the text (below) |
| plan.md | Summary, Technical Context, Constitution Check (a Revision 2 column), policy item 3, structure (`inspection.rs`, KafkadeKit 0.3.0), Delivery PR 1, Q9, ADR line, failure table, Verification rows FR-001, FR-004, FR-007, FR-008, FR-010, FR-013, FR-018, SC-003; this section |
| research.md | R45–R53 added; one-line Revision 2 notes on R1, R2, R6, R8, R12, R13, R17, R20–R23, R28, R32, R33, R35, R36, R38, R40, R42, R43 and the P14 and P15 addenda |
| data-model.md | No `kora-creating`; folder entries sorted by `LibraryPaths`; `local_record`; `LaunchStep` without `mode` and `remove_creation_marker`; "Inspection, as kora reads it"; `OpenFailure.rolled_back` and `phase` reworded |
| contracts/launch.md | Rewritten: the lock's role under the vault format, tables A and B, create steps on v0.3.0's `create`, maintain steps without protection or marker, and the map from Revision 1's rows |
| contracts/refusals.md | The exception narrowed; L11–L13 and L16 sourced from `inspect`; rows L21–L28; after-maintenance and creation-failure tables rebuilt on `CreateError`; `IncompleteLibrary` and row 16a removed; row numbers A and B |
| contracts/storage.md | `create` and `open` on `inspect`, set and step; the one-at-a-time rule; new tests |
| contracts/library-boundary.md | `Library.open(folder, key)` without a mode; the inspection inside the constructors; `FolderProtection` only without a connection; nothing written inside the folder; KafkadeKit 0.3.0 |
| contracts/shared-checks.md | Stop points without `kora:after-migrate` and the marker points; the first-creation table rebuilt (8 rows); `kafkade-scan` from `v0.3.0`; the L28 two-process case |
| quickstart.md | Negative checks for table B, `CreateError` variants, leftovers, write-ahead logs, protection timing; marker and resume tests removed |
| docs/adr/018-encrypted-library-store.md | v0.3.0; inspecting and creating migrated; key reuse and the local record (Q9); lock as the serialized launch; still Proposed |

**Revision 1 items under Revision 2**:

| Revision 1 item | Status | Note |
| --- | --- | --- |
| Round 1 D1 (fail-closed discovery) | Stands, simplified | Names through `LibraryPaths`; table A |
| Round 1 D2 (lock; `creating` synced before the key) | Stands | Now also the vault format's serialized launch |
| Round 1 F1 (classify before writing) | Simplified | `inspect` and `standing` (table B) replace the writable probe |
| Round 1 F2, F3, F4, F6, C2, C4, C5, C6, E1, E3, F7, F8, F9, F10, F11, F13, B1, B3, B4, B5, A1, A2 | Stand | B3: one category fewer (`IncompleteLibrary`) |
| Round 1 C1 (kora-owned stop points) | Simplified | `kora:after-migrate` and the marker points go |
| Round 1 F5 (one interface, pure planner) | Stands, simplified | `Library.open` takes no mode |
| Round 1 C3 (`FolderProtection`) | Stands, narrowed | Runs only with no connection open (R52) |
| Round 1 E2 (canonical names) | Stands | Names updated in data-model.md |
| Round 1 F12 (exact upstream types) | Superseded in part | `create` returns `Result<Library, CreateError>`; `inspect` added |
| Round 1 B2 (Q1's "no database" with scratch names) | Superseded | The vault format's rule: no library file; leftovers don't count (R48) |
| Round 2 item 1 (classify, then maintain) | Stands, simplified | Classify is table B; the protection step after opening is removed |
| Round 2 item 2 (`Repair::Refuse` not read-only; WAL) | Superseded | `inspect` is read-only (L21); write-ahead logs refused from it; P14 fixed |
| Round 2 item 3 (creation marker) | Superseded if Q9 is B | The folder is the record (R49) |
| Round 2 item 4 (key-check leftovers) | Superseded | Leftovers through `LibraryPaths`; never a library (R50) |
| Round 2 items 5–9 and the four important items | Stand | |
| Round 3 item 1 (scratch database and Q1) | Superseded | R48; the temporary database now holds kora's empty schema, still no content |
| Round 3 item 2 (phases at the boundary; L10) | Stands, simplified | Creation failures follow `CreateError` |
| Round 3 items 3–5 | Stand | |
| Round 3 item 6 (creation, stop by stop) | Superseded | Eight rows on v0.3.0 (shared-checks.md) |
| Round 3 important: WAL transient sidecars | Superseded | Refused before any open (R51) |
| Round 3 important: SC-001, SC-002 evidence | Stand | |
| Round 4 item 1 (matching key check before any write) | Stands | |
| Round 4 item 2 (resume vs ordinary open) | Superseded | Removed (R47) |
| Round 4 item 3 (the failing step's own effects) | Simplified | `CreateError` says what `create` left; the key-check part stands |
| Round 4 important: FR-004 wording | Superseded | Proposed spec change 6, Revision 2 text |
| Round 4 important: conformance in every run; app rendezvous | Stand | |
| Round 4 important: WAL observation | Superseded | Dropped (R51) |
| Round 4 important: finishing an open | Already superseded in round 5 by R40 | |
| Round 5 item 1 (`KeyCheckNewer` during repair) | Stands | |
| Round 5 item 2 (cleanup by the failing step) | Simplified | The store removes only its own exact leftovers |
| Round 5 item 3 (FR-004 names the marker) | Superseded | Proposed spec change 6, Revision 2 text |
| Round 5 item 4 (durable `created` before hand-off) | Stands | Keeps a `creating` pointer free of listener data, which key reuse relies on |
| Round 5 item 5 (blank library behind a hot journal) | Superseded | A blank library is `NotKoraLibrary`, after the rollback with `rolled_back` |
| Round 5 important (proving the app's spill) | Stands | |

**All proposed spec changes after Revision 2** (none accepted yet):

| # | Rounds | Requirement | Change | Status in Revision 2 | In spec.md |
| --- | --- | --- | --- | --- | --- |
| 1 | R1: 1, 5; R2 | FR-008, SC-003 | The rollback exception: a library needing its journal rolled back, then found newer or not kora's, is refused after the rollback, and its message says so | Changed: "or never finished being made" removed, because a blank library is simply not kora's (R51) | Made |
| 2 | R1: 1 | Edge case on restores | A same-device restore can bring the key item back without the folder | Kept | Made |
| 3 | R1: 1 | Assumption on export | "once it ships" | Kept | Made |
| 4 | R1: 2, 5 | SC-003 | A refusal is decided before kora writes; a failure while creating or after upkeep begins changes only what the plan lists | Kept | Made |
| 5 | R1: 2 | FR-008 | A write-ahead-log library joins the exception if its test shows a change | Dropped: settled by L21 and L27 (R51) | Not made |
| 6 | R1: 3–5; R2 | FR-004 | The one exception for reusing a saved key | Changed: restated on the vault format's rule with Q1 (R48) | Made, as proposed |
| 7 | R1: 4, 5 | FR-008 (L11, L17) | A library with a newer key check is refused, though the shared format allows opening it | Kept: `KeyCheckState::Unsupported` is unchanged in v0.3.0 | Made on acceptance (FR-008) |
| 8 | R2 | Input, FR-001, FR-016, Assumptions, Current behavior | The release named is v0.3.0 | New | Made, as proposed |

Exact text of the changes Revision 2 makes in spec.md:

- **1, FR-008.** Before: "a library that needs an unfinished write rolled back
  before kora can tell it is newer, not kora's, or never finished being made is
  refused after that rollback". After: "a library that needs an unfinished write
  rolled back before kora can tell it is newer or not kora's is refused after
  that rollback".
- **6, FR-004.** Before (the text accepted with Q1):

  > One exception, to leave no unused secret behind: an interrupted first
  > creation MAY finish with the key item it already saved, only when kora's own
  > record marks that creation unfinished for the same library, no database for
  > it exists, and so nothing was ever encrypted with that key. Any other
  > combination is refused, and kora never makes a second key beside an
  > existing one.

  After (replacing Revision 1's round 5 proposal, which was never made):

  > One exception, to leave no unused secret behind: when a first creation that
  > had already saved a new key item was interrupted, kora MAY reuse that key
  > item for the next attempt, only when kora's own record on this device says
  > that creation is unfinished for the same library, and an inspection made
  > after the failed attempt finds none of the library's files (the shared
  > code's leftovers don't count). That key may have encrypted only the shared
  > code's unpublished temporary database, which holds no library content.
  > Otherwise kora opens or refuses, never creates, and never makes a second key
  > beside an existing one.

- **8, release references.** Input: "adopting its v0.2.2 release" becomes
  "adopting its v0.3.0 release". FR-001: "(v0.2.2 or later)" becomes "(v0.3.0
  or later)". FR-016: "as kafkade-core v0.2.2's shared store sets and checks"
  becomes "as kafkade-core's shared store sets and checks from v0.2.2 on".
  Assumptions: "kafkade-core v0.2.2 (released 2026-12-29) provides safe creation
  and opening" becomes "kafkade-core v0.3.0 (released 2026-12-29) provides safe
  creation, inspection and opening". Current behavior, Shared code: v0.2.2
  becomes v0.3.0, with a note on what v0.3.0 added, and links to its release.
  The D4 decision record and the spec approval row keep v0.2.2, as history.

**Open question for the maintainer**:

| # | Question | Options and trade-offs | Recommendation |
| --- | --- | --- | --- |
| Q9 | What on this device proves that a first creation is unfinished, so that a `creating` pointer and key item restored from a same-device backup can't pass for one? | **A**, keep Revision 1's marker file inside the folder: explicit, but a kora file among the store's names, with its own write, removal, rows and failure point. **B**, the folder itself, made, protected and synced before the key is saved, and excluded from backups: the same protection with nothing of kora's inside the folder; relies on the folder never coming back from a backup, which FR-013 and Manual 10 check. **C**, no local record: simplest, but a same-device restore of a mid-creation backup silently makes a new, empty library with no notice | **B**. The plan, contracts and ADR-018 are written for B; A puts two rows back; C removes row A20 ([R49](research.md#r49-the-local-record-of-an-unfinished-creation-q9)) |

**What v0.3.0 doesn't change**: a hot rollback journal is still classified only
after the rollback (P9, spec change 1 stays); a newer key check is still
`Unsupported` and can't be repaired (spec change 7 stays); no Keychain listing
(P3), no zeroizing across UniFFI (P2), no shared way to find a library's id (P1),
and launch serialization is a documented duty, not a provided lock, so kora keeps
its process-lifetime lock (P11).

**Checked against the source**: the release notes match the `v0.3.0` source.
Two details the notes don't state, which this design relies on: `inspect` needs
the database key, so it can't run when the key item is missing (table A decides
those cases from names alone); and `Inspection`, `Database`, `Standing`,
`RepairReason` and `CreateError` are `#[non_exhaustive]` (unknown values are
`Failed`). `create` removes only its own earlier `Creating` leftovers; a
key-check leftover is removed by the next key-check write, as the vault format
says.

**Tasks**: `tasks.md` was generated for Revision 1 on v0.2.2 (T002, T022, T036
and T083 name `v0.2.2`; others name the marker, `resume_creation`,
`IncompleteLibrary` and Revision 1's launch rows). It isn't edited here and must
be regenerated with `/speckit-tasks` after the maintainer accepts Revision 2.

### Revision 3 (proposed 2026-12-29 by the agent during PR 1; not accepted)

PR 1 found four places where the design, as written, couldn't be built exactly.
Each was built the smallest way that keeps the design's intent; none changes a
decision, a table row or a requirement.

| # | Found | Built | Proposed change |
| --- | --- | --- | --- |
| 1 | `kafkade_testkit::interrupt::point` accepts only letters, digits, spaces, `-`, `_` and `.`; the contracts' `kora:before-commit` and other `kora:` names panic in a child | The points are `kora.before-commit`, `kora.after-commit`, `kora.before-open`, `kora.after-open`, `kora.before-create`, `kora.after-create`, `kora.before-pointer`, `kora.pointer-creating`, `kora.folder-made`, `kora.key-saved` and `kora.pointer-created` | contracts/shared-checks.md and tasks T050, T051 name the points with `.`; pilot report P16 |
| 2 | Table A's rows A15 and A21 decide whether the new pointer carries the startup notice (A15 sets it, A21 keeps the old pointer's), but data-model.md `LaunchStep` has no field for it, so Swift would have to tell the rows apart | `LaunchStep.started_again`: the notice the pointer this step writes carries, for every step | Add `LaunchStep.started_again` to data-model.md and contracts/library-boundary.md |
| 3 | contracts/launch.md maintain step 1 says any `open` result other than `Opened` is `maintenance_failed`, `Failed`, while T067 maps `Busy` from `open` to `Busy` for the one retry | The maintain phase maps `open`'s result like every other (`Busy` stays `Busy`, a full disk is `CantWrite`), still `maintenance_failed` | Align launch.md maintain step 1 with T067 |
| 4 | Running spec 004's generated sequences over another store and comparing after reopening needs the runner, which was a test file, generic over the store | The `conformance` module's runner is generic (`run_seed` returns the library and the model's snapshot; `run_seeds` spreads seeds over threads); the suite, model and generator are unchanged, and `kora-library`'s test lists and results are identical before and after (T007) | None beyond noting it in T007 |

Also noted, no change proposed: `LaunchStep.remove_empty_folder` is a flag (the
folder is the pointer's id's); `read_pointer` takes no bytes for a missing
pointer; a stop between the pointer's rename and its folder sync can't be told
apart from a finished rename by a process stop, so `shared_checks::creation`
checks the before-rename case (A16) and the after-rename case (A11) separately.

### Revision 4 (proposed 2026-12-30 by the agent during PR 2; not accepted)

PR 2 found these places where the design, as written, couldn't be built
exactly, or left a detail open. Each was built the smallest way that keeps the
design's intent; none changes a decision, a table row or a requirement.

| # | Found | Built | Proposed change |
| --- | --- | --- | --- |
| 1 | Swift needs a library folder's name from its id, but kora never spells names outside Rust | The export `library_folder_name(id)`, over `kora-store`'s | Add it to contracts/library-boundary.md § Rust exports |
| 2 | The L28 case in `LibraryLockTests` expects the second process to find SQLite's lock held while the first has the library open, but kafkade-store keeps no SQLite lock on an idle connection, and the boundary exports no way to hold a write | `bypassingTheLockNeverDamagesAWritingHolder`: while a probe writes, opening from a second process that bypasses kora's lock, and reading protection there, opens or is refused as `Busy` or `Failed`, never a damage category, and the library reopens intact. L28 itself stays covered in Rust (`--test busy`) | Reword contracts/shared-checks.md § Two processes and T078's L28 case; pilot report P20 |
| 3 | Two processes can't share `KeychainDouble` | `KoraKitProbe` keeps its key items as files (`O_EXCL` saves); `KORA_PROBE_LOCK_TIMEOUT` shortens the lock's wait so the Busy cases don't take 11 seconds | Note it in contracts/library-boundary.md `KoraKitProbe`; pilot report P21 |
| 4 | `repairNoticeIsShown` needs a library opened with a repaired journal, which Swift can't make | `LibraryModel.open(with:)` takes a `LibraryOpening` (which `LibraryVault` is); the test hands over a real encrypted library with the notices | None beyond noting it in T056 |
| 5 | Cargo reports a build script's `linked_libs` only when the script runs, so an unchanged build reports none | `apple.py build` records each target's link inputs in `target/apple-ffi/link-inputs.json`, kept until a build reports new ones; the Release check reads them | Note it in T085 |
| 6 | Xcode's generated Info.plist can't take a custom key | `apple/Config/Info.plist` holds `KoraKeychainAccessGroup`, merged through `INFOPLIST_FILE` | Note it in T038 |
| 7 | KafkadeProtection's `coverWhenInactive` would need the apps to take kafkade-core as a second package | `KoraKit.coveredWhenInactive`, a wrapper the apps use through `KoraSheet` and `koraCovered()`; one pin in `apple/KoraKit/Package.resolved` | Note it in contracts/library-boundary.md `KoraSheet`, `KoraCover` |
| 8 | T080 needs kora's scene inactive while its screen can still be queried | `CoverTests` pulls down Notification Center, which makes the scene inactive as the app switcher does | Note it in T080 |
| 9 | The UI test fixture needs a known key, but the vault makes its own | `UITestFixture.reset` seeds an unfinished creation (pointer `creating`, the folder and the made-up key item), so the vault finishes it with that key by row A18; the apps don't start through it until PR 3 | Note it in data-model.md `UI test fixture` |
| 10 | kafkade-scan takes only markers of 12 or more ASCII letters or digits, so spec 004's `sentinels.txt` (`KORA-UITEST`, `kora-ui-test.invalid`) can't be its `--markers` | `apple/KoraUITests/markers.txt` holds `KORAUITESTCONTENT`, which every synthetic episode's GUID now carries (not shown, so the screens and their accessibility audits are unchanged); `trust_scan.py` keeps reading `sentinels.txt` | contracts/shared-checks.md § In the apps names `markers.txt` |
| 11 | `kora-store`'s test-only commit fault compiled its panic, with kora-library's fault message, into every build, so `apple.py`'s Release check found that message in both apps | The panic is compiled only in `kora-store`'s tests | None |

### Revision 5 (proposed 2026-12-30 by spec 007; accepted 2026-12-30)

Spec 007 ([#105](https://github.com/kafkade/kora/issues/105),
[ADR-019](../../docs/adr/019-joining-identities-across-devices.md), Proposed)
decides how two identities for one show or episode found on different devices
are joined. Its FR-012 asks that the saved library hold everything joining needs
before any build saves, so sync (#83) never has to change a saved identity
(spec 007 research R7, data-model.md § Saved library). This revision puts that in
migration step 1 before PR 3 freezes it (T092); T101 builds it.

| # | Change | Where |
| --- | --- | --- |
| 1 | A table `identity_join` (`replaced` primary key, 16 bytes, never a live show or episode id; `survivor`, 16 bytes, lowered when a later join lowers it, so a lookup is one step; `kind`, 1 show or 2 episode) | data-model.md § `identity_join` |
| 2 | `episode.show` may change, but only when a show join moves an absorbed show's episodes to the survivor, in the same transaction | data-model.md § `episode` |
| 3 | Nothing else: show addresses and `podcast:guid` (`show_address`, `feed_key`, `show.podcast_guid`) and episodes' matching details are already stored. An absorbed episode's details are dropped with its row (spec 007 Revision 1, item 1). Sync's change log, the Lamport device tiebreak and keeping a removed show's records until the tombstone horizon are #83's, later steps that change no identity | – |

Reviewed against step 1's tables (data-model.md § Database schema): no other table
holds an identity that a join would have to rewrite, since `chapter`, `listening`
and `queue_entry` reference `episode` and are combined or removed with it, and
`feed_key` and `show_address` move to the survivor.

### Revision 6 (proposed 2026-12-31 by the agent during PR 3; not accepted)

PR 3 found these places where the design, as written, couldn't be built
exactly, or left a detail open. Each was built the smallest way that keeps the
design's intent; none changes a decision or a requirement.

| # | Found | Built | Proposed change |
| --- | --- | --- | --- |
| 1 | A refresh writes its show only when the show's own fields change, so refreshing an unchanged `KORA-UITEST-PAUSE` writes only episodes and never reaches the rendezvous | Once the pause is armed, the synthetic `pause.xml` gives a new description and episode, so the refresh writes the show; the recovery checks neither arrived | Note it in data-model.md `UI test fixture.rendezvous` |
| 2 | Each `xcodebuild` run reinstalls kora, which can move its container, and an ordered sequence can't run inside one `xcodebuild test` | Each step is its own `test-without-building` run; `InterruptionTests` skip unless `TEST_RUNNER_KORA_INTERRUPTIONS=1`; `apple.py` reads the container again after each step. The import variant has its own baseline and recovery (`testImportBaseline`, `testRecoverAfterImportPause`) | Note it in T058 and T060 |
| 3 | T044's relaunch "offline", and T073's removed key item, need launch arguments the data model doesn't list | Debug-only `--kora-ui-test-offline` (every synthetic feed reports offline) and `--kora-ui-test-remove-key` (the fixture's own key item only) | Add both to data-model.md `UI test fixture` and to `apple.py`'s Release symbol list |
| 4 | A UI test can't read the app's container to compare it byte for byte after a refusal | `testRefusalShowsItsActions` relaunches a second time and is refused again, so no library was made in its place; the byte-for-byte checks stay `LibraryVaultTests`' and `kora-store`'s | Reword T073 |
| 5 | Debug apps aren't dead-stripped, so they hold `kora-library`'s own `MemoryStore` even without `memory-backend` | Both final apps, Debug and Release, are checked for `inMemory` and `memory_with_ids`; Release apps also for `MemoryStore`. `cargo tree` already rejected `memory-backend` in every Apple build | Reword T087 and R19 |
| 6 | `identity_join.replaced` is "never the id of a row in `show` or `episode`", but a join records the replaced identity while the absorbed row still exists, in the same transaction | Step 1's triggers stop a replaced identity being inserted again as a show or episode, and let an episode's show change only when a show join for exactly that pair is recorded | Note it in data-model.md `identity_join` |
| 7 | FR-007's `startedAgainSurvivesAStop` was never written | `LibraryVaultTests.startsAgainWithTheNoticeUntilDismissed` covers the notice kept in the pointer until dismissed | Name it in the FR-007 row |
| 8 | T047 and Manual 11 need spec 004's large synthetic library (T100), which spec 004 PR 4 builds | T047 and T049 stay open, Blocked on spec 004 PR 4 | None |
| 9 | FR-005 removes spec 004's notice "where the listener first sees their library", but spec 004 also showed it on Add Show and the import summary | The notice is gone everywhere; Library's location notice carries the export sentence and its link, and the import summary keeps only its sentence about contacting servers | None |
| 10 | The location notice is longer than spec 004's, so on a full Library (the notice, a refresh failure and the shows) the "Shows" header lands on the screen's edge once the accessibility audit enlarges the text, and the audit flags it as partly unsupported | The export sentence is itself the link, saving a row; the three audits of that full state leave out Dynamic Type, as spec 004 Revision 5 did for the import summary. Library's other audits keep it, and quickstart check 8 covers the largest text | None |

## Approval

<!--
  Only the maintainer approves. Implementation needs its own explicit
  authorization, recorded as a separate row.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-29 | Plan | Accepted by the maintainer: Q1–Q8 answered, then `/speckit-tasks` requested. ADR-018 stays Proposed until accepted separately. Implementation not yet authorized. |
| 2026-12-29 | Revision 2 | Accepted by the maintainer with the recommendations: Q9 B (the library's folder is the record of an unfinished creation; no marker file), spec changes as listed in § Revision 2, then `/speckit-tasks` requested. Revision 1's rounds 1–5 are accepted as superseded or kept by Revision 2's status table. ADR-018 stays Proposed. Implementation not yet authorized. |
| 2026-12-29 | ADR-018 | Accepted by the maintainer. Implementation not yet authorized. |
| 2026-12-29 | Implementation | PR 1 authorized by the maintainer (`/speckit-implement spec 006 PR 1`). |
| 2026-12-29 | Revision 3 | Accepted by the maintainer: items 1–5 as built in PR 1. |
| 2026-12-30 | Implementation | PR 2 authorized by the maintainer ("continue with the remaining work for spec 006"). PR 3 waits for #105. |
| 2026-12-30 | Revision 4 | Accepted by the maintainer: items 1–11 as built in PR 2. |
| 2026-12-30 | Revision 5 | Accepted by the maintainer: `identity_join` and the join-only `episode.show` rule in migration step 1 (spec 007, ADR-019); T101 builds them in PR 3. |
| 2026-12-31 | Implementation | PR 3 authorized by the maintainer ("continue the implementation of spec 006"), after #105 closed with ADR-019 accepted. |
