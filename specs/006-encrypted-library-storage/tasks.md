---

description: "Tasks for spec 006: encrypted library storage on kafkade-core"
---

# Tasks: Encrypted library storage on kafkade-core

**Input**: Design documents from `specs/006-encrypted-library-storage/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-29 with Q1–Q8; Revision 2
accepted 2026-12-29 with Q9 B), [spec.md](spec.md) (accepted 2026-12-29, D1–D4 as
option A; revised with Revision 2), [ADR-018](../../docs/adr/018-encrypted-library-store.md)
(Proposed), [research.md](research.md) (R45–R53 for kafkade-core v0.3.0),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md)

**Generated**: 2026-12-29 by `/speckit-tasks`, from scratch, for Revision 2:
kafkade-core `v0.3.0`; the library's folder as the record of an unfinished
creation (Q9 B); one-call `create` with kora's migration set; launch tables A
(no key) and B (`kafkade_store::inspect`).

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
| 1 | T002–T030; T050–T055; T062–T068; T075–T076 | Rust checks pass on Linux and macOS, and the SC-002 command totals at least 1,000 qualifying stops on each. No `kora-ffi` or app change |
| 2 | T031–T043; T056–T057; T069–T072; T077–T086 | `python3 scripts/apple.py test` passes; `KoraKit`'s launch and refusal tests pass; no app saves yet |
| 3 | T044–T049; T058–T061; T073–T074; T087–T101 | **Merge** only after #105 closes with its ADR accepted (FR-017, Q2). **Evidence** recorded Pass or Blocked with its gate. **Distribution**: none; saving builds only on the maintainer's devices with the maintainer's own test data until kafkade-core's Phase 4 (Q3) |

## Evidence owners

Each Verification row in plan.md has one task that records it; T099 only audits
that every row is filled.

| Rows | Owner |
| --- | --- |
| FR-001, FR-016 | T098 |
| FR-002 | T022 |
| FR-003, FR-004, FR-005, SC-001 | T048 |
| FR-006, FR-007 | T061 |
| FR-008, FR-009, FR-010, SC-003 | T074 |
| FR-011, SC-004 | T088 |
| FR-012 | T086 |
| FR-013, FR-014, FR-015, SC-005 | T089 |
| FR-017 | T091 |
| FR-018, SC-006 | T097 |
| SC-002 | T055 |
| SC-007 | T049 |

## Path Conventions

Rust in `crates/`, Swift in `apple/`, checks in `scripts/`. Paths follow
[plan.md](plan.md) § Source Code. `kora-store`'s test-only code lives in the
`cfg(test)` folder `crates/kora-store/src/tests/`, the only place in its sources
allowed file access. New Swift files under `apple/Shared/`, `apple/KoraKit/` and
`apple/KoraUITests/` are picked up by `apple/project.yml`'s source globs; confirm
with `python3 scripts/apple.py build`. All test data is made up. Names of
interface values follow [contracts/library-boundary.md](contracts/library-boundary.md);
launch rows are those of [contracts/launch.md](contracts/launch.md) (table A rows
A1–A22, table B rows B1–B16). kora never spells kafkade-store's file or leftover
names: code and tests get them from `LibraryPaths` and `Leftover` (research R50).

---

## Phase 1: Setup

**Purpose**: The branch's prerequisites, the new crate, kafkade-core `v0.3.0` by
tag, and the guard that admits them (plan policy changes 1, 2 and 5).

- [X] T001 (PR 0, maintainer) Merge `main` with #121 into `006-encrypted-library-storage`, keeping both the ADR-017 and ADR-018 rows in `docs/adr/README.md`; confirm `crates/kora-library/src/store.rs` and `crates/kora-ffi/src/library.rs` exist and `cargo test --workspace --all-features --locked` passes
- [X] T002 Add `[workspace.dependencies]` for `kafkade-crypt`, `kafkade-store` and `kafkade-testkit` (`git = "https://github.com/kafkade/kafkade-core"`, `tag = "v0.3.0"`, `version = "0.3.0"`) and `crates/kora-store` to `members` in `Cargo.toml`; create `crates/kora-store/Cargo.toml` (`publish = false`, edition 2024, AGPL-3.0-only; dependencies `kafkade-crypt`, `kafkade-store` with `sqlcipher`, `kora-feed`, `kora-library`, `rusqlite` 0.44 with `bundled-sqlcipher`; dev-dependencies `kafkade-testkit`, `kora-library` with `conformance`, `rusqlite` with `hooks`) and `crates/kora-store/src/lib.rs` declaring the modules of plan.md § Source Code (`schema`, `store`, `codec`, `inspection`, `launch`, `pointer`, `keys`, `cfg(test)` `tests`); refresh `Cargo.lock` (research R1, R3, R45) (verified: `cargo build --workspace --all-features --locked` passed; `Cargo.lock` has kafkade-* 0.3.0 from `v0.3.0` at `b8be654`)
- [X] T003 [P] Write `crates/kora-store/README.md`: what the crate owns (the encrypted store, launch tables A and B, the pointer), that every file operation is kafkade-store's (`inspect`, `create`, `open`), that names come only from `LibraryPaths`, the provider by target, and links to ADR-018, the vault format and the contracts (done: `crates/kora-store/README.md`; markdownlint passed)
- [X] T004 Write failing cases in `scripts/test_boundaries.py` for: `kora-store` as a fifth active package with exactly T002's direct dependencies; `std::fs`, `std::net`, `std::process` or a network crate in `crates/kora-store/src` rejected except under `src/tests/`; `kafkade-testkit` and `kora-library`'s `conformance` feature rejected outside dev-dependencies; `temp_store` in `crates/kora-store/src` outside `src/tests/` rejected (FR-016); `kora-store`'s `write-rendezvous` feature rejected unless enabled only by `kora-ffi`'s `fault-injection`; `kora-library`'s dev-dependency on itself with `conformance` allowed (research R37) (verified: the new cases failed against the old guard, 48 failures)
- [X] T005 Update `scripts/check-boundaries.py` (`ALLOWED`, `NO_IO_SOURCES` with the `src/tests` exclusion, the dev-only rules, the `temp_store` rule and the `write-rendezvous` rule) until T004 passes; run `python3 scripts/check-boundaries.py` and `python3 -m unittest discover -s scripts` (verified: `python3 scripts/check-boundaries.py` and `python3 -m unittest discover -s scripts` passed, 45 tests)
- [X] T006 [P] Update `deny.toml`'s comments: the kafkade-core Git source is used and its version check covers kora (Q7); `sqlcipher-src` and `foldhash` also serve `kora-store`. Run `cargo deny check` and record any licence the kafkade crates add (research R2, R3) (verified: `cargo deny check` passed; kafkade-crypt and kafkade-store are AGPL-3.0-only, already allowed; their new dependencies add no licence outside the allow-list)
- [X] T007 Move the store conformance suite (seven guarantee functions, macro, helpers) and the generated sequences' generator and model from `crates/kora-library/tests/` into a public module behind an opt-in `conformance` feature, in `crates/kora-library/Cargo.toml` and `crates/kora-library/src/conformance.rs`, unchanged; `crates/kora-library/tests/store_conformance.rs` and `crates/kora-library/tests/sequences.rs` invoke it, with the same tests and results as before. `kora-library` enables `conformance` for its own integration tests through a dev-dependency on itself (`kora-library = { path = ".", features = ["conformance"] }`), so `cargo test -p kora-library --no-default-features --locked` and `--all-features` each list the same tests before and after the move, compared and recorded; if Cargo or the guard can't take the self dev-dependency, stop and propose research R37's fallback as a plan revision (research R1, R37) (verified: the self dev-dependency works; `cargo test -p kora-library --no-default-features --locked` and `--all-features` list the same 44 tests per target before and after, with the same results; the runner was made generic over the store, plan Revision 3 item 4)
- [X] T008 [P] Add spec 004's D1 A revision: a Revisions entry in `specs/004-podcast-library/plan.md` and a note in `specs/004-podcast-library/spec.md` pointing Story 7, FR-037–FR-041 and SC-009–SC-011 to spec 006 (FR-041 is spec 006's FR-017); a note in `specs/004-podcast-library/data-model.md` that the unsubscribe marker and operation log move to #83; and the handoff that whichever of spec 004 PR 3 and spec 006 PR 3 merges second adds the export sentence to the FR-005 notice (research R4, R19) (done: Revision 4 in spec 004's plan, notes in its spec and data model)
- [X] T009 [P] Create `specs/006-encrypted-library-storage/pilot-report.md` for kafkade-core#25 with entries P1–P15, each with what kora did instead and its status in v0.3.0 as research R53 gives it: P14 (read-only classification and public names) and P15 (resuming an interrupted creation) fixed; P4, P9 (a library needing journal repair is reported, not classified) and P10 (`CreateError` says what was left; `Migration` and the runner still carry SQLite's error) partly; P11 answered as a documented rule (apps serialize their launch), so kora keeps its own lock; P1–P3, P5–P8, P12 and P13 unchanged (FR-018) (done: `pilot-report.md`, P1–P15 plus P16–P19 found in PR 1)

**Checkpoint**: The workspace builds with an empty `kora-store` from kafkade-core
`v0.3.0`, the guard enforces its boundary, and the suite is reusable.

---

## Phase 2: Foundational (PR 1, blocks every story)

**Purpose**: The schema, keys, categories, table B over `inspect`, and
`EncryptedStore` creating, opening and committing with `MemoryStore`'s exact
semantics and passing spec 004's conformance suite.

### Tests first

- [X] T010 [P] Run the conformance suite over `EncryptedStore` in `crates/kora-store/src/tests/conformance.rs`: a new library made by `EncryptedStore::create` in a new temporary folder per test, and an arm that panics inside `commit` while the connection's mutex is held (contracts/storage.md § Conformance; FR-002) (verified: `cargo test -p kora-store --locked --lib conformance` 7 passed)
- [X] T011 [P] Write round-trip tests in `crates/kora-store/tests/round_trip.rs`: every address form (private with credentials, `http` recorded as insecure) through show, previous and episode addresses; every refresh code; chapters with and without `end_ms` and `url`; a counter, position or chapter start above `i64::MAX` is `Rejected` (verified: `--test round_trip` 4 passed)
- [X] T012 [P] Write `mixed_batch_matches_memory_store` (an `Unsubscribe` with its show's deletion and episode operations), `feed_key_reassignment_in_any_order` (an address moved between two shows, written in both orders) and `repeated_show_write_uses_the_last` (show A written twice, its first address claimed by show B) in `crates/kora-store/tests/parity.rs`, each comparing `EncryptedStore` with `MemoryStore` on the same batch (research R14, R25) (verified: `--test parity` 3 passed)
- [X] T013 [P] Write `fold_is_stable` in `crates/kora-store/tests/schema.rs`: fixed titles fold to recorded strings, so a change to `kora_library::search::fold` fails until a migration step clears the folded titles (research R4) (verified: `--test schema` passed)

### Implementation

- [X] T014 Write migration step 1, `initial_schema`, in `crates/kora-store/migrations/001_initial_schema.sql` and the set `kora-library` in `crates/kora-store/src/schema.rs` (created at `SET.last_step()`, research R47), with the tables, keys, checks and indexes of data-model.md `library.id`, `library.counter`; `show.id`, `show.title`, `show.folded_title`, `show.description`, `show.address`, `show.podcast_guid`, `show.refresh_state`, `show.refresh_reason`, `show.refresh_status`; data-model.md `show_address` (`show`, `position`, `address`) and `feed_key` (`key`, `show`); `episode.id`, `episode.show`, `episode.title`, `episode.folded_title`, `episode.published`, `episode.duration_secs`, `episode.audio`, `episode.publisher_id`, `episode.enclosure`, `episode.normalized_title`, `episode.published_day`, `episode.in_feed`, `episode.feed_order`; `chapter.episode`, `chapter.position`, `chapter.title`, `chapter.start_ms`, `chapter.end_ms`, `chapter.url`; data-model.md `listening` (`episode`, `seek_counter`, `seek_ms`, `furthest_counter`, `furthest_ms`, `played_counter`, `played`) and `queue_entry` (`episode`, `member_counter`, `member`, `index_counter`, `index_text`); no `PRAGMA` in the step (verified: the set creates libraries the conformance suite passes on)
- [X] T015 [P] Implement `crates/kora-store/src/keys.rs`: `AppId::new("kora")`; the provider by target (`CommonCrypto` on Apple, `OpenSsl` elsewhere); `new_library_id()` and `new_database_key()` from `kafkade_crypt`, their failures as `NoRandomness`; inbound key bytes wrapped in a zeroizing owner before the length check of data-model.md `Database key item.length`, wiped on every path including errors (research R17) (verified: `database_key` tested with 31 and 32 bytes in `c2_no_key_in_files_or_text`)
- [X] T016 Define data-model.md `Refusal.category` (every category in contracts/refusals.md, no data), `OpenNotices.journal_repaired`, `OpenNotices.key_check_repaired`, and data-model.md `OpenFailure.phase`, `OpenFailure.category` and `OpenFailure.rolled_back` in `crates/kora-store/src/lib.rs`, with the mapping from kafkade-store's exact v0.3.0 types: `OpenError` and `UnsafeEngine`; `CreateError` by variant; runner `StoreError` by variant, reading only the SQLite extended code of `StepFailed` and `Database` and dropping the error; any value of a `#[non_exhaustive]` type this build doesn't know is `Failed`; `Debug` and `Display` print the category only (research R17, R46) (verified: `refusal_table` mapping cases)
- [X] T017 [P] Implement the row codec in `crates/kora-store/src/codec.rs`: addresses as canonical text parsed back with `FeedAddress::parse` (data-model.md `show.address`, `episode.audio`, `episode.enclosure`, and `show_address.address`); data-model.md § Codes `refresh_state` and `refresh_reason` with `show.refresh_status`; chapters per data-model.md `chapter.title`, `chapter.start_ms`, `chapter.end_ms`, `chapter.url`; the `i64::MAX` bounds as `Rejected`; until T011 passes (verified: `--test round_trip`)
- [X] T018 Implement table B in `crates/kora-store/src/inspection.rs` as pure functions over `kafkade_store::Inspection`: `decide_create` (B1–B4) and `decide_open` (B1, B2, B5–B16), reading only the fields data-model.md "Inspection, as kora reads it" lists (`present.any_library_file()`, `present.log`, `present.log_index`, `database`, `header.journal`, `header.standing(&SET)`, `key_check`); standing `Complete` and `PartWay` accepted, `Newer` as `NewerKora`, `NotStarted`, `AnotherSet`, `UnmarkedNotEmpty` and `UnmarkedNumbered` as `NotKoraLibrary`, unknown values as `Failed`; key check `Some(Unsupported)` as `NewerKora` (B15); `NeedsRepair(RollbackJournal)` with `Some(Matches)` as "roll back" (B11); `NeedsRepair(LogIndex)` and any log or `WriteAhead` header as `NotKoraLibrary` (research R46, R51) (verified: `inspection_table`, `refused_after_rollback`)
- [X] T019 Implement `EncryptedStore::create(folder, key)` and `EncryptedStore::open(folder, key)` in `crates/kora-store/src/store.rs` as contracts/launch.md § Steps and contracts/storage.md. `create`: `kafkade_store::inspect`, `decide_create`, then `kafkade_store::create(path, key, app, provider, &SET, SET.last_step())` in one call; `NotCreated` and `Migration` give data-model.md `OpenFailure.phase` `creation_failed`; `PublishedWithoutKeyCheck` and `Published` run the open path on the library just put in place in the same call, a failure there being `creation_failed` (research R47). `open`, classify: `inspect` and `decide_open`, refusing with nothing written; for B11, `open` with `Repair::AllowIfKeyCheckMatches`, close, `inspect` again and decide B12–B16 with data-model.md `OpenFailure.rolled_back` set on any refusal, a second inspection that isn't `Readable` being `Failed`. Maintain, for B16: `open` with `Repair::Refuse` (any other result `maintenance_failed`, `Failed`); a matching key check before any other write, `repair_key_check` setting data-model.md `OpenNotices.key_check_repaired` on `Ok(())`, continuing on `KeyCheckFine`, closing as `maintenance_failed` with `NewerKora` on `KeyCheckNewer` and with its category on any other error (research R34, R41); foreign keys on and a 3-second busy timeout; migration of a `PartWay` library; filling missing data-model.md `show.folded_title` and `episode.folded_title` in one transaction; maintain failures leave only what contracts/refusals.md § After maintenance began lists. Every call runs only under the caller's lock (contracts/launch.md § The lock); `kora-store` itself opens no file (verified: `inspection_table`, `failure_phases_*`, `repair`, `maintenance_faults`)
- [X] T020 Implement the `LibraryStore` queries in `crates/kora-store/src/store.rs`: `shows()` with counts from data-model.md `queue_entry.member` and `listening.played`; `show_by_address` through data-model.md `feed_key.key`; `episodes` and `episode` with listening and queue rows (data-model.md `queue_entry.episode` rows exist as `MemoryStore`'s do); `queue()` by data-model.md `queue_entry.index_text` then episode; `search` over folded titles in the trait's order; `counter()` from data-model.md `library.counter` (verified: conformance, parity, reopen, sequences)
- [X] T021 Implement `commit` in `crates/kora-store/src/store.rs` as data-model.md § Commit steps 0–6: writes reduced to the last per id; `MemoryStore`'s checks (`Subscribe` needs its show after the batch, `Unsubscribe` needs nothing, episode operations need their episode); deletes; every written show's data-model.md `feed_key.show` rows removed before any is inserted, with data-model.md `show_address.position`; episodes with data-model.md `chapter.episode` and `chapter.position` replaced whole; changes applied with `change::apply` to episode rows only, every change setting data-model.md `library.counter`; constraint failures `Rejected` with the store open; other errors and panics close it (Q8); a `cfg(test)` fault for T010; until T010 and T012 pass (research R14, R25) (verified: conformance including `closed_failure`, parity)
- [X] T022 Run `cargo test -p kora-store --locked`, `cargo test -p kora-library --all-features --locked`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` and `cargo fmt --all -- --check` on macOS and in the Linux Validate job, and record FR-002 in plan.md § Verification (macOS: passed 2026-12-29, recorded in plan.md § Verification FR-002; Linux: passed in CI's Validate (ubuntu-24.04) job on `f474494`, run 52683631530, recorded there)
- [X] T023 Run `cargo deny check` and `cargo build --workspace --all-features --locked`; confirm `Cargo.lock`'s kafkade entries name the `v0.3.0` tag's commit (`b8be654`) at version `0.3.0`, and SQLCipher is 4.21.0 or later (research R45) (verified: `cargo deny check` and `cargo build --workspace --all-features --locked` passed; kafkade entries `git+https://github.com/kafkade/kafkade-core?tag=v0.3.0#b8be654…` at 0.3.0; `libsqlite3-sys` 0.41 uses `sqlcipher-src` 4.21.0)

**Checkpoint**: `EncryptedStore` creates in one call, classifies by inspection,
passes all seven guarantees and matches `MemoryStore`; stories can start.

---

## Phase 3: User Story 1 - The library is still there tomorrow (Priority: P1) 🎯 MVP

**Goal**: The library is found, created once, kept encrypted, and intact after
closing and reopening offline; no text says nothing is saved.

**Independent Test**: In Rust, change, close and reopen a library and compare every
value (`cargo test -p kora-store --locked --test reopen`) and run table A's
creating and opening rows (`--test launch`); in the apps, build a library, close
kora (and restart the device), reopen offline, and compare (quickstart Manual 1,
2, within its evidence gates).

### Tests for User Story 1 (PR 1)

- [X] T024 [P] [US1] Write `reopening_keeps_everything` in `crates/kora-store/tests/reopen.rs`: every kind of change including positions, then drop and reopen with the same key, and compare every show, episode, queue entry, listening state and the counter (FR-003, SC-001) (verified: `--test reopen` passed)
- [X] T025 [P] [US1] Run spec 004's generated sequences over `EncryptedStore` with 1,000 seeds in `crates/kora-store/tests/sequences.rs`, comparing after every action and after reopening (verified: `--test sequences` 1,000 seeds passed, about 25 s; reopened once per seed at its end)
- [X] T026 [P] [US1] Write pointer tests in `crates/kora-store/tests/pointer.rs`: exact format round trip with and without the notice line; every malformed form `unreadable`; a higher version `newer` (verified: `--test pointer` 4 passed)
- [X] T027 [P] [US1] Write table A's creating and opening rows (A4, A11, A15, A16, A18, A19, A21), folder names sorted only through `LibraryPaths` (library files, leftovers, other; names built with `LibraryPaths`, never spelled), and `plan_launch_is_deterministic` (same facts, same step; no id or key made) in `crates/kora-store/tests/launch.rs` (FR-004) (verified: `--test launch` passed)
- [X] T028 [P] [US1] Write `concurrent_first_launch` in `crates/kora-store/src/tests/first_launch.rs`: two child processes run the first-launch steps under a lock file as contracts/launch.md § The lock says, and one killed while holding it; exactly one library and one key result, and the lock is released on death (D2) (verified: `--lib concurrent_first_launch` passed)

### Rust (PR 1)

- [X] T029 [US1] Implement the pointer in `crates/kora-store/src/pointer.rs`: `read_pointer` and `pointer_bytes` for data-model.md `Library pointer.marker`, `Library pointer.version`, `Library pointer.library_id`, `Library pointer.state` and `Library pointer.notice`, giving data-model.md `PointerRead.kind`, `PointerRead.library_id` and `PointerRead.started_again`; until T026 passes (verified: `--test pointer`)
- [X] T030 [US1] Implement `plan_launch` in `crates/kora-store/src/launch.rs` as contracts/launch.md table A, rows A1–A22 in order (A22 refusing every unlisted combination as `Failed`), over data-model.md `LaunchFacts.pointer`, `LaunchFacts.libraries_entries`, `LaunchFacts.folder_entries`, `LaunchFacts.protection` and `LaunchFacts.key`, sorting names as data-model.md `Library folder.entries` says with `LibraryPaths::new(folder/library.db)` and `leftover(name)`, treating the folder's presence beside a `creating` pointer as data-model.md `Library folder.local_record` (Q9 B: A18, A19 continue; A20, A21 when it is absent), and returning data-model.md `LaunchStep.kind`, `LaunchStep.library_id`, `LaunchStep.make_key`, `LaunchStep.mark_created`, `LaunchStep.remove_empty_folder` and `LaunchStep.refusal`; until T027 and T028 pass (US3 adds the refusal rows' tests) (verified: `--test launch`, `concurrent_first_launch`; adds `LaunchStep.started_again`, plan Revision 3 item 2)

### Tests for User Story 1 (PR 2)

- [X] T031 [P] [US1] Write `kora-ffi` tests in `crates/kora-ffi/tests/launch.rs` and `crates/kora-ffi/tests/library.rs` for `read_pointer`, `pointer_bytes` and `plan_launch` (each returning `Result`), `new_library_id` (16 bytes), `new_database_key` (32 bytes), `Library.create(folder, key)`, `Library.open(folder, key)` and `Library.notices` over the encrypted backend, each `OpenFailure` phase, and a wrong-length key giving `KeyUnreadable`; `preview_allocates_nothing` and `missing_randomness_changes_nothing` move to the Rust-only `Library::open_with_ids`; the other existing tests keep the memory backend in this PR (verified: `cargo test -p kora-ffi --locked` and `--all-features`: `--test launch` 6 passed, `--test library` 16 passed, including `encrypted_library_keeps_its_shows`, `each_open_failure_phase` and `a_wrong_length_key_is_unreadable`)
- [X] T032 [P] [US1] Write `LibraryVaultTests` in `apple/KoraKit/Tests/KoraKitTests/LibraryVaultTests.swift` with the Keychain double, a `FolderProtection` fake and real SQLCipher in a temporary folder: `createsOnlyWhenNothingExists`; the first-launch order (lock, pointer `creating` made durable, folder made, protected and `libraries/` synced before the key item is saved, key item, `Library.create`, pointer durably `created`, hand-off); reopening; starting again with the notice; continuing an unfinished creation with its own key item only under FR-004's exception (A18), and with a new key (A19); a `creating` pointer with a key item but no folder refused (A20); waiting for unlock with each platform's text; and `finalizationFailureClosesBeforeHandOff` (making the pointer durably `created` failing before its rename, and after its rename but before its folder sync: the library is never handed to `LibraryModel`, and the next launch opens it by A16) (research R40, R49) (verified: `swift test` on the Mac, `LibraryVaultTests` 13 passed; `startsAgainWithTheNoticeUntilDismissed` holds `startedAgainSurvivesAStop`)
- [X] T033 [P] [US1] Write `LibraryLockTests` in `apple/KoraKit/Tests/KoraKitTests/LibraryLockTests.swift` and the test-only executable target `KoraKitProbe` (never a product) in `apple/KoraKit/Package.swift` and `apple/KoraKit/Sources/KoraKitProbe/main.swift`, with a file-backed test Keychain: two processes running the real `LibraryLock` and `LibraryVault` at first launch make one library and one key item; two "start again" launches make one new library; a second launch against an idle holder and against a holder in a write gets `Busy`; a holder killed while holding leaves the lock free (D2, research R24) (verified: `LibraryLockTests` 5 passed on the Mac, five runs in a row; the L28 case is reduced, plan Revision 4 item 2; the probe's file-backed Keychain, item 3)

### Boundary and KoraKit (PR 2)

- [X] T034 [US1] Replace `Library`'s concrete store with the `Store` enum (`Encrypted`, `Memory`) implementing `LibraryStore` by delegation in `crates/kora-ffi/src/library.rs`, moving `memory_store()` helpers to it; `in_memory()` keeps working in this PR (research R19) (verified: `cargo test -p kora-ffi --locked`; `MemoryStore` boxed in `Store::Memory` for clippy's `large_enum_variant`)
- [X] T035 [US1] Add `kora-store` to `crates/kora-ffi/Cargo.toml`; implement `Library.create(folder, key)`, `Library.open(folder, key)`, `Library.notices`, `OpenFailure` with its three phases (data-model.md `OpenFailure.phase`, `OpenFailure.category`, `OpenFailure.rolled_back`) and the Rust-only `Library::open_with_ids` in `crates/kora-ffi/src/library.rs`, and `read_pointer`, `pointer_bytes`, `plan_launch`, `new_library_id` and `new_database_key` with UniFFI records for data-model.md `PointerRead`, `LaunchFacts`, `LaunchStep`, `Refusal` and `OpenNotices` in `crates/kora-ffi/src/launch.rs`, every export returning `Result` as contracts/library-boundary.md requires; add `kora-store` to `kora-ffi`'s allow-list in `scripts/check-boundaries.py` with a failing-first regression case in `scripts/test_boundaries.py`, so `python3 scripts/check-boundaries.py` passes on this PR (research R26); until T031 passes (verified: kora-ffi tests; `python3 scripts/check-boundaries.py` passed; the new `missing kora-store` case and the fixture's `kora-store` dependency failed first, 10 failures; also exports `library_folder_name`, plan Revision 4 item 1)
- [X] T036 [US1] Regenerate the bindings with `python3 scripts/apple.py build`; extend the export check in `scripts/apple.py` and `scripts/test_apple.py` to the new functions and constructors (verified: `python3 scripts/apple.py build` generated the bindings; `test_launch_exports_must_throw` in `scripts/test_apple.py`)
- [X] T037 [US1] Add KafkadeKit to `apple/KoraKit/Package.swift` (`.package(url: "https://github.com/kafkade/kafkade-core", exact: "0.3.0")`; `KafkadeKeychain` and `KafkadeProtection` for `KoraKit`, `KafkadeTestSupport` for `KoraKitTests` only; `Security` and `CoreFoundation` in `linkerSettings`) and track `apple/KoraKit/Package.resolved` at `0.3.0` (done: `apple/KoraKit/Package.resolved` pins kafkade-core 0.3.0 at `b8be654`, the commit Cargo.lock names)
- [X] T038 [US1] Add `apple/Kora/Kora.entitlements` and `keychain-access-groups` in `apple/KoraMac/KoraMac.entitlements`, and the Info.plist key `KoraKeychainAccessGroup` for both apps in `apple/project.yml`, for data-model.md `Database key item.access_group`; confirm unsigned builds (`CODE_SIGNING_ALLOWED=NO`) still build and test. The signed Mac access-group check stays Blocked until the maintainer's team ID exists (Q4) (done: `apple/Config/Info.plist` through `INFOPLIST_FILE`, plan Revision 4 item 6; unsigned builds verified by `apple.py test`; the signed Mac path stays Blocked until the team ID, Q4)
- [X] T039 [US1] Implement `LibraryItems` in `apple/KoraKit/Sources/KoraKit/LibraryItems.swift` from data-model.md `Database key item.name`, `Database key item.service`, `Database key item.access_group`, `Database key item.availability`, `Database key item.face_id`, `Database key item.synchronizable` and `Database key item.replacing` (verified: `LibraryItemsTests`)
- [X] T040 [US1] Implement `LibraryLock` in `apple/KoraKit/Sources/KoraKit/LibraryLock.swift` from data-model.md `Library lock.path`, `Library lock.mode` and `Library lock.held_until`; until T033 passes (verified: `LibraryLockTests`, `busyIsRetriedOnce`)
- [X] T041 [US1] Implement `LibraryVault` in `apple/KoraKit/Sources/KoraKit/LibraryVault.swift` as contracts/launch.md: under `LibraryLock`, gather the facts in stages (pointer; then directory listings of `libraries/` and of data-model.md `Library folder.path`, opening no file; `FolderProtection.check`; the key item); follow each `LaunchStep`: create the folder, apply protection and sync `libraries/` before any key is saved (data-model.md `Library folder.local_record`); write the pointer by write-beside, sync, rename and folder sync, outside the excluded folder (data-model.md `Library pointer.backup`); remove only an empty old folder for `start_again`; keep no key `Data` beyond each call; report its own create steps' failures (pointer, folder, key save) as data-model.md `OpenFailure.phase` `creation_failed`; hand the library to `LibraryModel` only after the pointer is durably `created` (a failed folder sync retried; a failure before that closing it, research R40); every retry, Try again included, starts again from the lock and the facts; dismissing the startup notice rewrites the pointer without it; writes nothing inside the library's folder; until T032 passes (verified: `LibraryVaultTests`)
- [X] T042 [US1] Add `init(library:)` to `apple/KoraKit/Sources/KoraKit/LibraryService.swift`, and `startup` with data-model.md `StartupState.phase` (including `failed(OpenFailure.phase, OpenFailure.category)`) and `StartupState.notices` to `apple/KoraKit/Sources/KoraKit/LibraryModel.swift`; the apps still start in memory in this PR (verified: `LibraryModelStartupTests`; the apps still start in memory)
- [X] T043 [US1] Wait for unlock in `apple/KoraKit/Sources/KoraKit/LibraryVault.swift`: on `not_available_now` (A9), release the lock, show the platform's message (contracts/refusals.md § Waiting), and decide again when protected data becomes available or on Try again (Story 1 scenario 2) (verified: `waitsForUnlockAndReleasesTheLock`; on iPhone `LibraryModel` decides again on `protectedDataDidBecomeAvailableNotification`)

### Tests for User Story 1 (PR 3)

- [x] T044 [P] [US1] Write UI tests in `apple/KoraUITests/PersistenceTests.swift`, on the encrypted UI test fixture, launching with `--kora-ui-test-reset` only in setup: `testLibrarySurvivesRelaunch` (terminate, relaunch without reset and offline, compare shows and whatever spec 004's merged screens allow), `testRemovedShowStaysRemoved`, and `testLibraryLivesOnThisDevice` (FR-005 wording present; spec 004's "nothing is saved" text absent) (verified: `testLibrarySurvivesRelaunch`, `testRemovedShowStaysRemoved` and `testLibraryLivesOnThisDevice` pass in `python3 scripts/apple.py test`; the relaunch runs offline through the Debug-only `--kora-ui-test-offline`, plan Revision 6 item 3)

### Apps (PR 3, after #105)

- [x] T045 [US1] Start both apps through `LibraryVault` in `apple/KoraKit/Sources/KoraKit/AppModel.swift`; remove the exported `Library.in_memory()`, `LibraryService`'s in-memory `init()` and `LibraryModel`'s in-memory convenience initializer; compile `Store::Memory` only with a new `memory-backend` feature in `crates/kora-ffi/Cargo.toml` that only `kora-ffi`'s tests enable; move `crates/kora-ffi/tests/library.rs` to the encrypted backend in temporary folders and keep only `a_fault_while_committing_closes_the_library` in `crates/kora-ffi/tests/memory_backend.rs`, behind `memory-backend` and `fault-injection`, through the Rust-only `Library::memory_with_ids`; run the tests contracts/library-boundary.md names for each Cargo run (research R30); move `apple/KoraKit/Tests/KoraKitTests/LibraryServiceTests.swift` and the other `KoraKit` tests to an isolated encrypted fixture (temporary folder, the Keychain double); add failing-first cases and the rule that no normal dependency or `apple.py` variant enables `memory-backend` to `scripts/test_boundaries.py` and `scripts/check-boundaries.py`; confirm `cargo test --workspace --no-default-features --locked`, `cargo test --workspace --all-features --locked` and `python3 scripts/apple.py test` pass (FR-009, research R26) (verified: `Library.in_memory()`, `LibraryService.init()` and `LibraryModel`'s in-memory initializer are gone; `Store::Memory` and `Library::memory_with_ids` compile only with `memory-backend`; `tests/library.rs` runs its 19 tests over the encrypted store in both workspace runs and `tests/memory_backend.rs` only in the all-features run; KoraKit's tests use `TestLibrary`, encrypted libraries in temporary folders; `scripts/check-boundaries.py` rejects `memory-backend` from any dependency, other feature or `apple.py` variant (`test_memory_backend_only_in_ffi_tests`, `test_no_apple_build_enables_memory_backend`); both workspace runs and `python3 scripts/apple.py test` pass)
- [x] T046 [US1] Add `apple/Shared/StartupView.swift` for the startup states, and replace `apple/Shared/SavedNotice.swift` with `apple/Shared/LibraryLocationNotice.swift` on the Library screen (contracts/refusals.md § Notices); add the export sentence and its test only if spec 004 PR 3 has merged (FR-005, research R19) (verified: `StartupView.swift` holds `StartupGate`, around both apps' roots; `LibraryLocationNotice.swift` replaces `SavedNotice.swift`, with the export sentence as its link; spec 004's notice is gone from Add Show and the import summary, and `apple.py`'s source check rejects its text)
- [ ] T047 [US1] Make the Debug synthetic library of 200 shows and 50,000 episodes save through the encrypted store in the UI test fixture in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift`, for quickstart Manual 11 (SC-007) (Blocked: spec 004 PR 4 builds the large synthetic library, T100 there; plan Revision 6 item 8)
- [ ] T048 [US1] Run quickstart Manual 1, 3, 4 and 5 on the simulator and the Mac, and Manual 2 on the maintainer's iPhone and Mac (both restarts, **device**), within quickstart § Evidence gates; record FR-003, FR-004, FR-005 and SC-001 in plan.md § Verification, Blocked items with their gate (automated evidence for FR-003, FR-004, FR-005 and SC-001 recorded; Manual 1, 3, 4 and 5 (Simulator and Mac) and Manual 2 (devices) wait on the maintainer)
- [ ] T049 [US1] Run quickstart Manual 11 on the maintainer's iPhone and Mac and record the medians in plan.md § Verification as the N-02 baseline, with no budget (SC-007) (Blocked: T047, then the maintainer's devices)

**Checkpoint**: Story 1 passes: the library survives reopening on both apps.

---

## Phase 4: User Story 2 - An interruption never loses or replaces the library (Priority: P1)

**Goal**: Every change is complete or absent after an abrupt stop; unfinished
writes are repaired only with a confirmed key, with a notice; an interrupted first
creation never leaves two libraries and reuses its saved key only as FR-004 allows.

**Independent Test**: `KAFKADE_TESTKIT_RUNS=128 cargo test -p kora-store --locked --lib shared_checks::changes -- --show-output`
on macOS and Linux: every run reopens with the state before or after, and the
qualifying stops total at least 1,000 on each; `shared_checks::creation` gives
the exact next step and one library and key item at every stop.

### Tests for User Story 2 (PR 1)

- [X] T050 [US2] Write `shared_checks::changes` in `crates/kora-store/src/tests/shared_checks.rs` (contracts/shared-checks.md § In Rust): one `Interruption` per change to an existing library (add a show, refresh, an import-sized batch, advance, seek, played, unplayed, queue insert, move, remove, remove a show), points `kora:before-commit` and `kora:after-commit`, ticks, a witness on the database, the marker and key; the oracle requires opening (with or without `journal_repaired`) with exactly the state before or after, and fails on any refusal or missing library; each test prints `kora-shared-checks: <test> points=<n> runs=<n>` from its `Summary` (FR-006, research R15, R33) (verified: 11 tests passed, `points=4 runs=32` each by default; points named `kora.…`, plan Revision 3 item 1)
- [X] T051 [P] [US2] Write `shared_checks::creation` in `crates/kora-store/src/tests/startup_checks.rs`: the first launch simulated in Rust and stopped at each of the eight boundaries of contracts/shared-checks.md § First creation, stop by stop, in order (`kora:before-pointer`, `kora:pointer-creating`, `kora:folder-made`, `kora:key-saved`, a placed `Leftover::Creating` made and migrated by the store with the same key, a placed library without its key check, `kora:after-create`, `kora:pointer-created`), with `may_be_empty` until `create` puts the library in place, asserting each stop's next table A row and final library and key-item counts; `leftover_does_not_block_key_reuse` (A18 with the same key; `create` removes the leftover); stops while making the pointer durably `created`, before its rename and between the rename and the folder sync, which must reopen by A16; and `shared_checks::opening` (a journal to repair, points `kora:before-open`, `kora:after-open`) (Story 2 scenario 3; research R40, R47, R48) (verified: `--lib shared_checks::creation` and `shared_checks::opening`, 6 passed; the two placed states are their own tests)
- [X] T052 [P] [US2] Write `journal_repaired_only_with_matching_key_check` (L12, L13, L14; B10, B11), `key_check_repaired_after_classification` (L10: notice on `Ok(())`; on `Err`, `maintenance_failed` with no other write), `key_check_newer_during_repair` (L17: `maintenance_failed`, `NewerKora`, no migration or listener write, research R41) and `migration_stop_after_key_check_repair` (a test set's later step stopped after the repair reopens with the journal rolled back, research R34) in `crates/kora-store/src/tests/repair.rs` (FR-007) (verified: `--lib tests::repair` 4 passed)
- [X] T053 [P] [US2] Write `commit_is_all_or_nothing` and `full_disk_rolls_back_and_closes` (a page-limited library) in `crates/kora-store/src/tests/commit.rs`: the change is absent, the store reports `Unavailable`, and reopening opens (FR-006, Q8) (verified: `--lib tests::commit` 2 passed)

### Implementation for User Story 2 (PR 1)

- [X] T054 [US2] Add the `cfg(test)` kora-owned points of contracts/shared-checks.md and a hook installing SQLite's progress handler on kora's connection in `crates/kora-store/src/store.rs`, and set data-model.md `OpenNotices.journal_repaired` only from `Opened.repaired` after B11; until T050–T053 pass (verified: T050–T053 pass; the progress handler fires on every instruction, pilot report P17)
- [X] T055 [US2] Run the SC-002 command of contracts/shared-checks.md once on macOS and once on Linux; with `-- --show-output`, sum the printed `points` and `runs` of the qualifying tests (at least 1,000 each), note ordinary CI's measured stops and wall time, and record SC-002 in plan.md § Verification (macOS: 1,452 stops, 2026-12-29; Linux: 1,452 stops, 2026-12-30, Ubuntu 24.04 in a container on the Mac; both recorded in plan.md § Verification SC-002)

### Tests for User Story 2 (PR 2)

- [X] T056 [P] [US2] Write `repairNoticeIsShown` in `apple/KoraKit/Tests/KoraKitTests/LibraryModelTests.swift` (each store notice shows once) and `startedAgainSurvivesAStop` in `apple/KoraKit/Tests/KoraKitTests/LibraryVaultTests.swift` (the startup notice survives a stop before it is seen and goes only when dismissed) (FR-007) (verified: `LibraryModelStartupTests.repairNoticeIsShown` through a `LibraryOpening` stand-in, plan Revision 4 item 4; `startedAgainSurvivesAStop` in `startsAgainWithTheNoticeUntilDismissed`)

### Implementation for User Story 2 (PR 2)

- [X] T057 [US2] Show notices in `apple/Shared/NoticeBanner.swift` for data-model.md `OpenNotices.journal_repaired`, `OpenNotices.key_check_repaired` and `StartupNotice.started_again`, worded as contracts/refusals.md § Notices; notices never block use; until T056 passes (done: `apple/Shared/NoticeBanner.swift`, on Library and the Mac sidebar)

### Saving apps (PR 3)

- [x] T058 [P] [US2] Write the ordered `InterruptionTests` in `apple/KoraUITests/InterruptionTests.swift`, skipped by the ordinary UI run: `testBaseline` (reset, add the fixture's show titled `KORA-UITEST-PAUSE`, quit), `testRefreshPausesInWrite` (launch with `--kora-ui-test-arm-pause`, refresh, wait for the Debug label driven by `ui_test_write_paused()`, terminate kora and wait for it to stop running), `testRecoverAfterPause` (relaunch without reset; require the `journal_repaired` notice and, show by show and episode by episode, exactly the state before the refresh), and the gated `testImportPausesInWrite` (importing the OPML fixture holding the show titled `KORA-UITEST-PAUSE`; the same notice and the state before), Blocked until spec 004 PR 3 merges (research R27, R31) (verified: the six steps pass in `python3 scripts/apple.py test`; the import variant has its own baseline and recovery, plan Revision 6 item 2)
- [x] T059 [US2] Implement the write rendezvous per data-model.md `UI test fixture.rendezvous`: `kora-store`'s `write-rendezvous` feature in `crates/kora-store/Cargo.toml` and `crates/kora-store/src/store.rs`, enabled only through `kora-ffi`'s `fault-injection` in `crates/kora-ffi/Cargo.toml`; the always-present export `ui_test_write_paused()` returning `Result<bool, KoraError>` in `crates/kora-ffi/src/launch.rs`; and its Swift caller, the arming launch argument and the Debug label in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift`, treating `Err` as not paused (research R27, R31, R44) (verified: `kora-store`'s `write-rendezvous`, enabled only through `kora-ffi`'s `fault-injection`; `ui_test_write_paused()` exported in every build; the Swift poll and the Debug `writePaused` label; the armed `pause.xml` changes the show so a refresh writes it, plan Revision 6 item 1)
- [x] T060 [US2] Run the ordered sequence in `scripts/apple.py` (failing cases first in `scripts/test_apple.py`), with `-skip-testing:KoraUITests/InterruptionTests` in the ordinary UI run: `testBaseline`; record a hash of the fixture's database; `testRefreshPausesInWrite`; require that kora's process has exited, that the fixture's journal is non-empty and that the database's hash differs from the baseline's, then scan; `testRecoverAfterPause`; the import variant only once spec 004 PR 3 has merged (contracts/shared-checks.md § In the apps, research R44) (verified: `ui_test_command`, `INTERRUPTION_STEPS`, `fixture_database` and `interruption_problems` with their tests in `scripts/test_apple.py`; the ordinary UI run passes `-skip-testing:KoraUITests/InterruptionTests`)
- [x] T061 [US2] Run T058's sequence within `python3 scripts/apple.py test` and record FR-006 and FR-007 in plan.md § Verification (verified: FR-006 and FR-007 recorded Pass in plan.md § Verification)

**Checkpoint**: Story 2 passes: no stop loses, half-applies or replaces the library.

---

## Phase 5: User Story 3 - A library that can't be opened is reported, never replaced (Priority: P1)

**Goal**: Every refusal shows its own message with only the actions D3 allows, and
leaves files, pointer and key items byte for byte unchanged, with the one stated
rollback exception.

**Independent Test**: `cargo test -p kora-store --locked --lib refusal_table`,
`--lib inspection_table`, `--test launch` and `LibraryVaultTests`: each refusal's
category, and byte-for-byte comparisons of folder, pointer and key item.

### Tests for User Story 3 (PR 1)

- [X] T062 [P] [US3] Write `refusal_table`, `inspection_table`, `refused_after_rollback`, `not_started_hot_journal`, `incoming_wal_vault_is_refused_unchanged` and `newer_key_check_is_refused` in `crates/kora-store/src/tests/refusals.rs`, from real libraries made with made-up keys: each refusing row of the vault format's local library table (L4–L9, L12, L14–L16, L27 on files; L1–L3, L19, L20 through the mapping) and each row of contracts/launch.md table B, checking its category and a byte-for-byte unchanged folder; a newer or foreign library behind a hot journal refused only after the rollback with `rolled_back` set; an unmigrated (`NotStarted`) database with a matching key check behind a hot journal refused `NotKoraLibrary` after the rollback with `rolled_back` set; a write-ahead-log library, with and without its log and index and with a stray journal, refused `NotKoraLibrary` from its inspection with every file byte-identical (L21, L27); a newer key check refused `NewerKora`, byte-identical (L11, B15) (FR-008, FR-010, SC-003; research R46, R51) (verified: `--lib tests::refusals` 6 passed; B9 is unreachable behind B2)
- [X] T063 [P] [US3] Write `failure_phases` in `crates/kora-store/src/tests/phases.rs`: one case per data-model.md `OpenFailure.phase`, comparing the folder before and after: `refused` changes nothing; `creation_failed` for each `CreateError` variant (`NotCreated`, `Migration` with a failing test step, `PublishedWithoutKeyCheck`, `Published`) leaves only what contracts/refusals.md § When creating fails lists, and the next launch's table A step is checked from the disk (A18 reusing the key, or A16); a failed key-check repair leaving the old key check, the new one, or a `Leftover::WritingKeyCheck`, each re-read by the next launch; a failure after a step's cleanup with the store's leftovers already present, removed in part or whole; `maintenance_failed` leaves only what contracts/refusals.md § After maintenance began lists (research R29, R36, R47) (verified: `--lib failure_phases` 7 passed)
- [X] T064 [P] [US3] Add table A's refusal rows (A1–A3, A5–A10, A12–A14, A17, A20, A22), `fail_closed` (a missing pointer beside a surviving library folder; library files without a database; other names), `restored_creating` (a `creating` pointer with no folder, with and without a key item: A20, A21), `leftovers_never_decide` (the store's leftovers beside a library; alone behind `created`: A13; alone behind `creating`: A18, A19) and `newer_library_is_refused` (standing `Newer`; a newer pointer) to `crates/kora-store/tests/launch.rs`, each writing nothing (FR-009, FR-010) (verified: `--test launch` 8 passed)
- [X] T065 [P] [US3] Write `second_process_is_busy` in `crates/kora-store/tests/busy.rs`: a child process holds the library; inspecting and opening give `Busy`; neither damages it (L15, L28); `cargo test -p kora-store --locked --test busy` must report at least one test run (verified: `--test busy` ran 1 test, passed)
- [X] T066 [P] [US3] Write `maintenance_faults` in `crates/kora-store/src/tests/maintenance.rs`: a test migration set whose second step fails on a `PartWay` library, a key-check repair that fails, and a fault in the folded-title fill; each closes the store as `maintenance_failed` and leaves only the changes contracts/refusals.md § After maintenance began lists (verified: `--lib maintenance_faults` passed)

### Implementation for User Story 3 (PR 1)

- [X] T067 [US3] Complete the mapping to data-model.md `Refusal.category` in `crates/kora-store/src/lib.rs` and `crates/kora-store/src/inspection.rs`: every table B row's category; `CreateError::NotCreated(AlreadyExists)` and B4 to `AlreadyExists`; `SQLITE_BUSY` from the runner and `Busy` from `inspect` or `open` to `Busy`; `KeyCheckNewer` from a repair to `maintenance_failed` with `NewerKora`, and `KeyCheckFine` to continuing; until T062, T063 and T065 pass (verified: `refusal_table`, `inspection_table`, `failure_phases_*`, `--test busy`)
- [X] T068 [US3] Confirm `plan_launch`'s refusal rows in `crates/kora-store/src/launch.rs` write nothing and refuse unlisted combinations as `Failed` (A22), until T064 passes (verified: `plan_launch` is pure, so no row writes; A22 cases in `refusal_rows`)

### Tests for User Story 3 (PR 2)

- [X] T069 [P] [US3] Write `RefusalMessagesTests` in `apple/KoraKit/Tests/KoraKitTests/RefusalMessagesTests.swift` (`everyRefusalHasItsOwnMessage`; `refusalOffersOnlyTryAgainAndHelp` with Get help always and Try again only per contracts/refusals.md; Get help copy claims nothing unverified; `rolledBackRefusalSaysSo`: with `rolled_back` the rollback sentence replaces "nothing was changed"), and in `apple/KoraKit/Tests/KoraKitTests/LibraryVaultTests.swift` that each refusal leaves the Keychain double, folder and pointer byte for byte unchanged, that a save returning `alreadyExists` is `KeyExists`, `busyIsRetriedOnce`, and `failurePhases` (each phase's message framing, and its state before and after) (research R29, R42) (verified: `RefusalMessagesTests` 5 passed; `eachRefusalChangesNothing`, `aSaveThatFindsAKeyIsKeyExists`, `busyIsRetriedOnce`, `failurePhases` in `LibraryVaultTests`)

### Implementation for User Story 3 (PR 2)

- [X] T070 [US3] Retry `Busy` once after one second in `apple/KoraKit/Sources/KoraKit/LibraryVault.swift` before showing it (contracts/launch.md § Busy) (verified: `busyIsRetriedOnce`)
- [X] T071 [US3] Write every refusal message in `apple/KoraKit/Sources/KoraKit/LibraryMessages.swift` from contracts/refusals.md, one per data-model.md `Refusal.category`, framed by data-model.md `OpenFailure.phase`, with the rollback sentence when data-model.md `OpenFailure.rolled_back` is set, with the actions the table gives, owned by Swift, with no path, key, id or content; until T069 passes (verified: `RefusalMessagesTests`)
- [X] T072 [US3] Add `apple/Shared/RefusalView.swift`, showing only the category's allowed actions, and `apple/Shared/GetHelpView.swift` with contracts/refusals.md § Get help's copy and a link to `https://kora.kafkade.com`; no request unless the listener follows it (Q5, D3 A) (done: `apple/Shared/RefusalView.swift`, `apple/Shared/GetHelpView.swift`; shown from PR 3's `StartupView`)

### Saving apps (PR 3)

- [x] T073 [P] [US3] Write `testRefusalShowsItsActions` in `apple/KoraUITests/RefusalTests.swift`: the UI test fixture's key item removed (fixture namespace only), relaunch without reset, `KeyMissing` with Get help only, folder unchanged (contracts/launch.md row A12) (verified: passes in `python3 scripts/apple.py test`, through the Debug-only `--kora-ui-test-remove-key`; a second relaunch is refused again, so no library was made in its place; the byte-for-byte checks stay KoraKit's and `kora-store`'s, plan Revision 6 item 4)
- [ ] T074 [US3] Run quickstart Manual 6 on the maintainer's iPhone (**device**) and record FR-008, FR-009, FR-010 and SC-003 in plan.md § Verification with T062–T073's results (automated evidence for FR-008, FR-009, FR-010 and SC-003 recorded; Manual 6 waits on the maintainer's iPhone)

**Checkpoint**: Story 3 passes: every refusal is reported in plain words and changes nothing.

---

## Phase 6: User Story 4 - Nothing readable on the device or in the system's copies (Priority: P1)

**Goal**: No content marker or key in kora's files, temporary folders or journals,
before or after interruptions, and no content in any diagnostic; the folder is
protected and excluded from backups at every launch, and touched only while no
connection is open; the iPhone app switcher shows a cover.

**Independent Test**: `cargo test -p kora-store --locked --lib c1_` and `c2_`;
`python3 scripts/apple.py test`'s `kafkade-scan`; quickstart Manual 7 and 9.

### Tests for User Story 4 (PR 1)

- [X] T075 [US4] Write `c1_scripted_session_leaves_nothing_readable` and `c2_no_key_in_files_or_text` in `crates/kora-store/src/tests/scans.rs` with contracts/shared-checks.md § Made-up data: the key as the only scan secret, nothing excluded, the pointer and folder names checked exactly, and `secrecy::check` over every `Refusal`, `StoreError` and `Debug` text `kora-store` produces with the key, id, content markers and path (FR-011, FR-012, SC-004; research R16) (verified: `--lib tests::scans` 2 passed)
- [X] T076 [P] [US4] Write `temporary_storage_stays_in_memory` and, on macOS, `provider_is_commoncrypto` in `crates/kora-store/src/tests/engine.rs` (FR-016, FR-001) (verified: both passed on macOS; `provider_is_commoncrypto` builds on Apple targets only)

### Tests for User Story 4 (PR 2)

- [X] T077 [P] [US4] Write `errors_carry_no_text` in `crates/kora-ffi/tests/diagnostics.rs` over every `KoraError` and `OpenFailure`, `Debug` and `Display`, with the key, id, content markers and path (FR-012) (verified: `cargo test -p kora-ffi --locked --test diagnostics` 3 passed)
- [X] T078 [P] [US4] Write `FolderProtectionTests` in `apple/KoraKit/Tests/KoraKitTests/FolderProtectionTests.swift` (an empty or rootless inspection is `unreadable`; `partialApplyFails`: a fake failing part way through `apply` in create step 2 gives `creation_failed`, `NotProtected`; any entry not excluded is `not_held`; on the Mac a missing class passes but missing exclusion fails; the Simulator's unreported class is recorded apart), `protectionRunsWithoutAConnection` in `apple/KoraKit/Tests/KoraKitTests/LibraryVaultTests.swift` (the fake fails if called while a `Library` is open), the L28 case in `apple/KoraKit/Tests/KoraKitTests/LibraryLockTests.swift` (library open and `check` run in the first process; `KoraKitProbe`, bypassing kora's lock in a test-only mode, still finds SQLite's lock held), and `itemIsDeviceOnlyAfterFirstUnlock` in `apple/KoraKit/Tests/KoraKitTests/LibraryItemsTests.swift` (FR-013, FR-014; research R18, R52) (verified: `FolderProtectionTests` 5 passed, `protectionRunsWithoutAConnection`, `LibraryItemsTests`; `partialApplyFails` in `failurePhases`; the L28 case reduced, plan Revision 4 item 2)
- [X] T079 [P] [US4] Write `messagesCarryNoContent` in `apple/KoraKit/Tests/KoraKitTests/DiagnosticsTests.swift` over every refusal and notice message, `LibraryFailure` description and mirror, with the same sentinels (FR-012) (verified: `DiagnosticsTests` 2 passed)
- [X] T080 [P] [US4] Write `testAppSwitcherShowsCover` in `apple/KoraUITests/CoverTests.swift`: the root, each sheet (refresh failures, add a show) and the remove alert, inactive, show only the cover (FR-015) (verified: `python3 scripts/apple.py test` 2026-12-30, 13 UI tests passed including `testAppSwitcherShowsCover`; inactive through Notification Center, plan Revision 4 item 8)

### Implementation for User Story 4 (PR 2)

- [X] T081 [US4] Implement `FolderProtection` in `apple/KoraKit/Sources/KoraKit/FolderProtection.swift` over `FileProtector`: read-only `check` and `apply` with the rules of data-model.md `Library folder.protection` and `Library folder.excluded_from_backup`, giving data-model.md `LaunchFacts.protection`; called by `LibraryVault` only in the facts stage and create step 2, never while a connection to the library is open (research R52); until T078 passes (verified: `FolderProtectionTests`)
- [X] T082 [US4] Add `apple/Shared/KoraCover.swift` and `apple/Shared/KoraSheet.swift`; apply `coverWhenInactive { KoraCover() }` on the iPhone root in `apple/Kora/KoraApp.swift` and through `KoraSheet` to the sheets in `apple/Shared/LibraryView.swift`; dismiss alerts that name library content when the scene stops being active; add a source check (failing case first in `scripts/test_apple.py`) rejecting raw `.sheet(` and `.fullScreenCover(` in `apple/Shared` outside `KoraSheet`; until T080 passes (done: `KoraKit.coveredWhenInactive`, plan Revision 4 item 7; `CoverTests` and `CoverSourceTests`)
- [X] T083 [US4] Implement the Debug UI test fixture in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift` from data-model.md `UI test fixture.folder`, `UI test fixture.service` and `UI test fixture.reset` (Q6): a made-up id and key, reset only with `--kora-ui-test-reset` after checking the namespace, a key-item removal and a protection read-back for the manual checks; write the key to `apple/KoraUITests/secrets.txt` and markers to `apple/KoraUITests/sentinels.txt` (verified: `UITestFixtureTests` 2 passed; the fixture seeds row A18, plan Revision 4 item 9)
- [X] T084 [US4] In `scripts/apple.py` and `scripts/test_apple.py`, install `kafkade-scan` from the `v0.3.0` tag with `cargo install --locked` and run it after the UI tests over the simulator container with `sentinels.txt` and `secrets.txt`, keeping `trust_scan.py`; in this PR it is plumbing over an in-memory session (done: `apple.py test` installs `kafkade-scan` from the workspace's tag and scans after `trust_scan.py` with `apple/KoraUITests/markers.txt`, plan Revision 4 item 10; `KafkadeScanTests`; `python3 scripts/apple.py test` passed 2026-12-30)
- [X] T085 [US4] Extend `scripts/apple.py`'s Release check, failing cases and positive fixtures first in `scripts/test_apple.py` (a forbidden feature, crate, link input and symbol each): for each Apple target and variant, resolved features (`cargo tree -e features`) show no `bundled-sqlcipher-vendored-openssl` or `memory-backend` (and, in Release, no `write-rendezvous`), and no `openssl-sys`, `openssl-src` or `kafkade-testkit`; native link inputs from `cargo build --message-format=json` (build-script `linked_libs`) name the `Security` framework and no `ssl` or `crypto`; `apple/KoraKit/Package.swift` gives `KafkadeTestSupport` and `KoraKitProbe` to no app; both final apps lack OpenSSL, `KeychainDouble`, `kafkade_testkit`, the rendezvous code (Release) and the UI test fixture's markers; Debug presence controls only for the deliberate Debug hooks (research R19) (verified: `ReleaseLinkTests` 5 passed with a positive fixture for each forbidden feature, crate, link input and symbol; link inputs recorded per build, plan Revision 4 item 5)
- [X] T086 [US4] Review `crates/kora-store/src`, `crates/kora-ffi/src` and `apple/KoraKit/Sources/KoraKit` for logs, raw upstream or Foundation errors kept or passed on, key bytes or content in text, and any library file opened outside SQLite; record FR-012 in plan.md § Verification with T075, T077 and T079's results (done 2026-12-30: no logging outside `kora-store`'s test code; every upstream and Foundation error is reduced to a category where it is caught; KoraKit opens the lock, the pointer and folders, never a library file; recorded in plan.md § Verification FR-012)

### Saving apps (PR 3)

- [x] T087 [US4] Add the exported in-memory constructor (`inMemory`), `MemoryStore` symbols and the `memory-backend` feature in linked inputs to the checks of both final apps, Debug and Release, in `scripts/apple.py` and `scripts/test_apple.py` (FR-009) (verified: `MEMORY_BACKEND_SYMBOLS` (`inMemory`, `memory_with_ids`) checked in both final apps, Debug and Release, and `MemoryStore` in the Release apps; `cargo tree` already rejected `memory-backend`; `test_memory_backend_symbols`; Release checks passed, plan Revision 6 item 5)
- [x] T088 [US4] Make `scripts/apple.py` accept the container scan only after finding a non-empty database in the fixture's folder, as T060's sequence needs; record FR-011 and SC-004 in plan.md § Verification (verified: `storage_scan` needs a non-empty fixture database first; FR-011 and SC-004 recorded Pass)
- [ ] T089 [US4] Run quickstart Manual 7 and 9 on the maintainer's iPhone (**device**), the Simulator (recorded apart) and the Mac; record FR-013, FR-014, FR-015 and SC-005, with the signed Mac Keychain path Blocked until the team ID exists (Q4) and Manual 8 Blocked until #79 (automated evidence for FR-013 to FR-015 recorded; the manual checks wait on the maintainer's devices)
- [ ] T090 [US4] Run quickstart Manual 10 with real backups (a new iPhone restored from a backup: start again with the notice; the same iPhone restored from its own encrypted computer backup: `LibraryMissing`), recorded apart from the Debug simulation; confirm the library folder never comes back from a backup, which Q9 B relies on (research R49) (waits on the maintainer's devices and real backups)

**Checkpoint**: Story 4 passes: nothing readable, protected and excluded, covered on iPhone.

---

## Phase 7: Polish and cross-cutting (PR 3)

**Purpose**: The gate, the frozen format, documents and the pilot gate.

- [x] T091 Confirm #105 is closed with its ADR accepted before PR 3 merges and record FR-017's merge record in plan.md § Verification; if #105 changes identity or matching, stop and propose a plan revision for migration step 1 instead of changing it silently (verified: #105 closed 2026-12-31 with ADR-019 accepted; its identity rules are migration step 1's, by Revision 5 and T101, not a silent change; FR-017 recorded)
- [x] T101 Per plan Revision 5 (accepted 2026-12-30; spec 007, ADR-019), add data-model.md `identity_join.replaced`, `identity_join.survivor` and `identity_join.kind`, and the changed data-model.md `episode.show` rule, to migration step 1 in `crates/kora-store/migrations/001_initial_schema.sql`, with a failing-first test in `crates/kora-store/tests/schema.rs` that the table exists with its keys and that an episode's show can't change outside a join; before T092 freezes step 1. Applying a join (data-model.md § `identity_join`) is built with sync (#83) (verified: `step_1::identity_join_has_its_keys`, `a_replaced_identity_never_returns` and `an_episode_changes_show_only_in_a_join` failed first, then pass; plan Revision 6 item 6)
- [x] T092 Freeze migration step 1: add `released_steps_never_change` with `MigrationSet::fingerprints` in `crates/kora-store/tests/schema.rs` (research R4) (verified: `released_steps_never_change` pins step 1's fingerprint `15_488_894_623_296_270_784`)
- [x] T093 [P] Update `docs/trust/threat-model.md`: the library folder is excluded from device backups and is the record of an unfinished creation (Q9 B); the pointer, correlatable but non-secret metadata, isn't excluded; the launch lock; rollback journal, never a write-ahead log; temporary storage in memory through kafkade-store; the rollback exception (P9); saving builds hold the maintainer's own test data until kafkade-core's Phase 4 (Q3) (verified: § On this device and the temporary-files row; `npx --no-install markdownlint-cli2@0.24.2` passed)
- [x] T094 [P] Update `AGENTS.md`, `PRODUCT.md` and `docs/release-alpha.md` to say the library is saved encrypted on the device, `kora-store` is active, and sync, backups and deletion are still planned (plan policy change 6) (verified: AGENTS.md, PRODUCT.md, README.md and `docs/release-alpha.md` (status, R-02, R-03, R-07))
- [x] T095 [P] Update `crates/kora-library/README.md` (the `conformance` module) and `crates/kora-store/README.md` with what shipped (verified: both READMEs say what shipped)
- [x] T096 Record merge, evidence and distribution apart in PR 3's description checklist and add the user-facing entry to `CHANGELOG.md`'s Unreleased section: merged after #105; evidence items Pass or Blocked; no distribution, and saving builds only on the maintainer's devices with the maintainer's own test data until kafkade-core's Phase 4, confirmed by the maintainer; the first saved format (vault format version 0, kora data version 1) noted (verified: the CHANGELOG entry, with the first saved format, and the PR description's separate merge, evidence and distribution records; the maintainer confirms distribution there)
- [x] T097 Update `specs/006-encrypted-library-storage/pilot-report.md` with every case found while implementing, give it with the evidence runs to the maintainer to post on kafkade-core#25, and record FR-018; SC-006 stays Pending until kafkade-core records kora as passing (FR-018, SC-006) (verified: P16 to P21 confirmed and P22, P23 added; FR-018 recorded Pending until the maintainer posts the report to kafkade-core#25; SC-006 stays Blocked)
- [x] T098 Run every check in AGENTS.md § Changes and checks and quickstart.md § Automated checks, and record FR-001 and FR-016 in plan.md § Verification (verified: every check in AGENTS.md § Changes and checks passed on 2026-12-31; FR-001 and FR-016 recorded Pass)

### Verification and documentation

- [x] T099 Audit `specs/006-encrypted-library-storage/plan.md` § Verification: every row filled by its owner in § Evidence owners, with command, result and evidence; every Blocked entry names its gate; fill nothing itself (verified: every row has its result and evidence; every Blocked entry names its gate; FR-018 waits on the maintainer)
- [x] T100 Update the release contract `docs/release-alpha.md` and the checklists of #82 only as far as the recorded evidence supports, proposing issue changes to the maintainer rather than making them (verified: `docs/release-alpha.md` R-02, R-03 and R-07 say what the evidence supports, every gate still pending; issue changes for #82 proposed to the maintainer, not made)

---

## Dependencies & Execution Order

### Phase Dependencies

- **T001 (PR 0)**: blocks everything.
- **Setup (Phase 1)**: T002 before T003–T009; T004 before T005.
- **Foundational (Phase 2)**: depends on Setup; blocks every story. T014–T018
  before T019; T019 before T020–T021.
- **PR 1** (all Rust): Phase 2, then US1 T024–T030, US2 T050–T055, US3
  T062–T068, US4 T075–T076, in any order across stories; T051 and T064 need
  T030.
- **PR 2**: needs PR 1 merged. T034–T035 before every Swift task; T040 before
  T041; T081 before T041's protection facts; T071 before T072.
- **PR 3**: needs PR 2 merged and #105 closed (T091). T045 before T044, T058,
  T073 and T087; T059 (rendezvous) and T083 (fixture) before T060, which T088's
  scan rule serves.

### User Story Dependencies

- **US1**: none besides the foundation. It is the MVP.
- **US2**: the store (Phase 2); T051 needs US1's `plan_launch` (T030).
- **US3**: US1's launch decisions (T030) and, in PR 2, `LibraryVault` (T041).
- **US4**: `LibraryVault` (T041) for protection; T058 (US2) for the app scan.

```text
T001 → Setup → Foundational ─┬─ US1 (T030 plan_launch) ─┬─ US2 (T051)
                             │                          ├─ US3 (T064)
                             │                          └─ US4 (via T041)
                             └─ PR 1 → PR 2 → [#105 closed] → PR 3 → Polish
```

### Within Each User Story

- Tests first, and see them fail.
- Rust before the boundary, the boundary before KoraKit, KoraKit before the apps.
- PR 3 tasks wait for #105.

### Parallel Opportunities

- Setup: T003, T006, T008 and T009 after T002.
- Foundational tests T010–T013 together; T015 and T017 beside T014.
- US1: T024–T028 (PR 1) and T031–T033 (PR 2) together.
- US2: T051–T053; US3: T062–T066; US4: T077–T080.
- Rust tasks of US2, US3 and US4 can proceed beside US1's once T030 exists.

---

## Parallel Example: User Story 1

```bash
Task: "Write reopening_keeps_everything in crates/kora-store/tests/reopen.rs"
Task: "Run spec 004's generated sequences over EncryptedStore in crates/kora-store/tests/sequences.rs"
Task: "Write pointer tests in crates/kora-store/tests/pointer.rs"
Task: "Write concurrent_first_launch in crates/kora-store/src/tests/first_launch.rs"
```

## Parallel Example: User Story 2

```bash
Task: "Write shared_checks::creation in crates/kora-store/src/tests/startup_checks.rs"
Task: "Write the repair tests in crates/kora-store/src/tests/repair.rs"
Task: "Write commit_is_all_or_nothing in crates/kora-store/src/tests/commit.rs"
```

## Parallel Example: User Story 3

```bash
Task: "Write refusal_table and inspection_table in crates/kora-store/src/tests/refusals.rs"
Task: "Write failure_phases in crates/kora-store/src/tests/phases.rs"
Task: "Add table A's refusal rows to crates/kora-store/tests/launch.rs"
Task: "Write second_process_is_busy in crates/kora-store/tests/busy.rs"
```

## Parallel Example: User Story 4

```bash
Task: "Write errors_carry_no_text in crates/kora-ffi/tests/diagnostics.rs"
Task: "Write FolderProtectionTests in apple/KoraKit/Tests/KoraKitTests/FolderProtectionTests.swift"
Task: "Write messagesCarryNoContent in apple/KoraKit/Tests/KoraKitTests/DiagnosticsTests.swift"
Task: "Write testAppSwitcherShowsCover in apple/KoraUITests/CoverTests.swift"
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

## Requirement coverage

| Requirement | Tasks |
| --- | --- |
| FR-001 | T002, T004–T006, T015, T023, T037, T076, T085, T098 |
| FR-002 | T007, T010–T014, T017, T019–T022 |
| FR-003 | T024, T025, T044, T045, T048 |
| FR-004 | T027, T028, T030, T032, T033, T041, T051, T063, T064, T048 |
| FR-005 | T044, T046, T048 |
| FR-006 | T050, T053, T054, T058–T061 |
| FR-007 | T019, T052, T054, T056, T057, T061 |
| FR-008 | T018, T062, T063, T067, T069, T071, T074 |
| FR-009 | T045, T064, T068, T069, T072, T087, T074 |
| FR-010 | T018, T062, T064, T074 |
| FR-011 | T050, T051, T075, T084, T088 |
| FR-012 | T016, T075, T077, T079, T086 |
| FR-013 | T041, T078, T081, T089, T090 |
| FR-014 | T038, T039, T078, T089 |
| FR-015 | T080, T082, T089 |
| FR-016 | T004, T076, T098 |
| FR-017 | T091 |
| FR-018 | T009, T097 |
| SC-001 | T024, T044, T048 |
| SC-002 | T050, T055 |
| SC-003 | T062–T064, T074 |
| SC-004 | T075, T084, T088 |
| SC-005 | T078, T089 |
| SC-006 | T097 |
| SC-007 | T047, T049 |

---

## Notes

- Tasks marked [P] touch different files and depend on no unfinished task.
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
