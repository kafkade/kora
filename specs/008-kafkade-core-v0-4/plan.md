# Implementation Plan: Adopt kafkade-core v0.4.0

**Branch**: `008-kafkade-core-v0-4` | **Date**: 2026-12-31 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/008-kafkade-core-v0-4/spec.md`
(accepted 2026-12-31, D1–D5 as option A)

## Summary

Move kora's Rust and Swift code to kafkade-core v0.4.0 in one step, keeping every
listener-facing category, refusal and file outcome, then take the four answers
the maintainer chose:

- **Lease** (D1): `kora-store` holds the library's lease, exclusive while it
  decides and maintains, shared while open, inside kora's own lock.
- **Rollback** (D2): decide from the header the rollback restored, in the same
  open, and maintain that open library.
- **Keychain** (D3): kora's own Keychain stores gain `exists` and `list`; launch
  uses neither.
- **Cover** (D4): one shared cover window on iPhone, above every sheet and
  dialog; the removal confirmation stops closing.

The pilot report records each entry's v0.4.0 status. Nothing saved changes.

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned, edition 2024); Swift 6 language
mode, Xcode 26 or later; Python 3.11+ for scripts. Unchanged.

**Primary Dependencies**: kafkade-crypt, kafkade-store and kafkade-testkit
`v0.3.0` → `v0.4.0` by tag; the `kafkade-core` Swift package (KafkadeKeychain,
KafkadeProtection, KafkadeTestSupport) `0.3.0` → `0.4.0` exactly. kafkade-store
gains its `test-support` feature in `kora-store`'s dev-dependencies only.
`rusqlite` 0.44 and SQLCipher 4.21.0 are unchanged. No new crate or package.

**Storage**: The encrypted library, unchanged in format, schema and data
version; plus the empty lease file beside it (D1).

**Testing**: `cargo test` (kora-store's launch, refusal, rollback, busy and
reopen suites); Swift Testing for KoraKit on Mac and simulator; XCUITest on
iPhone including the stopped-write sequence and `CoverTests`; storage scans;
manual checks in [quickstart.md](quickstart.md).

**Target Platform**: iPhone on iOS 17.0+, Mac on macOS 14.0+, Apple Silicon;
the Rust crates still build and test on Linux. Unchanged.

**Project Type**: Native mobile and desktop apps over a shared Rust library.

**Performance Goals**: None new. Each lease taking waits at most 5 seconds.

**Constraints**: No byte change to saved data; every refusal identical (SC-002);
no SQL text or key material in errors; kora's own lock stays.

**Scale/Scope**: About 10 Rust and 10 Swift files, two script checks, one PR.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Pre-research | Post-design |
| --- | --- | --- | --- |
| I. AGENTS.md: Non-negotiable boundaries | Rust owns storage and its decisions; Swift owns Keychain, protection and the cover. Storage follows the shared vault format by tag; no crypto is written here. No plaintext fallback; a missing key is still refused. | Pass | Pass: the lease and the one-open rollback are the format's own rules ([research R3](research.md#r3-lease-d1-a-fr-008), [R5](research.md#r5-deciding-after-a-rollback-in-one-open-d2-a-fr-009)) |
| I. AGENTS.md: Changes and checks | Every check in AGENTS.md runs; `cargo deny` checks the new tag; Cargo.lock tracked | Pass | Pass |
| I. AGENTS.md: Git Policy | Agents stage and propose; the maintainer commits | Pass | Pass: the feature lives on `008-kafkade-core-v0-4` |
| II. Product truth and scope | R-07 (and R-01's Apple build); no gate changes status; sync, backups and erasing stay out | Pass | Pass |
| III. Approval gates | Spec accepted 2026-12-31 with D1–D5 as A; plan, tasks and implementation separately | Pass | Pass |
| IV. Evidence over claims | Every FR and SC has a named check below; device checks are Pending until run | Pass | Pass |
| V. Git and tracker boundaries | No issue, milestone or label edits; the pilot report is posted by the maintainer | Pass | Pass |
| VI. Specs are not releases | `Unreleased` changelog entries only | Pass | Pass |

**Policy changes that approving this plan approves** (none is a violation):

1. `scripts/apple.py`: the raw-presentation check (every sheet through
   `koraSheet`, so each is covered) is retired, because one window now covers
   every sheet (D4, [research R8](research.md#r8-the-shared-cover-d4-a-fr-011)).
2. `scripts/check-boundaries.py`: `kafkade-store`'s `test-support` feature is
   allowed in `kora-store`'s dev-dependencies and rejected anywhere else.
3. kafkade-core's version in kora's documents moves to v0.4.0; statements of
   what v0.3.0 did stay as history (FR-014).

## Project Structure

### Documentation (this feature)

```text
specs/008-kafkade-core-v0-4/
├── spec.md
├── plan.md                    # this file
├── research.md                # Phase 0
├── data-model.md              # Phase 1
├── quickstart.md              # Phase 1
├── contracts/
│   ├── lease.md               # how kora holds the lease
│   └── spec-006-changes.md    # what changes in spec 006's contracts
├── checklists/requirements.md
└── tasks.md                   # /speckit-tasks, not created here
```

### Source Code (repository root)

```text
Cargo.toml, Cargo.lock                     # kafkade-* v0.4.0
crates/kora-store/
├── Cargo.toml                             # dev: kafkade-store test-support
├── src/lib.rs                             # error mapping from SqliteFailure (R2), lease errors
├── src/store.rs                           # lease (R3), one-open rollback (R5)
├── src/inspection.rs                      # header rules shared by B11 and B12–B16
├── src/launch.rs                          # folder names by LibraryPaths::kind (R4)
├── src/tests/                             # refusals, phases, rollback, constructed table B (R10)
└── tests/                                 # busy (lease), launch (lease name), reopen
apple/KoraKit/
├── Package.swift, Package.resolved        # kafkade-core 0.4.0
├── Sources/KoraKit/LibraryItems.swift     # FaceID.notRequired
├── Sources/KoraKit/FolderProtection.swift # FolderInspection (R7)
├── Sources/KoraKit/Cover.swift            # coverScenesWhenInactive wrapper (R8)
├── Sources/KoraKitProbe/main.swift        # FileKeychain exists/list (R6)
└── Tests/KoraKitTests/                    # LoggingKeychain, FolderProtection, LibraryItems
apple/Kora/KoraApp.swift                   # the scene's cover
apple/Shared/KoraSheet.swift, LibraryView.swift   # no per-sheet cover; confirmation stays
apple/KoraUITests/CoverTests.swift         # the confirmation stays covered
scripts/apple.py, scripts/test_apple.py, scripts/check-boundaries.py, scripts/test_boundaries.py
specs/006-encrypted-library-storage/       # pilot report v0.4.0 column; contract notes
docs/, AGENTS.md, ADR mentions             # current version only (FR-014)
```

**Structure Decision**: No new crate, target or module. The store's changes stay
in `kora-store`, the Apple ones in KoraKit and the two apps.

### Delivery

One pull request, in this order, each step leaving every check passing:

1. Move to v0.4.0 and handle the breaking changes with behaviour unchanged
   (FR-001 to FR-007): errors, `Opened`, Keychain stores, `FaceID`,
   `FolderInspection`. Run every check (FR-007).
2. D2: one-open rollback, with the constructed table B cases (FR-009, FR-012).
3. D1: the lease and its name (FR-008).
4. D4: the shared cover (FR-011).
5. The pilot report, spec 006 contract notes, documents and changelog
   (FR-013, FR-014).

## Complexity Tracking

No violations.

## Architecture decisions

- None new. The lease and the one-open rollback follow the shared vault format
  ([ADR-016](../../docs/adr/016-shared-vault-format.md)) as kora's store
  already does ([ADR-018](../../docs/adr/018-encrypted-library-store.md)); the
  choices are the spec's D1–D5.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Unchanged format, schema and data version.
  A v0.3.0 library opens unchanged. A folder holding the lease's file is
  refused by a v0.3.0 build as unexpected files, changing nothing; going back
  isn't supported (D1 trade-off).
- **Failure and interruption handling**:

  | Interruption | State left behind |
  | --- | --- |
  | Lease held by another past the wait, before deciding | `Busy`; nothing changed but, at most, the empty lease file |
  | Lease held by another past the wait, after maintenance | `Busy`; the library is closed, as after a stop at that point |
  | Stop while holding the lease | Lease free at next launch; the library as spec 006 leaves it |
  | Rollback, then refusal | As now: the rollback is the only change, `rolled_back` set |
  | Rollback, then acceptance | As now, with one open instead of two |

- **Security boundaries**: Keys cross Swift and Rust as now (spec 006 R5,
  R17). The lease needs no key and its file holds nothing. Listing Keychain
  items isn't used at launch (D3), so no item name is read there. The cover
  window shows only kora's name, and VoiceOver reads only it while it shows.
- **Unchanged guarantees**: every refusal's category, message, actions and
  files (except spec 006 FR-008's rollback, as now); no plaintext fallback; no SQL text,
  path or key in errors or logs; temporary storage in memory (spec 006
  FR-016); kora's own lock; no network at launch; **CI Pass** and job names.

## Verification *(mandatory)*

"Rust" is `cargo test --workspace --all-features --locked`; "Apple" is
`python3 scripts/apple.py test`; "Manual n" is a step in
[quickstart.md](quickstart.md).

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo tree -i kafkade-store` (one version, `v0.4.0`); `Package.resolved` `0.4.0`; `cargo deny check` | Pass | `cargo tree -i kafkade-store`: one `kafkade-store v0.4.0` at `cc5f892`; `Package.resolved` `0.4.0` at `cc5f892`; `cargo deny check` passed; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1, 2026-12-31 |
| FR-002 | Rust: the `reopen` suite over libraries made by kora's v0.3.0 code (a fixture library committed from `main` before the move); Manual 1 | Pass; Manual 1 pending | `opens_a_v0_3_0_library` over the fixture T001 made on v0.3.0 passed, with a change saved and reopened; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1, 2026-12-31 |
| FR-003 | Rust: `store_error_categories` (every row of data-model.md's failure table, `StoreError::Busy`, an unknown code), `refusal_table`, `failure_phases`; `errors_carry_no_text` | Pass | `store_error_categories`, `refusal_table`, `failure_phases` and both `errors_carry_no_text` passed; a missing folder keeps `LibraryMissing` and `Failed` (`a_missing_folder_keeps_its_category`, Revision 1 item 1); macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1, 2026-12-31 |
| FR-004 | Apple: `FileKeychain` and `LoggingKeychain` pass KafkadeTestSupport's `KeychainConformance` | Pass | `loggingKeychainConforms` (full `KeychainConformance`) and `probeKeychainConforms` (the probe's `exists` and `list` check, Revision 1 item 2) passed |
| FR-005 | Apple: `itemIsDeviceOnlyAfterFirstUnlock` (with `.notRequired`) | Pass | `itemIsDeviceOnlyAfterFirstUnlock` passed with `.notRequired` |
| FR-006 | Apple: `FolderProtectionTests` (an unreadable folder from the inspector, and the existing rows) | Pass | `anUnreadableFolderIsReportedByTheInspector` and the existing `FolderProtectionTests` passed |
| FR-007 | Every command in [quickstart.md](quickstart.md) § Automated checks, after Delivery step 1 and again at the end | Pass | Every command in quickstart.md § Automated checks passed after Delivery step 1 (`apple.py test` through the scans; its Release build stopped only because later Rust edits began, tasks T011) and again at the end (tasks T036); macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1, 2026-12-31 |
| FR-008 | Rust: `lease_held_elsewhere_is_busy` (exclusive and shared holders; create and open), `lease_is_shared_while_open`, the table A row with the lease's file; Apple: every relaunch's folder check passes with the lease's file present; Manual 1 (lease file protected on a device); Manual 3 | Pass; Manual 1 and 3 pending | `lease_held_elsewhere_is_busy` (100 rounds each, exclusive and shared, create and open), `lease_is_shared_while_open`, `lease_held_by_another_process_is_busy`, `the_lease_file_never_decides`, `folder_hold_is_the_exclusive_lease` and `startsAgainOverAFolderHoldingOnlyTheLease` (Revision 2); every UI test relaunch passed the folder check with the lease's file; `checkAndApplyOnThisDevice` holds a lease file made after protection; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1, 2026-12-31 |
| FR-009 | Rust: `rollback_decides_in_one_open` (counts opens), B11–B16 over real libraries and constructed headers; spec 006's `refused_after_rollback` unchanged | Pass | `rollback_decides_in_one_open` (inspected and opened once each: failed first at twice each), `readable_header_rows`, `refused_after_rollback` and `not_started_hot_journal` passed |
| FR-010 | Review: `LibraryVault` calls neither `exists` nor `list`; Apple: the launch tests' Keychain log shows only `read` and `save` | Pass | Review: `LibraryVault` calls neither; `launchNeitherChecksNorListsItems` passed |
| FR-011 | Apple: `CoverTests` (root, sheet, and the confirmation still open after the cover); Manual 4 | Pass; Manual 4 pending | `CoverTests` (one cover above the root, both sheets and the confirmation, which stays open) and `testRemoveShowAsksFirst` passed; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1, 2026-12-31 |
| FR-012 | Rust: constructed table B cases pass; `python3 scripts/check-boundaries.py` rejects `test-support` outside dev-dependencies | Pass | `readable_header_rows` passed on constructed headers; `test_store_test_support_only_in_store_tests` and `python3 scripts/check-boundaries.py` passed |
| FR-013 | Review: the pilot report's v0.4.0 column against the tag's source | Pass | Review: pilot-report.md § "Status in v0.4.0 (spec 008)", each against tag `cc5f892`; new entries P24 and P25 |
| FR-014 | Review: a search for `v0.3.0` and `0.3.0` over `docs/`, `AGENTS.md`, `README.md`, ADRs and current contracts finds only history | Pass | Review: ADR-018 amended; AGENTS.md, README.md and docs/ name no kafkade-core version but R-07's v0.4.0; the other v0.3.0 mentions are history, the fixture and test samples (tasks T034) |
| SC-001 | Manual 1 | Pending: Manual 1 |  |
| SC-002 | Rust: `refusal_table` and `inspection_table` byte for byte on v0.4.0, apart from at most one empty lease file (T025); Manual 2 | Pass; Manual 2 pending | `refusal_table`, `inspection_table` and `refused_after_rollback` passed on v0.4.0 with the lease, leaving out only an empty lease file (`only_an_empty_lease_file_is_left_out`); macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1, 2026-12-31 |
| SC-003 | Apple, with the stopped-write sequence and storage scans; every Rust check | Pass | `python3 scripts/apple.py test`: "All Apple checks passed.", with both stopped-write sequences and three storage scans; every Rust check passed; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1, 2026-12-31 |
| SC-004 | Rust: the `busy` suite, 100 rounds through the lease; Apple: `aSecondLaunchIsBusyWhileTheFirstHoldsTheLibrary`, 100 rounds, through kora's lock (T026); Manual 3 | Pass; Manual 3 pending | `lease_held_elsewhere_is_busy`, 100 rounds through the lease; `aSecondLaunchIsBusyEveryTime`, 100 rounds through kora's lock; each `Busy` |
| SC-005 | Apple: `CoverTests`; Manual 4 | Pass; Manual 4 pending | `CoverTests` passed |
| SC-006 | Review: each pilot entry's v0.4.0 status against the tag | Pass | Review: every entry P1–P23 has a v0.4.0 status checked against tag `cc5f892` |

## Revisions

<!-- Append approved changes to the plan here instead of rewriting it. -->

### Revision 1 (proposed 2026-12-31 by the agent during implementation; not accepted)

Implementation differs from the plan in five small ways; no design change:

1. **A missing folder keeps its category.** The lease can't be taken where the
   library's folder is missing (L36). Opening there stays `LibraryMissing` and
   creating stays `Failed`, as before the lease (FR-003); contracts/lease.md
   and data-model.md said `Failed` for both and now say so.
2. **The probe's Keychain is checked by the probe.** `scripts/apple.py` keeps
   KafkadeTestSupport out of every target that isn't a test, and the probe is
   an executable, so `FileKeychain` can't run `KeychainConformance` (FR-004's
   check). The probe's `keychain-check` command runs the conformance suite's
   `exists` and `list` checks on it instead; `LoggingKeychain` runs the full
   suite.
3. **Tests drop a library before reopening it.** `LibraryVault.close()`
   already says the caller drops the library first. Three vault tests kept it
   alive across a second launch in the same process; with the lease, that
   second launch is busy. They now drop it first. The app reopens only from a
   failed or waiting state, holding no library.
4. **A lease taken with no wait can lose to a child process.** A process that
   starts another shares its open files with it until the new process runs its
   own program, so for that moment a dropped lease can look held. kora always
   waits, and so do its tests (new pilot entry P24).
5. **The bypass test expects `Busy` only.** Opening from a process that
   bypasses kora's lock now waits for kora's shared lease and is `Busy` every
   time (pilot P20), so `bypassingTheLockNeverDamagesAWritingHolder` asserts it,
   in two rounds of the lease's 5-second wait instead of five.

### Revision 2 (accepted 2026-12-31: the maintainer chose option A)

Code review found that a library folder kora once opened keeps the lease's
empty file, so when its library and key are gone, launch row A15's "remove the
empty folder" failed at every launch (`rmdir` on a folder that isn't empty). The
vault format lets nothing remove the lease's file, or the folder, while another
process may hold the lease, and `kora-store` and `kora-ffi` do no file I/O. So
`kora-ffi` exports `hold_library_folder(folder)`, returning a
`LibraryFolderHold` that holds the library's lease exclusively and names its
file (`lease_file_name()`). Before starting again, `LibraryVault` takes it,
removes the lease's file and the empty folder, then lets it go. A failure is
`CreationFailed`, and the next launch decides again. One new object crosses the
Swift/Rust boundary; Rust still opens no file.

## Approval

<!--
  Only the maintainer approves. Implementation needs its own explicit
  authorization, recorded as a separate row.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-31 | Plan | Accepted by the maintainer, with its three policy changes. Tasks requested (`/speckit-tasks`); implementation not yet authorized. |
| 2026-12-31 | Implementation | Authorized by the maintainer (`/speckit-implement`, after applying all `/speckit-analyze` remediations). |
| 2026-12-31 | Revision 2 | Accepted by the maintainer: option A, a boundary-exported hold on the library's lease while Swift removes a folder holding only the lease's file. |
