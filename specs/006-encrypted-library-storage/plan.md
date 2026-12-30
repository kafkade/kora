# Implementation Plan: Encrypted library storage on kafkade-core

**Branch**: `006-encrypted-library-storage` | **Date**: 2026-12-29 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/006-encrypted-library-storage/spec.md`
(accepted 2026-12-29, decisions D1 to D4 as option A)

## Summary

Keep spec 004's library on the device, always encrypted, through kafkade-core
v0.2.2, without changing a rule or screen:

- **Store**: a new Rust crate, `kora-store`, implements spec 004's `LibraryStore`
  over `kafkade-store` (SQLCipher on CommonCrypto, safe opening, kora's schema as
  a migration set) and passes the same conformance suite, which moves into an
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

**Primary Dependencies**: kafkade-core `v0.2.2` from its Git tag: `kafkade-crypt`,
`kafkade-store` (feature `sqlcipher`), `kafkade-testkit` (tests only), and the
Swift products `KafkadeKeychain`, `KafkadeProtection` and `KafkadeTestSupport`
(tests only). `rusqlite` 0.44 with `bundled-sqlcipher` (SQLCipher 4.21.0), already
locked by the trust lab. No other new package.

**Storage**: One SQLCipher 4 library per device in the shared
[vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library),
version 0, with kora's data version 1; a plain pointer file; one device-only
Keychain item ([data-model.md](data-model.md)).

**Testing**: `cargo test`, including spec 004's conformance suite and generated
sequences over the encrypted store, the refusal and launch tables, and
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
startup flow with 20 refusal categories and 3 notices, 3 pull requests

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Pre-research | Post-design |
| --- | --- | --- | --- |
| I. AGENTS.md: Non-negotiable boundaries | Rust owns state, crypto choices and decisions; Swift owns Keychain, files and UI. Encryption always on, no plaintext fallback, no replaced vault. Shared format linked, not copied. Private feeds are credentials. `kora-feed` and `kora-library` stay free of I/O; legacy and trust lab stay out | Pass | Pass: [ADR-018](../../docs/adr/018-encrypted-library-store.md), [launch](contracts/launch.md), [refusals](contracts/refusals.md), [R5](research.md#r5-keys-across-rust-and-swift) |
| I. AGENTS.md: Changes and checks | Typed boundary, table-driven tests, documented commands, `cargo deny` licences, existing CI jobs | Pass | Pass: new checks run inside existing commands; no new CI job |
| I. AGENTS.md: Git Policy | Agents stage and propose commits | Pass | Pass |
| II. Product truth and scope | R-07 and N-04; with spec 004, R-03, R-06 and N-03. Sync, backups and deletion stay out | Pass | Pass: no sync key, recovery code or erase action |
| III. Approval gates | Spec accepted 2026-12-29; plan, ADR-018, tasks and implementation separately | Pass | Pass |
| IV. Evidence over claims | Every FR and SC has a named check; device and #105 items are Blocked | Pass | Pass |
| V. Git and tracker boundaries | No issue changes; the pilot report is posted by the maintainer | Pass | Pass |
| VI. Specs are not releases | `Unreleased` entries only; no release before #105 | Pass | Pass |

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
   `v0.2.2` tag.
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
│   ├── launch.rs                   # plan_launch, LaunchFacts, LaunchStep
│   ├── pointer.rs                  # the pointer's bytes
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
├── KoraKit/Package.swift           # + KafkadeKit 0.2.2, Security, CoreFoundation
├── KoraKit/Package.resolved        # tracked
├── KoraKit/Sources/KoraKit/        # LaunchLock, LibraryVault, FolderProtection, LibraryItems,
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
| 1 | `kora-store`: schema, `EncryptedStore` with `MemoryStore` parity, the classify-first open, launch decisions (fail closed), pointer, keys; the suite moved into `kora-library`'s `conformance` module; refusal and launch tables; concurrency of first launch (lock file, in Rust tests); C1 to C4 in Rust with kora-owned points and outcome oracles; `kora-store`'s own diagnostics tests; guard, Cargo and deny changes; spec 004's revision; ADR-018; `pilot-report.md` | Rust checks pass on Linux and macOS; the SC-002 evidence command totals at least 1,000 qualifying stops on each. No `kora-ffi` or app change |
| 2 | `kora-ffi`: the exports, the `Store` enum, its diagnostics tests, and `kora-store` in its allow-list with a regression test; `KoraKit`: `LaunchLock`, `LibraryVault`, `FolderProtection`, startup states, messages, Get help, notices, `KoraSheet` and cover; KafkadeKit; entitlements; Release checks on linked inputs; `kafkade-scan` as plumbing. The apps still start in memory | `apple.py test` passes; `KoraKit`'s launch and refusal tests pass; no app saves yet |
| 3 | The apps open the encrypted library; `in_memory()` removed and `memory-backend` test-only, with `kora-ffi` and `KoraKit` tests moved to encrypted fixtures; spec 004's notice replaced (FR-005); saving-app UI tests (reopen, refusal, interruption and scan); docs and threat model; device evidence; changelog | **Merge**: only after #105 closes with its ADR accepted (FR-017). **Evidence**: each item Pass or Blocked with its gate (quickstart § Evidence gates). **Distribution**: none (R-12); saving builds only on the maintainer's devices with the maintainer's own test data until kafkade-core's Phase 4 (Q3), confirmed by the maintainer on PR 3's checklist |

Spec 004's PRs 3 and 4 merge on their own schedule; this spec's app evidence for
import, Up Next and played state waits for them (quickstart § Evidence gates).
Whichever of spec 004 PR 3 and this PR 3 merges second adds the export sentence
to the FR-005 notice, with its test.

### Open questions

All answered by the maintainer on 2026-12-29.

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

## Complexity Tracking

No violations. The policy changes above are explicit approvals, not exceptions to a
principle.

## Architecture decisions

- [ADR-018](../../docs/adr/018-encrypted-library-store.md) (Proposed): the
  encrypted store is a new crate, `kora-store`, over kafkade-core v0.2.2 by tag;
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
  | Stop during first creation | Pointer `creating`; the next launch continues it ([launch](contracts/launch.md) rows 17, 20, 21) |
  | Key item missing, unreadable or wrong | Refused; files and item unchanged |
  | Device not unlocked since restart | Waits; opens when protected data is available |
  | Library damaged, wrong key, unknown | Refused; files unchanged |
  | Newer kora's library | Refused; files unchanged, except after a needed rollback (FR-008's exception, P9) |
  | Protection or exclusion doesn't read back | Refused before anything is written |
  | Two processes at first launch, or a second copy while one is open | The library lock, held while a process has the library, lets one in; the other gets `Busy` |
  | A failure after an accepted library begins maintenance | The library closes; only the changes refusals.md § After maintenance began lists |
  | Finishing a creation fails before the pointer is durably `created` | The library is never handed to the app; the next launch resumes |
  | Library files without a pointer, or unknown files | Refused; nothing created |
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
| FR-001 | `python3 scripts/check-boundaries.py`; review: no crypto, key derivation or Keychain code in kora; Store `provider_is_commoncrypto` (macOS); Apple Release check on resolved features, native link inputs and both final apps (no OpenSSL); `Cargo.lock` at `v0.2.2` | Pending | |
| FR-002 | Store: `conformance` over `EncryptedStore` (all seven); `parity` tests against `MemoryStore` including `repeated_show_write_uses_the_last`; `cargo test -p kora-library --all-features --locked` unchanged results | Pending | |
| FR-003 | Store: `reopening_keeps_everything`, generated sequences reopened; Manual 1, 2 | Blocked: PR 3, gates (spec 004 PRs 3–4, #79), device | |
| FR-004 | Store: `launch` tests (rows 4, 5, 11–24, 16a, `fail_closed`, `restored_creating`, `kchk_leftover`), `concurrent_first_launch`, `shared_checks::creation` (incl. `scratch_is_discarded_before_retry`); Apple: `LibraryVaultTests.createsOnlyWhenNothingExists`, `finalizationFailureClosesBeforeHandOff`, `LibraryLockTests` (two processes); Manual 5 | Pending | |
| FR-005 | Apple: UI test `testLibraryLivesOnThisDevice`; source check that spec 004's notice text is gone; Manual 4 | Blocked: PR 3, after #105 | |
| FR-006 | Store: `shared_checks::changes::*` with outcome oracles; `commit_is_all_or_nothing`; Apple: the host-controlled refresh sequence (`testRefreshPausesInWrite`, scan, `testRecoverAfterPause`); the import sequence | Pending; import part Blocked: spec 004 PR 3 | |
| FR-007 | Store: `journal_repaired_only_with_matching_key_check`, `key_check_repaired_after_the_runner` (a failed repair closes the library as `maintenance_failed`), `key_check_newer_during_repair`, `migration_stop_after_key_check_repair`; `failure_phases`; Apple: `repairNoticeIsShown`, `startedAgainSurvivesAStop`, `LibraryVaultTests.failurePhases` | Pending | |
| FR-008 | Store: `refusal_table` (byte-for-byte, classify phase), `refused_after_rollback` and `blank_library_hot_journal` (the stated exception, `rolled_back` set), `incoming_wal_vault_is_refused_unchanged`; `failure_phases` (creation and maintenance failures, including the failing step's cleanup); Apple: `everyRefusalHasItsOwnMessage`; Manual 6 | Pending | |
| FR-009 | Store: `launch` tests (no refusal row writes); Apple: `refusalOffersOnlyTryAgainAndHelp`; Release check: no in-memory constructor or `MemoryStore` linked (PR 3) | Pending | |
| FR-010 | Store: `newer_library_is_refused` (runner `Ahead`, newer pointer), `newer_key_check_is_refused` (L11), `key_check_newer_during_repair` (L17), `incomplete_library`, `refused_after_rollback` | Pending | |
| FR-011 | Store: `c1_*`, `c2_*`, `shared_checks::{changes, creation, opening}`; Apple: `kafkade-scan` after a non-empty `library.db` is seen | Pending | |
| FR-012 | Store: `c2_no_key_in_files_or_text` with content and path sentinels; `cargo test -p kora-ffi --locked` `errors_carry_no_text`; Apple: `messagesCarryNoContent`, source check | Pending | |
| FR-013 | Apple: `FolderProtectionTests` (fail closed: empty or rootless inspection, Mac exclusion, Simulator recorded apart); Manual 7 | Blocked: device (Manual 7) | |
| FR-014 | Apple: `LibraryItemsTests.itemIsDeviceOnlyAfterFirstUnlock`; review: no `replacing: true`, no synchronizable item; signed Mac path | Blocked: signed Mac path until the team ID (Q4) | |
| FR-015 | Apple: UI test `testAppSwitcherShowsCover` (root, each sheet, remove alert); source check for `KoraSheet`; Manual 9 | Blocked: device (Manual 9) | |
| FR-016 | Store: `temporary_storage_stays_in_memory`; `refusal_table` L19, L20 via the mapping; boundary check: no `temp_store` in kora | Pending | |
| FR-017 | Merge record: #105 closed with its ADR accepted before PR 3 merges | Blocked: #105 open | |
| FR-018 | `pilot-report.md` lists P1 to P15 and any later cases; posted to kafkade-core#25 by the maintainer | Pending | |
| SC-001 | Store: `reopening_keeps_everything`; Manual 1, 2 on iPhone and Mac (both restarts) | Blocked: PR 3, gates and device | |
| SC-002 | `KAFKADE_TESTKIT_RUNS=128 cargo test -p kora-store --locked --lib shared_checks::changes -- --show-output` on macOS and on Linux; the printed `points` and `runs` of qualifying tests sum to ≥ 1,000 each | Pending | |
| SC-003 | Store: `refusal_table` and `launch` byte-for-byte comparisons of folder, pointer and key item; `refused_after_rollback` and `blank_library_hot_journal` (and, if it changes bytes, the WAL case) as the exceptions; creation and maintenance failures checked against their listed changes | Pending | |
| SC-004 | Store: `c1_*`, `shared_checks::*` scans; Apple: `kafkade-scan` and `trust_scan.py` after the scripted and interrupted UI sessions | Pending | |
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

## Approval

<!--
  Only the maintainer approves. Implementation needs its own explicit
  authorization, recorded as a separate row.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-29 | Plan | Accepted by the maintainer: Q1–Q8 answered, then `/speckit-tasks` requested. ADR-018 stays Proposed until accepted separately. Implementation not yet authorized. |
