---

description: "Tasks for spec 008: adopt kafkade-core v0.4.0"
---

# Tasks: Adopt kafkade-core v0.4.0

**Input**: Design documents from `specs/008-kafkade-core-v0-4/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-31),
[spec.md](spec.md) (accepted 2026-12-31, D1–D5 as option A),
[research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Requested. The plan's Verification table names a test for each
requirement. Within each phase, write the tests first and see them fail.

**Organization**: By user story (US1–US5 in spec.md). Phase 2 holds the breaking
changes every story needs; it keeps behaviour unchanged.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1–US5)

## Delivery

One pull request (plan.md § Delivery), phases in order, every check passing at
the end of each.

## Path Conventions

Rust in `crates/kora-store/`, Swift in `apple/`, checks in `scripts/`. Paths
follow [plan.md](plan.md) § Source Code. New Swift test files are picked up by
`apple/project.yml`'s existing globs; confirm with `python3 scripts/apple.py build`.

---

## Phase 1: Setup

**Purpose**: Keep a library made by today's code, then move every package to
v0.4.0 together (FR-001, FR-002).

- [x] T001 Before changing any version, add an ignored test `make_v0_3_0_fixture` in `crates/kora-store/tests/reopen.rs` that builds a library with kora-store on v0.3.0 (synthetic shows, episodes, an Up Next and played state, with the suite's made-up `KEY`) into `crates/kora-store/tests/fixtures/library-v0.3.0/`, run it once, and keep the output with a README naming the commit and key; nothing from a real library. The test refuses to run if the fixture folder already exists, and the README says it must never be rebuilt after T002, since a rebuilt fixture would be a v0.4.0 library (verified: `make_v0_3_0_fixture` made `library.db` and `library.db.kchk` on v0.3.0; `opens_a_v0_3_0_library` passed on v0.3.0 and again on v0.4.0)
- [x] T002 Move `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` to tag `v0.4.0`, version `0.4.0`, in `Cargo.toml`'s workspace dependencies, and update `Cargo.lock` with `cargo update -p kafkade-store -p kafkade-crypt -p kafkade-testkit`; `cargo tree -i kafkade-store` shows one version (research R1) (verified: `cargo tree -i kafkade-store` shows one `kafkade-store v0.4.0` at `cc5f892`; Cargo.lock changed only the three kafkade-core entries)
- [x] T003 [P] Move the `kafkade-core` Swift package to `exact: "0.4.0"` in `apple/KoraKit/Package.swift` and update `apple/KoraKit/Package.resolved` with `swift package resolve --package-path apple/KoraKit` (verified: `Package.resolved` holds `0.4.0`, revision `cc5f892`, the same commit as the Rust crates)
- [x] T004 [P] Update the tag `scripts/test_apple.py` `test_tag_comes_from_the_workspace` expects to `v0.4.0`, and the `deny.toml` comment that names v0.3.0 (verified: `python3 -m unittest discover -s scripts` passed; `deny.toml`'s "from v0.3.0" says when kora began using the store, so it stays as history)

**Checkpoint**: The workspace resolves v0.4.0 everywhere; the build doesn't compile yet.

---

## Phase 2: Foundational (blocks every story)

**Purpose**: Handle v0.4.0's breaking changes with behaviour unchanged (FR-003
to FR-007).

### Tests first

- [x] T005 Write `store_error_categories` in `crates/kora-store/src/tests/refusals.rs`: one case per row of data-model.md `Storage failure category`, built with `SqliteFailure::from_code` (busy, locked, full, read-only, corrupt, an unknown code), plus `StoreError::Busy { at: None }` and `OpenError::Busy`; each gives today's `Refusal` (verified: failed to compile on the old mapping, then passed)

### Implementation

- [x] T006 Map store errors in `crates/kora-store/src/lib.rs` per data-model.md `Storage failure category`: `OpenError::Database(failure)`, `StoreError::StepFailed { cause, .. }` and `StoreError::Database(cause)` through `sqlite_code(cause.code())`, `StoreError::Busy { .. }` as `Busy`; `sqlite_error` stays for kora's own connection (research R2); then fix every other compile error in `crates/kora-store/src/` and its tests for `Opened` being `#[non_exhaustive]`, until T005 and `cargo test -p kora-store --all-features --locked` pass (verified: `cargo test -p kora-store --all-features --locked` passed, including `store_error_categories` and `opens_a_v0_3_0_library`; `Opened` needed no change, since kora only reads its fields)
- [x] T007 [P] Rename `faceID: .none` to `.notRequired` in `apple/KoraKit/Sources/KoraKit/LibraryItems.swift` and `apple/KoraKit/Tests/KoraKitTests/LibraryItemsTests.swift`; the item's other settings stay (FR-005, data-model.md `Keychain store`) (verified: `itemIsDeviceOnlyAfterFirstUnlock` passed)
- [x] T008 [P] Add `exists` and `list` to `FileKeychain` in `apple/KoraKit/Sources/KoraKitProbe/main.swift` (an item file's presence; the sorted item names under one service and access group) and to `LoggingKeychain` in `apple/KoraKit/Tests/KoraKitTests/VaultSupport.swift` (log, then delegate), and run KafkadeTestSupport's `KeychainConformance` over both in a new `apple/KoraKit/Tests/KoraKitTests/KeychainStoreTests.swift` (FR-004, data-model.md `Keychain store`, research R6) (verified: `loggingKeychainConforms` runs the full `KeychainConformance`; `FileKeychain` is checked by the probe's `keychain-check`, as KafkadeTestSupport can't reach the probe, plan Revision 1 item 2 (proposed); `probeKeychainConforms` passed)
- [x] T009 [P] Make `FolderProtection.evaluate` in `apple/KoraKit/Sources/KoraKit/FolderProtection.swift` take `FolderInspection`: `.unreadable` is `Protection.unreadable`; `.inspected` keeps today's rules, including a report without the folder itself being unreadable; add the unreadable case to `apple/KoraKit/Tests/KoraKitTests/FolderProtectionTests.swift` (FR-006, research R7) (verified: `anUnreadableFolderIsReportedByTheInspector` passed; `checkAndApplyOnThisDevice` now also writes `library.db.lease` after protection is applied and the folder is still held, on the Mac, research R4)
- [x] T010 Confirm D3 A: `apple/KoraKit/Sources/KoraKit/LibraryVault.swift` calls neither `exists` nor `list`, and the vault tests' `LoggingKeychain` log shows only `read` and `save` at launch (FR-010) (verified: `launchNeitherChecksNorListsItems` passed: two launches log `keychain.save` and never `keychain.exists` or `keychain.list`)
- [x] T011 Run every command in [quickstart.md](quickstart.md) § Automated checks, including `python3 scripts/apple.py test` (check `ps` for other projects' `xcodebuild` runs first) (FR-007) (verified on Phase 2's code: the Rust and script checks passed, 305 and 306 tests; `python3 scripts/apple.py test` ran KoraKit (97 on the Mac, 91 on the iPhone simulator), 23 UI tests, both stopped-write sequences and the storage scans, all passing, then stopped at the Release build because Phase 4's Rust edits had begun meanwhile ("Rust bindings are stale"); T036 runs everything end to end)

**Checkpoint**: kora builds and passes every check on v0.4.0 with no behaviour change.

---

## Phase 3: User Story 1 - The library opens and saves exactly as before (Priority: P1) 🎯 MVP

**Goal**: Prove FR-002, FR-003 and SC-002 on v0.4.0.

**Independent Test**: Open T001's v0.3.0 library and compare every item; run
spec 006's refusal tables byte for byte.

### Tests for User Story 1

- [x] T012 [US1] Write `opens_a_v0_3_0_library` in `crates/kora-store/tests/reopen.rs`: copy T001's fixture to a temporary folder, open it with `EncryptedStore::open`, and compare every show, episode, Up Next entry and played state with the fixture's README; then save a change and reopen (FR-002) (verified: `opens_a_v0_3_0_library` passed on v0.4.0)
- [x] T013 [US1] Run `refusal_table`, `inspection_table`, `failure_phases`, `refused_after_rollback` and `not_started_hot_journal` in `crates/kora-store/src/tests/`, and `errors_carry_no_text` in `crates/kora-ffi/tests/`, on v0.4.0; each passes unchanged, byte for byte where it compares files (SC-002, FR-003) (verified: all five kora-store tests and `errors_carry_no_text` passed on v0.4.0 after Phase 2, and again with the lease once T025 let comparisons leave out the lease's empty file)

**Checkpoint**: A v0.3.0 library opens unchanged, and every refusal is identical.

---

## Phase 4: User Story 2 - A library behind an unfinished write is decided in one step (Priority: P2)

**Goal**: Decide B11 from the header the rollback restored, in the same open (D2 A, FR-009).

**Independent Test**: Libraries needing rollback that are newer, from another
set and kora's own give today's outcomes, with one open each.

### Tests for User Story 2

- [x] T014 [P] [US2] Turn on `kafkade-store`'s `test-support` feature in `crates/kora-store/Cargo.toml`'s dev-dependencies only, and write failing cases in `scripts/test_boundaries.py` that `test-support` anywhere else is rejected (FR-012) (verified: the four refused cases failed first, then passed)
- [x] T015 [US2] Write `rollback_decides_in_one_open` in `crates/kora-store/src/tests/repair.rs`: a library needing rollback with a matching key check is opened exactly once while deciding (count `kafkade_store::open` calls through a test hook in `crates/kora-store/src/store.rs`), for kora's own library (accepted with the repaired-write notice), a newer one and another set's (refused with `rolled_back` set); it fails against today's code (verified: failed first, `(2, 2)` against `(1, 1)`, then passed)
- [x] T016 [P] [US2] Write table B cases built from `Header::new`, `Present::new` and `Inspection::new` in a new `crates/kora-store/src/tests/decisions.rs`, registered in `src/tests/mod.rs`: B12 to B16 over a restored header (complete, part way, newer, another set, unmarked, write-ahead log, unsupported key check) (FR-012, research R10) (verified: failed to compile without `decide_header`, then passed)

### Implementation for User Story 2

- [x] T017 [US2] Update `scripts/check-boundaries.py` until T014 passes; run `python3 scripts/check-boundaries.py` and `python3 -m unittest discover -s scripts` (verified: `python3 scripts/check-boundaries.py` and `python3 -m unittest discover -s scripts` passed)
- [x] T018 [US2] Factor table B's readable-header rules out of `decide_open` in `crates/kora-store/src/inspection.rs` into one function over a `Header` and a `KeyCheckState`, used by `decide_open` and by B11, and remove `decide_after_rollback` (data-model.md `Decision after a rollback`) (verified: `cargo test -p kora-store --all-features --locked` passed)
- [x] T019 [US2] In `open_in` in `crates/kora-store/src/store.rs`, keep the `Opened` from `open(…, Repair::AllowIfKeyCheckMatches)`, decide from `opened.header` and `opened.key_check`, and on acceptance carry that `Opened` into the key check's repair, migration and folded titles instead of opening again with `Repair::Refuse`; refusal keeps `rolled_back` (research R5), until T015 and T016 pass and T013's tests still pass (verified: `rollback_decides_in_one_open`, `readable_header_rows`, `refused_after_rollback`, `not_started_hot_journal` and `journal_repaired_only_with_matching_key_check` passed)

**Checkpoint**: B11 decides in one open; every rollback outcome is today's.

---

## Phase 5: User Story 3 - Two copies of kora never write one library at once (Priority: P2)

**Goal**: Hold the library's lease inside kora's lock (D1 A, FR-008, [contracts/lease.md](contracts/lease.md)).

**Independent Test**: A second process holding the lease, exclusive or shared,
makes kora report busy within its wait, changing nothing.

### Tests for User Story 3

- [x] T020 [P] [US3] Write `lease_held_elsewhere_is_busy` and `lease_is_shared_while_open` in `crates/kora-store/tests/busy.rs`: a child process holding `Lease::exclusive`, then `Lease::shared`, on the library's path; `EncryptedStore::create` and `::open` are `Busy` after the wait with only the lease's file changed (contracts/lease.md § Results), and while kora has the library open another process can take the lease shared but not exclusively (data-model.md `Lease.mode`, `Lease.wait`); run each 100 times for SC-004 (verified: `lease_is_shared_while_open` and `lease_held_by_another_process_is_busy` failed first, then passed; the 100-round `lease_held_elsewhere_is_busy` runs in one process with a 5 ms wait, and `a_missing_folder_keeps_its_category` checks L36, plan Revision 1 item 1 (proposed))
- [x] T021 [P] [US3] Write a table A case in `crates/kora-store/tests/launch.rs`: a folder holding the library's files and `library.db.lease`, and one holding only `library.db.lease` with a `creating` pointer (row A18), are planned as without it; `library.db.lease.x` is still an unexpected name (data-model.md `Library folder entries`) (verified: failed first, the lease's file sorted as unexpected, then passed)

### Implementation for User Story 3

- [x] T022 [US3] Sort the library folder's names with `LibraryPaths::kind` in `crates/kora-store/src/launch.rs` `sort` per data-model.md `Library folder entries`, until T021 passes (research R4) (verified: `cargo test -p kora-store --test launch --locked` passed, 9 tests)
- [x] T023 [US3] Take the lease in `crates/kora-store/src/store.rs`: `Lease::exclusive` before `create_in`'s and `open_in`'s first inspection, held through every step that may write, with `after_create`'s reopen of a published library run by an inner function under the same lease; then drop it, take `Lease::shared`, and keep it in `EncryptedStore` for its life (data-model.md `Lease.file`, `Lease.mode`, `Lease.wait`, `Lease.holder`, `Lease.released`; contracts/lease.md § Order) (verified: `cargo test -p kora-store --all-features --locked` passed; `EncryptedStore` holds the shared lease as its last field, so the connection closes first)
- [x] T024 [US3] Map `LeaseError` in `crates/kora-store/src/lib.rs` per data-model.md `Storage failure category` (`Busy`, and `File(kind)` through `file_error`), in the creation or maintenance phase contracts/lease.md § Results names, until T020 passes (verified: T020's tests passed)
- [x] T025 [US3] Make the file comparisons in `crates/kora-store/src/tests/support.rs` (`files()`'s callers in `refusals.rs` and `phases.rs`), `crates/kora-store/tests/` and `crates/kora-ffi/tests/common/mod.rs` (`snapshot`) accept exactly one extra, empty `library.db.lease` and nothing else, with a case that a non-empty or second extra file still fails; then `refusal_table`, `inspection_table` and `refused_after_rollback` pass with the lease (SC-002, contracts/lease.md § Results) (verified: `files_but_lease`, `names_but_lease` and kora-ffi's `snapshot_but_lease`; `only_an_empty_lease_file_is_left_out` shows a lease file with a byte, or another new file, still fails a comparison; every kora-store and kora-ffi test passed)
- [x] T026 [P] [US3] Repeat `aSecondLaunchIsBusyWhileTheFirstHoldsTheLibrary` in `apple/KoraKit/Tests/KoraKitTests/LibraryLockTests.swift` 100 times through kora's lock (a parameterized test), each `Busy` and never damaged or failed (SC-004) (verified: `aSecondLaunchIsBusyEveryTime` passed, 100 rounds in 165 seconds; `bypassingTheLockNeverDamagesAWritingHolder` now expects `Busy` every time, plan Revision 1 item 5 (proposed); three vault tests drop their library before reopening, item 3)
- [x] T038 [US3] Per plan Revision 2, export `hold_library_folder` and `LibraryFolderHold` in `crates/kora-ffi/src/launch.rs` over `kora_store::FolderHold` in `crates/kora-store/src/store.rs`, and remove the lease's file and the empty folder under it before starting again in `apple/KoraKit/Sources/KoraKit/LibraryVault.swift` (`VaultFiles.removeFile`), with failing-first `startsAgainOverAFolderHoldingOnlyTheLease` in `apple/KoraKit/Tests/KoraKitTests/LibraryVaultTests.swift` and `folder_hold_is_the_exclusive_lease` in `crates/kora-store/src/tests/lease.rs` (verified: the Swift test failed first with `creationFailed`, then passed; `folder_hold_is_the_exclusive_lease` passed; `listening_actions_are_not_exported` lists both new names; pilot entry P26)
- [x] T027 [US3] Run `python3 scripts/apple.py test`: every relaunch's folder check passes with the lease's file present, and the storage scans pass (FR-008, research R4) (verified: `python3 scripts/apple.py test` ended "All Apple checks passed.": 23 UI tests, KoraKit 99 on the Mac and 92 on the simulator, both stopped-write sequences, and three storage scans of 22–23 files each, the lease's files included, with 0 matches for 4 sentinels; every relaunch's folder check passed)

**Checkpoint**: kora holds the lease; launch ignores its file; busy is reported as today.

---

## Phase 6: User Story 4 - The app switcher never shows the library, even behind a dialog (Priority: P3)

**Goal**: One shared cover above every sheet and dialog on iPhone (D4 A, FR-011).

**Independent Test**: With the Library, a sheet and the removal confirmation
showing, kora inactive shows only its name; the confirmation is there on return.

### Tests for User Story 4

- [x] T028 [US4] Extend `apple/KoraUITests/CoverTests.swift`: with the "Remove [show]?" confirmation showing, make kora inactive; the cover shows and the confirmation's text isn't reachable; on return the confirmation is still open. It fails against today's code, which closes it (verified: failed first, two covers where one was expected, then passed)

### Implementation for User Story 4

- [x] T029 [US4] Replace `coveredWhenInactive` in `apple/KoraKit/Sources/KoraKit/Cover.swift` with a wrapper over `coverScenesWhenInactive` (iOS) that does nothing on the Mac, and apply it once to the scene's root in `apple/Kora/KoraApp.swift` (research R8) (verified: `coversSceneWhenInactive` in KoraKit; `CoverTests` passed)
- [x] T030 [US4] Drop the per-sheet cover from `koraSheet` in `apple/Shared/KoraSheet.swift`, keeping it as a plain sheet, and drop the `scenePhase` handler that closes the removal confirmation in `apple/Shared/LibraryView.swift`, until T028 and the rest of `CoverTests` pass (verified: `CoverTests` and `testRemoveShowAsksFirst` passed: one cover above the add sheet, the failures sheet and the confirmation, which stays open on return)
- [x] T031 [US4] Retire the raw-presentation check (`raw_presentations`, `raw_presentation_problems` and their call) in `scripts/apple.py` and its tests in `scripts/test_apple.py`, per the plan's policy change 1; run `python3 -m unittest discover -s scripts` (verified: `python3 -m unittest discover -s scripts` passed, 64 tests)

**Checkpoint**: The cover sits above everything on iPhone; nothing changes on the Mac.

---

## Phase 7: User Story 5 - The pilot record says what v0.4.0 fixed (Priority: P3)

**Goal**: The pilot report and spec 006's contracts record v0.4.0 (FR-013).

**Independent Test**: Each pilot entry has a v0.4.0 status matching the tag's source.

- [x] T032 [US5] Add a v0.4.0 status to every entry P1–P23 in `specs/006-encrypted-library-storage/pilot-report.md`, checked against the `v0.4.0` tag's source, with research R11's notes on the entries spec 008 retires, and any new case found while implementing as P24 on (data-model.md `Pilot entry`) (verified: a "Status in v0.4.0 (spec 008)" section gives P1–P23 their v0.4.0 status against tag `cc5f892`, and P24 and P25 are new; `npx --no-install markdownlint-cli2@0.24.2` passed)
- [x] T033 [P] [US5] Add the notes in [contracts/spec-006-changes.md](contracts/spec-006-changes.md) to `specs/006-encrypted-library-storage/contracts/launch.md` and `contracts/refusals.md`, above their rules, which stay as accepted (verified: notes above launch.md "The lock" and refusals.md "Rules"; markdownlint passed)

---

## Phase 8: Polish & Cross-Cutting Concerns

- [x] T034 [P] Move the current kafkade-core version to v0.4.0 in `docs/`, `AGENTS.md`, `README.md` and current contracts wherever they state it; statements of what v0.3.0 did stay (FR-014). Search for `v0.3.0` and `0.3.0` and record what stays as history (verified: ADR-018's Status gains an "Amended … by spec 008" sentence, as ADR-009 and ADR-014 do; AGENTS.md, README.md and docs/ name no kafkade-core version; spec 006's documents are its record and keep v0.3.0, with T033's notes; the remaining v0.3.0 mentions are the fixture's, deny.toml's history and test samples)
- [x] T035 [P] Add `Unreleased` entries to `CHANGELOG.md`: kora uses kafkade-core v0.4.0; on iPhone the "Remove [show]?" confirmation stays open while kora is in the app switcher, still covered; a library opened by this build can't be opened by earlier builds (verified: two `Changed` entries; markdownlint passed)
- [x] T036 Run every check in `AGENTS.md` § Changes and checks, including `python3 scripts/apple.py test` and `npx --no-install markdownlint-cli2@0.24.2` (verified: `cargo fmt --all -- --check`, both `cargo test --workspace` runs (314 and 315 tests), `cargo clippy … -D warnings`, `cargo build`, `python3 scripts/check-boundaries.py`, `python3 -m unittest discover -s scripts` (64 tests), `python3 scripts/apple.py test` (T027), `cargo deny check`, `actionlint` and `npx --no-install markdownlint-cli2@0.24.2` passed, last after plan Revision 2's fix; `zizmor` isn't installed here and no workflow changed)
- [ ] T037 Run [quickstart.md](quickstart.md) manual checks 1–5 on iPhone and Mac and record device, OS, build and results (the maintainer)

## Dependencies & Execution Order

### Phase dependencies

- **Setup (Phase 1)**: T001 runs first, on today's code; then T002–T004.
- **Foundational (Phase 2)** needs Phase 1 and blocks every story.
- **US1 (Phase 3)** needs Phase 2 only.
- **US2 (Phase 4)** and **US3 (Phase 5)** both change `crates/kora-store/src/store.rs`: run US2 first, then US3.
- **US4 (Phase 6)** needs Phase 2 only; it touches only Apple files and scripts.
- **US5 (Phase 7)** needs US2 and US3 (what they retire) and records US4.
- **Polish (Phase 8)** after every story.

### Within each story

- Tests first, failing; then the implementation; then the story's checks.
- Tasks that touch `crates/kora-store/src/store.rs`, `crates/kora-store/src/lib.rs` or `scripts/apple.py` run one at a time.

### Parallel opportunities

- Phase 1: T003 and T004 together after T002.
- Phase 2: T007, T008 and T009 (Swift) alongside T005–T006 (Rust).
- Phase 4: T014 and T016 together.
- Phase 5: T020 and T021 together.
- US4 (Phase 6) alongside US2 and US3: different files.

## Parallel Example: Phase 2

```bash
Task: "Map store errors in crates/kora-store/src/lib.rs (T006)"
Task: "FaceID.notRequired in apple/KoraKit/Sources/KoraKit/LibraryItems.swift (T007)"
Task: "exists and list in FileKeychain and LoggingKeychain (T008)"
Task: "FolderInspection in apple/KoraKit/Sources/KoraKit/FolderProtection.swift (T009)"
```

## Implementation Strategy

### MVP first

1. Phase 1 and Phase 2: kora on v0.4.0, unchanged.
2. Phase 3 (US1): prove it. Stop and validate: this alone is a shippable move.

### Incremental delivery

1. US2: one-open rollback.
2. US3: the lease.
3. US4: the shared cover.
4. US5 and Polish: the record, documents and changelog.

## Notes

- No library holds real data; fixtures are synthetic with made-up keys.
- No message, log or error may hold SQL text, a path beyond spec 006's, or key material.
- Never open the library outside kora's lock; never take two leases on one path in one process.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.

## Phase N+1: Verification and documentation

- [x] TV01 Fill the plan's Verification table in `specs/008-kafkade-core-v0-4/plan.md` with each command, result, and evidence; manual rows stay Pending until T037 (verified: every FR and SC row filled; manual checks stay Pending for the maintainer, T037)
- [x] TV02 Update directly related documentation and the changelog's Unreleased section (T033–T035) (verified: T033–T035, and R-07 in `docs/release-alpha.md`)
- [x] TV03 Update `docs/release-alpha.md` R-07 only as far as the evidence supports, and propose #82's checklist update for the maintainer, who also posts the pilot report to kafkade/kafkade-core#25; agents don't edit issues (verified: R-07 names v0.4.0 and the lease, gate still pending; #82's checklist update is proposed to the maintainer, not made)
