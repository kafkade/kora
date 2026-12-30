---

description: "Tasks for spec 006: encrypted library storage on kafkade-core"
---

# Tasks: Encrypted library storage on kafkade-core

**Input**: Design documents from `specs/006-encrypted-library-storage/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-29, Q1–Q8 decided; with
Revision 1 and its rounds 2 to 5, proposed after an independent review),
[spec.md](spec.md) (accepted 2026-12-29, D1–D4 as option A; FR-004 clarified;
Revision 1's proposed changes to FR-008, SC-003, one edge case and one
assumption), [ADR-018](../../docs/adr/018-encrypted-library-store.md) (Proposed),
[research.md](research.md) (R13–R20 from Revision 1), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Requested. The plan's Verification table names a check for each FR and
SC. Within each phase, write the tests first and see them fail.

**Organization**: By user story. All four stories are P1; they are ordered by
dependency: keeping the library (US1) before interruptions (US2), refusals (US3)
and nothing readable (US4). Each story's tasks are split by PR; follow the
Delivery table, not the phase order, when building a PR.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1–US4)

## Delivery

| PR | Tasks | Done when |
| --- | --- | --- |
| 0 | T001 (the maintainer merges `main`, with spec 004 PR 2 #121, into this branch) | `kora-library` and the `Library` object exist on this branch |
| 1 | T002–T029; T049–T054; T061–T067; T074–T075 | Rust checks pass on Linux and macOS, and the SC-002 command totals at least 1,000 qualifying stops on each. No `kora-ffi` or app change |
| 2 | T030–T042; T055–T056; T068–T071; T076–T085 | `python3 scripts/apple.py test` passes; no app saves yet |
| 3 | T043–T048; T057–T060; T072–T073; T086–T097; TV01–TV03 | **Merge** only after #105 closes with its ADR accepted (FR-017, Q2). **Evidence** recorded Pass or Blocked with its gate. **Distribution**: none; saving builds only on the maintainer's devices with the maintainer's own test data until kafkade-core's Phase 4 (Q3) |

## Evidence owners

Each Verification row in plan.md has one task that records it; TV01 only audits
that every row is filled.

| Rows | Owner |
| --- | --- |
| FR-001, FR-016 | T097 |
| FR-002 | T021 |
| FR-003, FR-004, FR-005, SC-001 | T047 |
| FR-006, FR-007 | T060 |
| FR-008, FR-009, FR-010, SC-003 | T073 |
| FR-011, SC-004 | T087 |
| FR-012 | T085 |
| FR-013, FR-014, FR-015, SC-005 | T088 |
| FR-017 | T090 |
| FR-018, SC-006 | T096 |
| SC-002 | T054 |
| SC-007 | T048 |

## Path Conventions

Rust in `crates/`, Swift in `apple/`, checks in `scripts/`. Paths follow
[plan.md](plan.md) § Source Code. `kora-store`'s test-only code lives in the
`cfg(test)` folder `crates/kora-store/src/tests/`, the only place in its sources
allowed file access. New Swift files under `apple/Shared/`, `apple/KoraKit/` and
`apple/KoraUITests/` are picked up by `apple/project.yml`'s source globs; confirm
with `python3 scripts/apple.py build`. All test data is made up. Names of
interface values follow [contracts/library-boundary.md](contracts/library-boundary.md).

---

## Phase 1: Setup

**Purpose**: The branch's prerequisites, the new crate, kafkade-core by tag, and
the guard that admits them (plan policy changes 1, 2 and 5).

- [ ] T001 (PR 0, maintainer) Merge `main` with #121 into `006-encrypted-library-storage`, keeping both the ADR-017 and ADR-018 rows in `docs/adr/README.md`; confirm `crates/kora-library/src/store.rs` and `crates/kora-ffi/src/library.rs` exist and `cargo test --workspace --all-features --locked` passes
- [ ] T002 Add `[workspace.dependencies]` for `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` (`git = "https://github.com/kafkade/kafkade-core"`, `tag = "v0.2.2"`, `version = "0.2.2"`) and `crates/kora-store` to `members` in `Cargo.toml`; create `crates/kora-store/Cargo.toml` (`publish = false`, edition 2024, AGPL-3.0-only; dependencies `kafkade-crypt`, `kafkade-store` with `sqlcipher`, `kora-feed`, `kora-library`, `rusqlite` 0.44 with `bundled-sqlcipher`; dev-dependencies `kafkade-testkit`, `kora-library` with `conformance`, `rusqlite` with `hooks`) and `crates/kora-store/src/lib.rs` with the modules in plan.md § Source Code; refresh `Cargo.lock` (research R1–R3)
- [ ] T003 [P] Write `crates/kora-store/README.md`: what the crate owns (the encrypted store, launch decisions, the pointer), that every file operation is kafkade-store's, the classify-first open, the provider by target, and links to ADR-018, the vault format and the contracts
- [ ] T004 Write failing cases in `scripts/test_boundaries.py` for: `kora-store` as a fifth active package with exactly T002's direct dependencies; `std::fs`, `std::net`, `std::process` or a network crate in `crates/kora-store/src` rejected except under `src/tests/`; `kafkade-testkit` and `kora-library`'s `conformance` feature rejected outside dev-dependencies; `temp_store` in `crates/kora-store/src` outside `src/tests/` rejected (FR-016); `kora-store`'s `write-rendezvous` feature rejected unless enabled only by `kora-ffi`'s `fault-injection`; `kora-library`'s dev-dependency on itself with `conformance` allowed (R37)
- [ ] T005 Update `scripts/check-boundaries.py` (`ALLOWED`, `NO_IO_SOURCES` with the `src/tests` exclusion, the dev-only rules, the `temp_store` rule and the `write-rendezvous` rule) until T004 passes; run `python3 scripts/check-boundaries.py` and `python3 -m unittest discover -s scripts`
- [ ] T006 [P] Update `deny.toml`'s comments: the kafkade-core Git source is used and its version check covers kora (Q7); `sqlcipher-src` and `foldhash` also serve `kora-store`. Run `cargo deny check` and record any licence the kafkade crates add (research R2, R3)
- [ ] T007 Move the store conformance suite (seven guarantee functions, macro, helpers) and the generated sequences' generator and model from `crates/kora-library/tests/` into a public module behind an opt-in `conformance` feature, in `crates/kora-library/Cargo.toml` and `crates/kora-library/src/conformance.rs`, unchanged; `crates/kora-library/tests/store_conformance.rs` and `crates/kora-library/tests/sequences.rs` invoke it, with the same tests and results as before. `kora-library` enables `conformance` for its own integration tests through a dev-dependency on itself (`kora-library = { path = ".", features = ["conformance"] }`), so `cargo test -p kora-library --no-default-features --locked` and `--all-features` each list the same tests before and after the move, compared and recorded; if Cargo or the guard can't take the self dev-dependency, stop and propose the fallback in R37 as a plan revision (research R1, R37)
- [ ] T008 [P] Add spec 004's D1 A revision: a Revisions entry in `specs/004-podcast-library/plan.md` and a note in `specs/004-podcast-library/spec.md` pointing Story 7, FR-037–FR-041 and SC-009–SC-011 to spec 006 (FR-041 is spec 006's FR-017); a note in `specs/004-podcast-library/data-model.md` that the unsubscribe marker and operation log move to #83; and the handoff that whichever of spec 004 PR 3 and spec 006 PR 3 merges second adds the export sentence to the FR-005 notice (research R4, R19)
- [ ] T009 [P] Create `specs/006-encrypted-library-storage/pilot-report.md` for kafkade-core#25 with entries P1–P15 (research R12 and its addenda), each with what kora did instead (FR-018)

**Checkpoint**: The workspace builds with an empty `kora-store` from kafkade-core
`v0.2.2`, the guard enforces its boundary, and the suite is reusable.

---

## Phase 2: Foundational (PR 1, blocks every story)

**Purpose**: The schema, keys, refusal categories and `EncryptedStore` passing
spec 004's conformance suite with `MemoryStore`'s exact semantics.

### Tests first

- [ ] T010 [P] Run the conformance suite over `EncryptedStore` in `crates/kora-store/src/tests/conformance.rs`: a new library in a new temporary folder per test, and an arm that panics inside `commit` while the connection's mutex is held (contracts/storage.md § Conformance; FR-002)
- [ ] T011 [P] Write round-trip tests in `crates/kora-store/tests/round_trip.rs`: every address form (private with credentials, `http` recorded as insecure) through show, previous and episode addresses; every refresh code; chapters with and without `end_ms` and `url`; a counter, position or chapter start above `i64::MAX` is `Rejected`
- [ ] T012 [P] Write `mixed_batch_matches_memory_store` (an `Unsubscribe` with its show's deletion and episode operations) and `feed_key_reassignment_in_any_order` (an address moved between two shows, written in both orders) in `crates/kora-store/tests/parity.rs`, and `repeated_show_write_uses_the_last` (show A written twice, its first address claimed by show B), each comparing `EncryptedStore` with `MemoryStore` on the same batch (research R14, R25)
- [ ] T013 [P] Write `fold_is_stable` in `crates/kora-store/tests/schema.rs`: fixed titles fold to recorded strings, so a change to `kora_library::search::fold` fails until a migration step clears the folded titles (research R4)

### Implementation

- [ ] T014 Write migration step 1, `initial_schema`, in `crates/kora-store/migrations/001_initial_schema.sql` and the set `kora-library` in `crates/kora-store/src/schema.rs`, with the tables, keys, checks and indexes of data-model.md `library.id`, `library.counter`; `show.id`, `show.title`, `show.folded_title`, `show.description`, `show.address`, `show.podcast_guid`, `show.refresh_state`, `show.refresh_reason`, `show.refresh_status`; `show_address.show`, `show_address.position`, `show_address.address`; `feed_key.key`, `feed_key.show`; `episode.id`, `episode.show`, `episode.title`, `episode.folded_title`, `episode.published`, `episode.duration_secs`, `episode.audio`, `episode.publisher_id`, `episode.enclosure`, `episode.normalized_title`, `episode.published_day`, `episode.in_feed`, `episode.feed_order`; `chapter.episode`, `chapter.position`, `chapter.title`, `chapter.start_ms`, `chapter.end_ms`, `chapter.url`; `listening.episode`, `listening.seek_counter`, `listening.seek_ms`, `listening.furthest_counter`, `listening.furthest_ms`, `listening.played_counter`, `listening.played`; `queue_entry.episode`, `queue_entry.member_counter`, `queue_entry.member`, `queue_entry.index_counter`, `queue_entry.index_text`; no `PRAGMA` in the step
- [ ] T015 [P] Implement `crates/kora-store/src/keys.rs`: `AppId::new("kora")`; the provider by target; `new_library_id()` and `new_database_key()` from `kafkade_crypt`, their failures as `NoRandomness`; inbound key bytes wrapped in a zeroizing owner before the length check of data-model.md `Database key item.length`, wiped on every path including errors (research R17, C4)
- [ ] T016 Define data-model.md `Refusal.category` (every category in contracts/refusals.md, no data) `OpenNotices.journal_repaired` and `OpenNotices.key_check_repaired`, and data-model.md `OpenFailure.phase`, `OpenFailure.category` and `OpenFailure.rolled_back` in `crates/kora-store/src/lib.rs`, with the mapping from kafkade-store's exact types: `OpenError` and `UnsafeEngine`; runner `StoreError` by variant, reading only the SQLite extended code of `StepFailed` and `Database` and dropping the error; `Debug` and `Display` print the category only (research R17, F12)
- [ ] T017 Implement the row codec in `crates/kora-store/src/codec.rs`: addresses as canonical text parsed back with `FeedAddress::parse` (data-model.md `show.address`, `show_address.address`, `episode.audio`, `episode.enclosure`); data-model.md `show.refresh_state`, `show.refresh_reason`, `show.refresh_status` codes; chapters per data-model.md `chapter.title`, `chapter.start_ms`, `chapter.end_ms`, `chapter.url`; the `i64::MAX` bounds as `Rejected`; until T011 passes
- [ ] T018 Implement `EncryptedStore::create(folder, key)` and `EncryptedStore::open(folder, key, mode)` in `crates/kora-store/src/store.rs` as contracts/launch.md § Steps "Open", in two phases (research R21). Classify, writing nothing: `open` with `Repair::Refuse`; `PRAGMA journal_mode` other than the rollback journal refused as `NotKoraLibrary` and the connection closed; `MigrationSet::progress` (refuse `Ahead`, other sets, unmarked files; accept `Empty` only in `resume_creation`, refusing it as `IncompleteLibrary` in `ordinary`, R35); a newer key check (`Unsupported`) refused as `NewerKora` (R34); the `Repair::AllowIfKeyCheckMatches` open only after `NeedsRepair`, then the same checks. Maintain, for an accepted library, a matching key check first, before any other write: `repair_key_check` setting data-model.md `OpenNotices.key_check_repaired` on `Ok(())`, continuing without a notice on `KeyCheckFine`, and closing the store as `maintenance_failed` before any other write on `KeyCheckNewer` (category `NewerKora`) or any other error (R29, R34, R41); then foreign keys on and a 3-second busy timeout, the migration, and filling missing data-model.md `show.folded_title` and `episode.folded_title`; classify failures are `refused`, with data-model.md `OpenFailure.rolled_back` set when they follow the repair open's rollback (R42); maintain failures close the store as `maintenance_failed` with the changes contracts/refusals.md § After maintenance began lists. `create` maps its `kafkade_store::Library` result with no notices, and its failures as `creation_failed`
- [ ] T019 Implement the `LibraryStore` queries in `crates/kora-store/src/store.rs`: `shows()` with counts from data-model.md `queue_entry.member` and `listening.played`; `show_by_address` through data-model.md `feed_key.key`; `episodes` and `episode` with listening and queue rows (data-model.md `queue_entry.episode` rows exist as `MemoryStore`'s do); `queue()` by data-model.md `queue_entry.index_text` then episode; `search` over folded titles in the trait's order; `counter()` from data-model.md `library.counter`
- [ ] T020 Implement `commit` in `crates/kora-store/src/store.rs` as data-model.md § Commit steps 0–6: writes reduced to the last per id (step 0); `MemoryStore`'s checks (`Subscribe` needs its show after the batch, `Unsubscribe` needs nothing, episode operations need their episode); deletes; every written show's data-model.md `feed_key.show` rows removed before any is inserted, with data-model.md `show_address.position`; episodes with data-model.md `chapter.episode` and `chapter.position` replaced whole; changes applied with `change::apply` to episode rows only, every change setting data-model.md `library.counter`; constraint failures `Rejected` with the store open; other errors and panics close it (Q8); a `cfg(test)` fault for T010; until T010 and T012 pass (R25)
- [ ] T021 Run `cargo test -p kora-store --locked`, `cargo test -p kora-library --all-features --locked`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` and `cargo fmt --all -- --check` on macOS and in the Linux Validate job, and record FR-002 in plan.md § Verification
- [ ] T022 Run `cargo deny check` and `cargo build --workspace --all-features --locked`; confirm `Cargo.lock`'s kafkade entries name the `v0.2.2` commit and SQLCipher is 4.21.0 or later

**Checkpoint**: `EncryptedStore` passes all seven guarantees and matches
`MemoryStore`; stories can start.

---

## Phase 3: User Story 1 - The library is still there tomorrow (Priority: P1) 🎯 MVP

**Goal**: The library is found, created once, kept encrypted, and intact after
closing and reopening offline; no text says nothing is saved.

**Independent Test**: In Rust, change, close and reopen a library and compare every
value (`cargo test -p kora-store --locked --test reopen`); in the apps, build a
library, close kora (and restart the device), reopen offline, and compare
(quickstart Manual 1, 2, within its evidence gates).

### Tests for User Story 1 (PR 1)

- [ ] T023 [P] [US1] Write `reopening_keeps_everything` in `crates/kora-store/tests/reopen.rs`: every kind of change including positions, then drop and reopen with the same key, and compare every show, episode, queue entry, listening state and the counter (FR-003, SC-001)
- [ ] T024 [P] [US1] Run spec 004's generated sequences over `EncryptedStore` with 1,000 seeds in `crates/kora-store/tests/sequences.rs`, comparing after every action and after reopening
- [ ] T025 [P] [US1] Write pointer tests in `crates/kora-store/tests/pointer.rs`: exact format round trip with and without the notice line; every malformed form `unreadable`; a higher version `newer`
- [ ] T026 [P] [US1] Write the opening and creating rows of contracts/launch.md § Decisions (rows 4, 11, 15, 16, 19, 20, 24, including marker removal) and `plan_launch_is_deterministic` (same facts, same step; no id or key made) in `crates/kora-store/tests/launch.rs` (FR-004)
- [ ] T027 [P] [US1] Write `concurrent_first_launch` in `crates/kora-store/src/tests/first_launch.rs`: two child processes run the first-launch steps under a lock file as contracts/launch.md § The lock says, and one killed while holding it; exactly one library and one key result, and the lock is released on death (D2)

### Rust (PR 1)

- [ ] T028 [US1] Implement the pointer in `crates/kora-store/src/pointer.rs`: `read_pointer` and `pointer_bytes` for data-model.md `Library pointer.marker`, `Library pointer.version`, `Library pointer.library_id`, `Library pointer.state` and `Library pointer.notice`, giving data-model.md `PointerRead.kind`, `PointerRead.library_id` and `PointerRead.started_again`; until T025 passes
- [ ] T029 [US1] Implement `plan_launch` in `crates/kora-store/src/launch.rs` as contracts/launch.md § Decisions, all rows in order (1–24 and 16a) and `Failed` for unlisted combinations, over data-model.md `LaunchFacts.pointer`, `LaunchFacts.libraries_entries`, `LaunchFacts.folder_entries`, `LaunchFacts.protection` and `LaunchFacts.key`, classifying names by data-model.md `Library folder.entries` (library files, key-check leftover, scratch, creation marker per data-model.md `Library folder.creation_marker`, WAL evidence, unknown), and returning data-model.md `LaunchStep.kind`, `LaunchStep.library_id`, `LaunchStep.make_key`, `LaunchStep.mark_created`, `LaunchStep.mode` (row 16 needs the creation marker; row 16a refuses a database behind `creating` without it, R35), `LaunchStep.remove_empty_folder`, `LaunchStep.remove_creation_marker` and `LaunchStep.refusal`; until T026 and T027 pass (US3 adds the refusal rows' tests)

### Tests for User Story 1 (PR 2)

- [ ] T030 [P] [US1] Write `kora-ffi` tests in `crates/kora-ffi/tests/launch.rs` and `crates/kora-ffi/tests/library.rs` for `read_pointer`, `pointer_bytes` and `plan_launch` (each returning `Result`), `new_library_id` (16 bytes), `new_database_key` (32 bytes), `Library.create`, `Library.open` and `Library.notices` over the encrypted backend, each `OpenFailure` phase, and a wrong-length key giving `KeyUnreadable`; `preview_allocates_nothing` and `missing_randomness_changes_nothing` move to the Rust-only `Library::open_with_ids`; the other existing tests keep the memory backend in this PR
- [ ] T031 [P] [US1] Write `LibraryVaultTests` in `apple/KoraKit/Tests/KoraKitTests/LibraryVaultTests.swift` with the Keychain double, a `FolderProtection` fake and real SQLCipher in a temporary folder: `createsOnlyWhenNothingExists`, the first-launch order (lock, pointer `creating` synced, folder protected, creation marker synced, key item, library, pointer `created`, marker removed), reopening, starting again with the notice, continuing an unfinished creation with its own key item only under FR-004's exception, waiting for unlock with each platform's text, and `finalizationFailureClosesBeforeHandOff` (making the pointer durably `created` failing before its rename, and after its rename but before its folder sync: the library is never handed to `LibraryModel`, the marker stays, and the next launch resumes) and `markerRemovalIsRetried` (after a durable `created` pointer the library stays open and the next launch removes the marker) (R40)
- [ ] T032 [P] [US1] Write `LibraryLockTests` in `apple/KoraKit/Tests/KoraKitTests/LibraryLockTests.swift` and the test-only executable target `KoraKitProbe` (never a product) in `apple/KoraKit/Package.swift` and `apple/KoraKit/Sources/KoraKitProbe/main.swift`, with a file-backed test Keychain: two processes running the real `LibraryLock` and `LibraryVault` at first launch make one library and one key item; two "start again" launches make one new library; a second launch against an idle holder and against a holder in a write gets `Busy`; a holder killed while holding leaves the lock free (D2, R24)

### Boundary and KoraKit (PR 2)

- [ ] T033 [US1] Replace `Library`'s concrete store with the `Store` enum (`Encrypted`, `Memory`) implementing `LibraryStore` by delegation in `crates/kora-ffi/src/library.rs`, moving `memory_store()` helpers to it; `in_memory()` keeps working in this PR (research R19, C2)
- [ ] T034 [US1] Add `kora-store` to `crates/kora-ffi/Cargo.toml`; implement `Library.create`, `Library.open` with data-model.md `LaunchStep.mode`, `Library.notices`, `OpenFailure` with its three phases (data-model.md `OpenFailure.phase`, `OpenFailure.category`) and the Rust-only `Library::open_with_ids` in `crates/kora-ffi/src/library.rs`, and `read_pointer`, `pointer_bytes`, `plan_launch`, `new_library_id` and `new_database_key` with UniFFI records for data-model.md `PointerRead`, `LaunchFacts`, `LaunchStep`, `Refusal` and `OpenNotices` in `crates/kora-ffi/src/launch.rs`, every export returning `Result` as contracts/library-boundary.md requires; add `kora-store` to `kora-ffi`'s allow-list in `scripts/check-boundaries.py` with a failing-first regression case in `scripts/test_boundaries.py`, so `python3 scripts/check-boundaries.py` passes on this PR as it did on PR 1 (R26); until T030 passes
- [ ] T035 [US1] Regenerate the bindings with `python3 scripts/apple.py build`; extend the export check in `scripts/apple.py` and `scripts/test_apple.py` to the new functions and constructors
- [ ] T036 [US1] Add KafkadeKit to `apple/KoraKit/Package.swift` (`exact: "0.2.2"`; `KafkadeKeychain` and `KafkadeProtection` for `KoraKit`, `KafkadeTestSupport` for `KoraKitTests` only; `Security` and `CoreFoundation` in `linkerSettings`) and track `apple/KoraKit/Package.resolved`
- [ ] T037 [US1] Add `apple/Kora/Kora.entitlements` and `keychain-access-groups` in `apple/KoraMac/KoraMac.entitlements`, and the Info.plist key `KoraKeychainAccessGroup` for both apps in `apple/project.yml`, for data-model.md `Database key item.access_group`; confirm unsigned builds (`CODE_SIGNING_ALLOWED=NO`) still build and test. The signed Mac access-group check stays Blocked until the maintainer's team ID exists (Q4)
- [ ] T038 [US1] Implement `LibraryItems` in `apple/KoraKit/Sources/KoraKit/LibraryItems.swift` from data-model.md `Database key item.name`, `Database key item.service`, `Database key item.access_group`, `Database key item.availability`, `Database key item.face_id`, `Database key item.synchronizable` and `Database key item.replacing`
- [ ] T039 [US1] Implement `LibraryLock` in `apple/KoraKit/Sources/KoraKit/LibraryLock.swift` from data-model.md `Library lock.path`, `Library lock.mode` and `Library lock.held_until`: held while this process has the library, released on refusal, while waiting for unlock, on close and by the system on exit; until T032 passes
- [ ] T040 [US1] Implement `LibraryVault` in `apple/KoraKit/Sources/KoraKit/LibraryVault.swift` as contracts/launch.md: under `LibraryLock`, gather the facts in stages (pointer, then data-model.md `Library folder.path` listings, `FolderProtection.check`, the key item); follow each step, writing and syncing data-model.md `Library folder.creation_marker` before saving a key and removing it after the pointer says `created`; write the pointer by write-beside, sync, rename and folder sync, outside the excluded folder (data-model.md `Library pointer.backup`); keep no key `Data` beyond each call; report a failure in its own create steps (pointer, folder, marker, key save) as data-model.md `OpenFailure.phase` `creation_failed`; hand the library to `LibraryModel` only after the pointer is durably `created` (written beside, synced, renamed, folder synced; a failed folder sync retried), a failure before that closing it as `creation_failed` or `maintenance_failed`, and remove the marker only after it, a removal failure being retried at the next launch (R40); every retry, Try again included, starts again from the lock and the facts (R36); dismissing the startup notice rewrites the pointer without it; until T031 passes
- [ ] T041 [US1] Add `init(library:)` to `apple/KoraKit/Sources/KoraKit/LibraryService.swift`, and `startup` with data-model.md `StartupState.phase` (including `failed(OpenFailure.phase, OpenFailure.category)`) and `StartupState.notices` to `apple/KoraKit/Sources/KoraKit/LibraryModel.swift`; the apps still start in memory in this PR
- [ ] T042 [US1] Wait for unlock in `apple/KoraKit/Sources/KoraKit/LibraryVault.swift`: on `not_available_now`, release the lock, show the platform's message (contracts/refusals.md § Waiting), and decide again when protected data becomes available or on Try again (Story 1 scenario 2)

### Tests for User Story 1 (PR 3)

- [ ] T043 [P] [US1] Write UI tests in `apple/KoraUITests/PersistenceTests.swift`, on the encrypted UI test fixture, launching with `--kora-ui-test-reset` only in setup: `testLibrarySurvivesRelaunch` (terminate, relaunch without reset and offline, compare shows and whatever spec 004's merged screens allow), `testRemovedShowStaysRemoved`, and `testLibraryLivesOnThisDevice` (FR-005 wording present; spec 004's "nothing is saved" text absent)

### Apps (PR 3, after #105)

- [ ] T044 [US1] Start both apps through `LibraryVault` in `apple/KoraKit/Sources/KoraKit/AppModel.swift`; remove the exported `Library.in_memory()`, `LibraryService`'s in-memory `init()` and `LibraryModel`'s in-memory convenience initializer; compile `Store::Memory` only with a new `memory-backend` feature in `crates/kora-ffi/Cargo.toml` that only `kora-ffi`'s tests enable; move `crates/kora-ffi/tests/library.rs` to the encrypted backend in temporary folders and keep only `a_fault_while_committing_closes_the_library` in `crates/kora-ffi/tests/memory_backend.rs`, behind `memory-backend` and `fault-injection`, through the Rust-only `Library::memory_with_ids`; run the tests contracts/library-boundary.md names for each Cargo run (R30); move `apple/KoraKit/Tests/KoraKitTests/LibraryServiceTests.swift` and the other `KoraKit` tests to an isolated encrypted fixture (temporary folder, the Keychain double); add failing-first cases and the rule that no normal dependency or `apple.py` variant enables `memory-backend` to `scripts/test_boundaries.py` and `scripts/check-boundaries.py`; confirm `cargo test --workspace --no-default-features --locked`, `cargo test --workspace --all-features --locked` and `python3 scripts/apple.py test` pass (FR-009, C2, R26)
- [ ] T045 [US1] Add `apple/Shared/StartupView.swift` for the startup states, and replace `apple/Shared/SavedNotice.swift` with `apple/Shared/LibraryLocationNotice.swift` on the Library screen (contracts/refusals.md § Notices); add the export sentence and its test only if spec 004 PR 3 has merged (FR-005, F10)
- [ ] T046 [US1] Make the Debug synthetic library of 200 shows and 50,000 episodes save through the encrypted store in the UI test fixture in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift`, for quickstart Manual 11 (SC-007)
- [ ] T047 [US1] Run quickstart Manual 1, 3, 4 and 5 on the simulator and the Mac, and Manual 2 on the maintainer's iPhone and Mac (both restarts, **device**), within quickstart § Evidence gates; record FR-003, FR-004, FR-005 and SC-001 in plan.md § Verification, Blocked items with their gate
- [ ] T048 [US1] Run quickstart Manual 11 on the maintainer's iPhone and Mac and record the medians in plan.md § Verification as the N-02 baseline, with no budget (SC-007)

**Checkpoint**: Story 1 passes: the library survives reopening on both apps.

---

## Phase 4: User Story 2 - An interruption never loses or replaces the library (Priority: P1)

**Goal**: Every change is complete or absent after an abrupt stop; unfinished
writes are repaired only with a confirmed key, with a notice; an interrupted first
creation never leaves two libraries.

**Independent Test**: `KAFKADE_TESTKIT_RUNS=128 cargo test -p kora-store --locked --lib shared_checks::changes`
on macOS and Linux: every run reopens with the state before or after, and the
qualifying stops total at least 1,000 on each.

### Tests for User Story 2 (PR 1)

- [ ] T049 [US2] Write `shared_checks::changes` in `crates/kora-store/src/tests/shared_checks.rs` (contracts/shared-checks.md § In Rust): one `Interruption` per change to an existing library (add a show, refresh, an import-sized batch, advance, seek, played, unplayed, queue insert, move, remove, remove a show), points `kora:before-commit` and `kora:after-commit`, ticks, a witness on `library.db`, the marker and key; the oracle requires opening (with or without `journal_repaired`) with exactly the state before or after, and fails on any refusal or missing library; each test prints `kora-shared-checks: <test> points=<n> runs=<n>` from its `Summary` (FR-006, F3, R33)
- [ ] T050 [P] [US2] Write `shared_checks::creation` in `crates/kora-store/src/tests/startup_checks.rs`: the first launch simulated in Rust and stopped at each boundary of contracts/shared-checks.md § First creation, stop by stop, in protocol order (both marker boundaries included), with `may_be_empty` before publication, asserting each stop's exact next step and final library and key-item counts; `scratch_is_discarded_before_retry`, with a real scratch database made with the same key beside the marker; `published_before_key_check_resumes`, with a real published database and no key check behind `creating` and the marker, resumed in `resume_creation` with the key check repaired before migration (R35); and `shared_checks::opening` (a journal to repair, points `kora:before-open`, `kora:after-open`) and stops while making the pointer durably `created`, before its rename and between the rename and the folder sync, which must resume by row 16 (Story 2 scenario 3; C1; R28, R32, R40)
- [ ] T051 [P] [US2] Write `journal_repaired_only_with_matching_key_check` (L12, L13, L14) and `key_check_repaired_after_the_runner` (L10: notice on `Ok(())`; on `Err`, `maintenance_failed` with no other write) `key_check_newer_during_repair` (L17: `maintenance_failed`, `NewerKora`, no migration or listener write, R41), and `migration_stop_after_key_check_repair` (a stop during migration after the repair reopens with the journal rolled back) in `crates/kora-store/src/tests/repair.rs` (FR-007, R34)
- [ ] T052 [P] [US2] Write `commit_is_all_or_nothing` and `full_disk_rolls_back_and_closes` (a page-limited library) in `crates/kora-store/src/tests/commit.rs`: the change is absent, the store reports `Unavailable`, and reopening opens (FR-006, Q8)

### Implementation for User Story 2 (PR 1)

- [ ] T053 [US2] Add the `cfg(test)` kora-owned points of contracts/shared-checks.md and a hook installing SQLite's progress handler on kora's connection in `crates/kora-store/src/store.rs`, and set data-model.md `OpenNotices.journal_repaired` only from `Opened.repaired`; until T049–T052 pass
- [ ] T054 [US2] Run the SC-002 command of contracts/shared-checks.md once on macOS and once on Linux; with `-- --show-output`, sum the printed `points` and `runs` of the qualifying tests (at least 1,000 each), note ordinary CI's measured stops and wall time, and record SC-002 in plan.md § Verification (F13, B5)

### Tests for User Story 2 (PR 2)

- [ ] T055 [P] [US2] Write `repairNoticeIsShown` and `startedAgainSurvivesAStop` in `apple/KoraKit/Tests/KoraKitTests/LibraryModelTests.swift`: each store notice shows once; the startup notice survives a stop before it is seen and goes only when dismissed (FR-007, F6)

### Implementation for User Story 2 (PR 2)

- [ ] T056 [US2] Show notices in `apple/Shared/NoticeBanner.swift` for data-model.md `OpenNotices.journal_repaired`, `OpenNotices.key_check_repaired` and `StartupNotice.started_again`, worded as contracts/refusals.md § Notices; notices never block use; until T055 passes

### Saving apps (PR 3)

- [ ] T057 [P] [US2] Write the ordered `InterruptionTests` in `apple/KoraUITests/InterruptionTests.swift`, skipped by the ordinary UI run: `testBaseline` (reset, add the fixture's show titled `KORA-UITEST-PAUSE`, quit), `testRefreshPausesInWrite` (launch with `--kora-ui-test-arm-pause`, refresh, wait for the Debug label driven by `ui_test_write_paused()`, terminate kora and wait for it to stop running), `testRecoverAfterPause` (relaunch without reset; require the `journal_repaired` notice and, show by show and episode by episode, exactly the state before the refresh), and the gated `testImportPausesInWrite` (its own trigger: importing the OPML fixture holding the show titled `KORA-UITEST-PAUSE`; the same notice and the state before), Blocked until spec 004 PR 3 merges (R27, R31, A1)
- [ ] T058 [US2] Implement the write rendezvous: `kora-store`'s `write-rendezvous` feature in `crates/kora-store/Cargo.toml` and `crates/kora-store/src/store.rs`, armed once by the fixture and firing once on the next commit writing a show titled `KORA-UITEST-PAUSE`, after finalizing its statements and calling rusqlite's `Connection::cache_flush()`, so the changed pages reach the database file and the journal must be rolled back at the next open (R39, R44); enabled only through `kora-ffi`'s `fault-injection` in `crates/kora-ffi/Cargo.toml`; the always-present export `ui_test_write_paused()` returning `Result<bool, KoraError>` in `crates/kora-ffi/src/launch.rs`; and its Swift caller, the arming launch argument and the Debug label in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift`, treating `Err` as not paused; per data-model.md `UI test fixture.rendezvous` (R27, R31)
- [ ] T059 [US2] Run the ordered sequence in `scripts/apple.py` (failing cases first in `scripts/test_apple.py`), with `-skip-testing:KoraUITests/InterruptionTests` in the ordinary UI run: `-only-testing` `testBaseline`; `testRefreshPausesInWrite`; record a hash of the fixture's `library.db` after `testBaseline`; after the pause require that kora's process has exited, that `library.db-journal` is non-empty, and that `library.db`'s hash differs from the baseline's, then scan (R44); `testRecoverAfterPause`; the import variant only once spec 004 PR 3 has merged (contracts/shared-checks.md § In the apps)
- [ ] T060 [US2] Run T057's sequence within `python3 scripts/apple.py test` and record FR-006 and FR-007 in plan.md § Verification

**Checkpoint**: Story 2 passes: no stop loses, half-applies or replaces the library.

---

## Phase 5: User Story 3 - A library that can't be opened is reported, never replaced (Priority: P1)

**Goal**: Every refusal shows its own message with only the actions D3 allows, and
leaves files, pointer and key items byte for byte unchanged, with the one stated
rollback exception.

**Independent Test**: `cargo test -p kora-store --locked --lib refusal_table`,
`cargo test -p kora-store --locked --test launch` and `LibraryVaultTests`: each
refusal's category, and byte-for-byte comparisons of folder, pointer and key item.

### Tests for User Story 3 (PR 1)

- [ ] T061 [P] [US3] Write `refusal_table` and `refused_after_rollback` in `crates/kora-store/src/tests/refusals.rs`: each refusing row of the vault format's local library table built from made-up data (L4–L9, L12, L14–L16 on files; L1–L3, L19, L20 through the mapping), checking its category and a byte-for-byte unchanged folder; and a newer or foreign library with a hot journal refused only after the rollback and `incoming_wal_vault_is_refused_unchanged` (a WAL-mode library kora didn't make: refused; no sidecar at any `cfg(test)` checkpoint between classify steps; final bytes identical; files inside one kafkade-store call recorded as unverified in P14, and a byte change recorded as FR-008's exception, R38), `newer_key_check_is_refused` (L11: `NewerKora`, byte-identical, R34), and `blank_library_hot_journal` (a blank library with a matching key check and a hot journal from an interrupted first migration: resumed in `resume_creation`; refused `IncompleteLibrary` after the rollback in `ordinary`, with `rolled_back` set, R42) (FR-008, SC-003, P9)
- [ ] T062 [P] [US3] Write `failure_phases` in `crates/kora-store/src/tests/phases.rs`: one case per data-model.md `OpenFailure.phase`, comparing the folder before and after: `refused` changes nothing; `creation_failed` leaves what contracts/refusals.md § When creating fails lists for the failing step, constructed as each post-failure state (before publication; after publication without a key check, with a `.kchk.tmp-` leftover, and complete but unmigrated) and checked against the next launch's step; a failed key-check repair leaving the old, the new or a leftover key check, each re-read by the next launch; and a failure after each step's cleanup with recognized leftovers already present, removed in part or whole (R36, R43); `maintenance_failed` leaves only what contracts/refusals.md § After maintenance began lists (R29)
- [ ] T063 [P] [US3] Add the refusal rows of contracts/launch.md § Decisions (1–3, 5–10, 12–14, 17, 18, 21–23), `fail_closed` (a missing pointer beside a surviving library folder; a missing database with surviving sidecars; unknown files) `restored_creating` (a `creating` pointer without the marker, with and without a key item; scratch without a key item), `kchk_leftover` (a `library.db.kchk.tmp-` file named as kafkade-store names it, beside a library and without one), `incomplete_library` (a blank, unmigrated database behind a `created` pointer: `IncompleteLibrary`), row 16a, and `newer_library_is_refused` (runner `Ahead`; a newer pointer) to `crates/kora-store/tests/launch.rs`, each writing nothing (FR-009, FR-010, D1)
- [ ] T064 [P] [US3] Write `second_process_is_busy` in `crates/kora-store/tests/busy.rs`: a child process holds the library; opening gives `Busy`; neither damages it (L15); `cargo test -p kora-store --locked --test busy` must report at least one test run
- [ ] T065 [P] [US3] Write `maintenance_faults` in `crates/kora-store/src/tests/maintenance.rs`: a test migration set whose second step fails, a key-check repair that fails, and a fault in the folded-title fill; each closes the store and leaves only the changes contracts/refusals.md § After maintenance began lists (R21)

### Implementation for User Story 3 (PR 1)

- [ ] T066 [US3] Complete the mapping to data-model.md `Refusal.category` in `crates/kora-store/src/lib.rs`: runner `Ahead` and a newer pointer to `NewerKora`; `AnotherSet`, `UnmarkedNotEmpty` and `UnmarkedNumbered` to `NotKoraLibrary`; `SQLITE_BUSY` from the runner to `Busy`; `KeyCheckNewer` from a repair to `maintenance_failed` with `NewerKora`, and `KeyCheckFine` to continuing as a matching key check (R41); until T061 and T064 pass
- [ ] T067 [US3] Confirm `plan_launch`'s refusal rows in `crates/kora-store/src/launch.rs` write nothing and refuse unlisted combinations as `Failed`, until T063 passes

### Tests for User Story 3 (PR 2)

- [ ] T068 [P] [US3] Write `RefusalMessagesTests` in `apple/KoraKit/Tests/KoraKitTests/RefusalMessagesTests.swift` (`everyRefusalHasItsOwnMessage`; `refusalOffersOnlyTryAgainAndHelp` with Get help always and Try again only per contracts/refusals.md; Get help copy claims nothing unverified), and in `LibraryVaultTests.swift` that each refusal leaves the Keychain double, folder and pointer byte for byte unchanged, that a save returning `alreadyExists` is `KeyExists`, `busyIsRetriedOnce`, `rolledBackRefusalSaysSo` (a refusal with `rolled_back` replaces "nothing was changed" with the rollback sentence, R42), and `failurePhases` (each phase's message framing, and its state before and after with the Keychain double and folder) (R29)

### Implementation for User Story 3 (PR 2)

- [ ] T069 [US3] Retry `Busy` once after one second in `apple/KoraKit/Sources/KoraKit/LibraryVault.swift` before showing it (contracts/launch.md § Busy)
- [ ] T070 [US3] Write every refusal message in `apple/KoraKit/Sources/KoraKit/LibraryMessages.swift` from contracts/refusals.md, one per data-model.md `Refusal.category`, framed by data-model.md `OpenFailure.phase`, with the rollback sentence when data-model.md `OpenFailure.rolled_back` is set, as contracts/refusals.md § Rules says, with the actions the table gives, owned by Swift, with no path, key, id or content; until T068 passes
- [ ] T071 [US3] Add `apple/Shared/RefusalView.swift`, showing only the category's allowed actions, and `apple/Shared/GetHelpView.swift` with contracts/refusals.md § Get help's copy and a link to `https://kora.kafkade.com`; no request unless the listener follows it (Q5, D3 A, B3)

### Saving apps (PR 3)

- [ ] T072 [P] [US3] Write `testRefusalShowsItsActions` in `apple/KoraUITests/RefusalTests.swift`: the UI test fixture's key item removed (fixture namespace only), relaunch without reset, `KeyMissing` with Get help only, folder unchanged (contracts/launch.md row 12)
- [ ] T073 [US3] Run quickstart Manual 6 on the maintainer's iPhone (**device**) and record FR-008, FR-009, FR-010 and SC-003 in plan.md § Verification with T061–T072's results

**Checkpoint**: Story 3 passes: every refusal is reported in plain words and changes nothing.

---

## Phase 6: User Story 4 - Nothing readable on the device or in the system's copies (Priority: P1)

**Goal**: No content marker or key in kora's files, temporary folders or journals,
before or after interruptions, and no content in any diagnostic; the folder is
protected and excluded from backups at every launch; the iPhone app switcher
shows a cover.

**Independent Test**: `cargo test -p kora-store --locked --lib c1_` and `c2_`;
`python3 scripts/apple.py test`'s `kafkade-scan`; quickstart Manual 7 and 9.

### Tests for User Story 4 (PR 1)

- [ ] T074 [US4] Write `c1_scripted_session_leaves_nothing_readable` and `c2_no_key_in_files_or_text` in `crates/kora-store/src/tests/scans.rs` with contracts/shared-checks.md § Made-up data: the key as the only scan secret, nothing excluded, the pointer and folder names checked exactly, and `secrecy::check` over every `Refusal`, `StoreError` and `Debug` text `kora-store` produces with the key, id, content markers and path (FR-011, FR-012, SC-004, F4, E3)
- [ ] T075 [P] [US4] Write `temporary_storage_stays_in_memory` and, on macOS, `provider_is_commoncrypto` in `crates/kora-store/src/tests/engine.rs` (FR-016, FR-001)

### Tests for User Story 4 (PR 2)

- [ ] T076 [P] [US4] Write `errors_carry_no_text` in `crates/kora-ffi/tests/diagnostics.rs` over every `KoraError` and `OpenFailure`, `Debug` and `Display`, with the key, id, content markers and path (FR-012, E3)
- [ ] T077 [P] [US4] Write `FolderProtectionTests` in `apple/KoraKit/Tests/KoraKitTests/FolderProtectionTests.swift` (an empty or rootless inspection is `unreadable`; `partialApplyFails`: a fake failing part way through `apply` gives `NotProtected` with only the listed changes; `apply` isn't called when `check` says `held`; any entry not excluded is `not_held`; on the Mac a missing class passes but missing exclusion fails; the Simulator's unreported class is recorded apart) and `itemIsDeviceOnlyAfterFirstUnlock` in `apple/KoraKit/Tests/KoraKitTests/LibraryItemsTests.swift` (FR-013, FR-014, C3)
- [ ] T078 [P] [US4] Write `messagesCarryNoContent` in `apple/KoraKit/Tests/KoraKitTests/DiagnosticsTests.swift` over every refusal and notice message, `LibraryFailure` description and mirror, with the same sentinels (FR-012, E3)
- [ ] T079 [P] [US4] Write `testAppSwitcherShowsCover` in `apple/KoraUITests/CoverTests.swift`: the root, each sheet (refresh failures, add a show) and the remove alert, inactive, show only the cover (FR-015, C6)

### Implementation for User Story 4 (PR 2)

- [ ] T080 [US4] Implement `FolderProtection` in `apple/KoraKit/Sources/KoraKit/FolderProtection.swift` over `FileProtector`: read-only `check` and `apply` with the rules of data-model.md `Library folder.protection` and `Library folder.excluded_from_backup`, giving data-model.md `LaunchFacts.protection`; `apply` only on create steps, or after maintenance when `check` isn't `held`; until T077 passes
- [ ] T081 [US4] Add `apple/Shared/KoraCover.swift` and `apple/Shared/KoraSheet.swift`; apply `coverWhenInactive { KoraCover() }` on the iPhone root in `apple/Kora/KoraApp.swift` and through `KoraSheet` to the sheets in `apple/Shared/LibraryView.swift`; dismiss alerts that name library content when the scene stops being active; add a source check (failing case first in `scripts/test_apple.py`) rejecting raw `.sheet(` and `.fullScreenCover(` in `apple/Shared` outside `KoraSheet`; until T079 passes
- [ ] T082 [US4] Implement the Debug UI test fixture in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift` from data-model.md `UI test fixture.folder`, `UI test fixture.service` and `UI test fixture.reset` (Q6): a made-up id and key, reset only with `--kora-ui-test-reset` after checking the namespace, a key-item removal and a protection read-back for the manual checks; write the key to `apple/KoraUITests/secrets.txt` and markers to `apple/KoraUITests/sentinels.txt`
- [ ] T083 [US4] In `scripts/apple.py` and `scripts/test_apple.py`, install `kafkade-scan` from the `v0.2.2` tag with `cargo install --locked` and run it after the UI tests over the simulator container with `sentinels.txt` and `secrets.txt`, keeping `trust_scan.py`; in this PR it is plumbing over an in-memory session (F8)
- [ ] T084 [US4] Extend `scripts/apple.py`'s Release check, failing cases and positive fixtures first in `scripts/test_apple.py` (a forbidden feature, crate, link input and symbol each): for each Apple target and variant, resolved features (`cargo tree -e features`) show no `bundled-sqlcipher-vendored-openssl` or `memory-backend` (and, in Release, no `write-rendezvous`), and no `openssl-sys`, `openssl-src` or `kafkade-testkit`; native link inputs from `cargo build --message-format=json` (build-script `linked_libs`) name the `Security` framework and no `ssl` or `crypto`; `apple/KoraKit/Package.swift` gives `KafkadeTestSupport` and `KoraKitProbe` to no app; both final apps lack OpenSSL, `KeychainDouble`, `kafkade_testkit`, the rendezvous code (Release) and the UI test fixture's markers; Debug presence controls only for the deliberate Debug hooks (F11)
- [ ] T085 [US4] Review `crates/kora-store/src`, `crates/kora-ffi/src` and `apple/KoraKit/Sources/KoraKit` for logs, raw upstream or Foundation errors kept or passed on, and key bytes or content in text; record FR-012 in plan.md § Verification with T074, T076 and T078's results

### Saving apps (PR 3)

- [ ] T086 [US4] Add the exported in-memory constructor (`inMemory`), `MemoryStore` symbols and the `memory-backend` feature in linked inputs to the checks of both final apps, Debug and Release, and of linked inputs, in `scripts/apple.py` and `scripts/test_apple.py` (FR-009, C2)
- [ ] T087 [US4] Make `scripts/apple.py` accept the container scan only after finding a non-empty `library.db` in the fixture's folder, as the sequence of T057 needs; record FR-011 and SC-004 in plan.md § Verification (F8)
- [ ] T088 [US4] Run quickstart Manual 7 and 9 on the maintainer's iPhone (**device**), the Simulator (recorded apart) and the Mac; record FR-013, FR-014, FR-015 and SC-005, with the signed Mac Keychain path Blocked until the team ID exists (Q4) and Manual 8 Blocked until #79
- [ ] T089 [US4] Run quickstart Manual 10 with real backups (a new iPhone restored from a backup; the same iPhone restored from its own encrypted computer backup), recorded apart from the Debug simulation (B4)

**Checkpoint**: Story 4 passes: nothing readable, protected and excluded, covered on iPhone.

---

## Phase 7: Polish and cross-cutting (PR 3)

**Purpose**: The gate, the frozen format, documents and the pilot gate.

- [ ] T090 Confirm #105 is closed with its ADR accepted before PR 3 merges and record FR-017's merge record in plan.md § Verification; if #105 changes identity or matching, stop and propose a plan revision for migration step 1 instead of changing it silently
- [ ] T091 Freeze migration step 1: add `released_steps_never_change` with `MigrationSet::fingerprints` in `crates/kora-store/tests/schema.rs` (research R4)
- [ ] T092 [P] Update `docs/trust/threat-model.md`: the library folder is excluded from device backups and the pointer, correlatable but non-secret metadata, isn't; the launch lock; rollback journal, not WAL; temporary storage in memory through kafkade-store; the P9 rollback exception; saving builds hold the maintainer's own test data until kafkade-core's Phase 4 (Q3)
- [ ] T093 [P] Update `AGENTS.md`, `PRODUCT.md` and `docs/release-alpha.md` to say the library is saved encrypted on the device, `kora-store` is active, and sync, backups and deletion are still planned (plan policy change 6)
- [ ] T094 [P] Update `crates/kora-library/README.md` (the `conformance` module) and `crates/kora-store/README.md` with what shipped
- [ ] T095 Record merge, evidence and distribution apart in PR 3's description checklist and `CHANGELOG.md`'s Unreleased note: merged after #105; evidence items Pass or Blocked; no distribution, and saving builds only on the maintainer's devices with the maintainer's own test data until kafkade-core's Phase 4, confirmed by the maintainer (B1)
- [ ] T096 Update `specs/006-encrypted-library-storage/pilot-report.md` with every case found while implementing, give it with the evidence runs to the maintainer to post on kafkade-core#25, and record FR-018; SC-006 stays Pending until kafkade-core records kora as passing (FR-018, SC-006, F13)
- [ ] T097 Run every check in AGENTS.md § Changes and checks and quickstart.md § Automated checks, and record FR-001 and FR-016 in plan.md § Verification

---

## Dependencies & Execution Order

### Phase Dependencies

- **T001 (PR 0)**: blocks everything.
- **Setup (Phase 1)**: T002 before T003–T009; T004 before T005.
- **Foundational (Phase 2)**: depends on Setup; blocks every story.
- **PR 1** (all Rust): Phase 2, then US1 T023–T029, US2 T049–T054, US3
  T061–T067, US4 T074–T075, in any order across stories; T050 needs T029.
- **PR 2**: needs PR 1 merged. T033–T034 before every Swift task; T039 before
  T040; T080 before T040's protection facts; T070 before T071.
- **PR 3**: needs PR 2 merged and #105 closed (T090). T044 before T043, T057,
  T072 and T086; T058 (rendezvous) and T082 (fixture) before T059 (the
  host-controlled sequence), which T087's scan rule serves.

### User Story Dependencies

- **US1**: none besides the foundation. It is the MVP.
- **US2**: the store (Phase 2); T050 needs US1's `plan_launch` (T029).
- **US3**: US1's launch decisions (T029) and, in PR 2, `LibraryVault` (T040).
- **US4**: `LibraryVault` (T040) for protection; T057 (US2) for the app scan.

### Within Each User Story

- Tests first, and see them fail.
- Rust before the boundary, the boundary before KoraKit, KoraKit before the apps.
- PR 3 tasks wait for #105.

### Parallel Opportunities

- Setup: T003, T006, T008 and T009 after T002.
- Foundational tests T010–T013 together; T015 beside T014.
- US1: T023–T027 (PR 1) and T030–T032 (PR 2) together.
- US2: T050–T052; US3: T061–T064; US4: T076–T079.
- Rust tasks of US2, US3 and US4 can proceed beside US1's.

---

## Parallel Example: User Story 1

```bash
Task: "Write reopening_keeps_everything in crates/kora-store/tests/reopen.rs"
Task: "Run spec 004's generated sequences over EncryptedStore in crates/kora-store/tests/sequences.rs"
Task: "Write pointer tests in crates/kora-store/tests/pointer.rs"
Task: "Write concurrent_first_launch in crates/kora-store/src/tests/first_launch.rs"
```

## Parallel Example: User Story 4

```bash
Task: "Write errors_carry_no_text in crates/kora-ffi/tests/diagnostics.rs"
Task: "Write FolderProtectionTests in apple/KoraKit/Tests/KoraKitTests/FolderProtectionTests.swift"
Task: "Write messagesCarryNoContent in apple/KoraKit/Tests/KoraKitTests/DiagnosticsTests.swift"
```

---

## Implementation Strategy

### MVP First (User Story 1)

1. T001, then Setup and Foundational.
2. US1's Rust tasks: a library is found, created once and reopens intact.
3. **Stop and validate** with `cargo test -p kora-store --locked`.
4. US1's boundary and KoraKit tasks (PR 2); the apps don't save until PR 3.

### Incremental Delivery

1. PR 1: the foundation plus every story's Rust tasks.
2. PR 2: the boundary, KoraKit, messages, cover, Release checks and scan plumbing.
3. PR 3, after #105: the apps save; device evidence; documents; pilot gate.

---

## Notes

- [P] tasks touch different files and depend on no unfinished task.
- Device-only checks (quickstart Manual 2, 6, 7, 9, 10, 11), the signed Mac
  Keychain path (Q4) and evidence behind other work (quickstart § Evidence
  gates) are recorded as Blocked until done, never as passed.
- No task commits; each phase ends staged with a proposed commit.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.

## Phase N+1: Verification and documentation

- [ ] TV01 Audit the plan's Verification table: every row filled by its owner in § Evidence owners, with command, result and evidence; every Blocked entry names its gate; fill nothing itself
- [ ] TV02 Update directly related documentation and the changelog's Unreleased section
- [ ] TV03 Update the release contract or issue checklists only as far as the evidence supports
