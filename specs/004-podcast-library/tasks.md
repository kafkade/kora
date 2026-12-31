---

description: "Tasks for spec 004: podcast library, Up Next and resume (Stage 1)"
---

# Tasks: Podcast library, Up Next and resume

**Input**: Design documents from `specs/004-podcast-library/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-28, with Revision 1),
[spec.md](spec.md) (accepted 2026-12-25, D1–D11 as option A),
[ADR-017](../../docs/adr/017-library-core-and-storage-boundary.md) (accepted
2026-12-28), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md)

**Tests**: Requested. The plan's Verification table names a test for each
requirement, and [contracts/library-rules.md](contracts/library-rules.md) is defined
by its tests. Within each phase, write the tests first and see them fail.

**Organization**: By user story. Stage 1 is Stories 1–6. Story 7 (saving) is blocked
by #82 and gets its tasks in a later plan revision (research R14).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1–US6)

## Delivery (D11 A)

| PR | Tasks | Done when |
| --- | --- | --- |
| 1 | T001–T019, T022–T023, and each story's Rust tasks: T025–T027, T042–T047, T060–T063, T077–T081, T088–T090, T094–T095. T003–T004 cover `kora-library` only | Rust checks pass; no change to `kora-ffi` or the apps |
| 2 | T020–T021, T024, T028–T041, T048–T059, T091, and T003–T004's `kora-ffi` part (its new dependencies and their allow-list land together) | Stories 1 and 2 pass on both apps |
| 3 | T064–T076 | Story 3 passes; #77 ready for the maintainer to close |
| 4 | T082–T087, T092–T093, T096–T100 | Stories 4–6 pass; Stage 1 done; #78 stays open |

Phase 9 (T101–T105) grows with each PR: every PR updates the documents and
changelog for what it adds and runs the full checks.

## Path Conventions

Rust in `crates/`, Swift in `apple/`, checks in `scripts/`. Paths follow
[plan.md](plan.md) § Source Code. New Swift files under `apple/Shared/`,
`apple/KoraKit/` and `apple/KoraUITests/` are picked up by `apple/project.yml`'s
existing source globs; confirm with `python3 scripts/apple.py build`.

---

## Phase 1: Setup

**Purpose**: The new crate and the guard that admits it (plan policy change 1).

- [x] T001 Add `crates/kora-library` to `[workspace] members` in `Cargo.toml`, and create `crates/kora-library/Cargo.toml` (`publish = false`, edition 2024, direct dependencies `kora-feed` and `icu_normalizer` 2) and `crates/kora-library/src/lib.rs` with module declarations from plan.md § Source Code (verified: `cargo build --workspace --all-features --locked` passed)
- [x] T002 [P] Write `crates/kora-library/README.md`: what the crate owns (rules, not storage or I/O), the in-memory store, and links to ADR-017 and the contracts (verified: `npx --no-install markdownlint-cli2@0.24.2` passed)
- [x] T003 Write failing cases in `scripts/test_boundaries.py` for: `kora-library` as a fourth active package with only `kora-feed` and `icu_normalizer`; `kora-library` and `getrandom` added to `kora-ffi`; and `std::fs`, `std::net`, `std::process` or a network crate in `kora-library` or `kora-ffi` being rejected with the file named (verified: `kora-library` part only, as PR 1 scopes it; `kora-ffi`'s new dependencies land in PR 2. The new cases failed first (22 failures, 16 errors), then passed. After review, cases for `std::os::*::net` and `std::os::fd`, nested `use` groups, renaming `std`, and `//` inside string literals failed first (27 failures), then `python3 -m unittest discover -s scripts` passed, 30 tests. PR 2: `kora-ffi`'s cases (`getrandom` and `kora-library` approved; `kora-library`'s `fault-injection` refused outside a dev-dependency) failed first (7 failures), then passed)
- [x] T004 Update `scripts/check-boundaries.py` (the `ALLOWED` map and a new source scan for file, network and process access in `crates/kora-library/src` and `crates/kora-ffi/src`) until T003 passes; run `python3 scripts/check-boundaries.py` and `python3 -m unittest discover -s scripts` (verified: `python3 scripts/check-boundaries.py` passed. The scan strips comments and empties string and character literals before matching, and reads each `use std` statement whole. Adding `use std::fs;` to `crates/kora-library/src/search.rs` made it fail naming that file, and removing it made it pass again. The scan also covers `crates/kora-ffi/src` without `src/bin`, which passes today. PR 2: the `ALLOWED` map admits `kora-ffi`'s new dependencies, and a new rule refuses `kora-library`'s `fault-injection` in `kora-ffi` outside its tests; `python3 scripts/check-boundaries.py` passed)
- [x] T005 Run `cargo deny check` and `cargo build --workspace --all-features --locked` with the new crate and record that `icu_normalizer` and `getrandom` resolve to versions already in `Cargo.lock` (verified: `kora-library` part: `cargo deny check` and `cargo build --workspace --all-features --locked` passed; `icu_normalizer` resolves to 2.4.0, already in `Cargo.lock`, and the only lock change is the `kora-library` entry. `getrandom` comes with `kora-ffi` in PR 2)

**Checkpoint**: The workspace builds with an empty `kora-library`, and the guard enforces its boundary.

---

## Phase 2: Foundational (PR 1, blocks every story)

**Purpose**: Types, operations, the storage boundary and its conformance suite, IDs,
and the address helpers every story uses.

### Tests first

- [x] T006 [P] Add `secured_addresses` to `crates/kora-feed/tests/address.rs`: `http`, `feed://` and similar addresses give their `https` form, `https` is unchanged, and the secured form is equivalent to the original (research R8) (verified: failed to compile before T009, then `cargo test -p kora-feed --locked` passed)
- [x] T007 [P] Write the store conformance suite in `crates/kora-library/tests/store_conformance.rs`, generic over `LibraryStore`, with one test per guarantee in [contracts/storage.md](contracts/storage.md) § Guarantees (all or nothing, readable at once, counters only rise, whole references, unique feeds, closed failure, no text in errors) (verified: `store_conformance.rs`, 7 guarantees × 2 stores, 14 tests passed with `--all-features`. Each store supplies its own fault for closed failure; `MemoryStore`'s panics inside its own commit through the `fault-injection` feature, so without it that test is ignored. With `MemoryStore`'s batch check disabled, 10 failed; with its poisoning ignored, `memory_store::closed_failure` failed)
- [x] T008 [P] Write `ids_come_from_the_caller` in `crates/kora-library/tests/rules.rs`: the library never makes an ID itself and accepts only the IDs it is given (FR-003) (verified: `cargo test -p kora-library --locked` passed)

### Implementation

- [x] T009 [P] Add `FeedAddress::secured()` and make `equivalence_key()` public in `crates/kora-feed/src/address.rs` until T006 passes; `kora-feed` stays free of I/O (verified: `cargo test -p kora-feed --locked` passed, including `secured_addresses`)
- [x] T010 [P] Define `ShowId` and `EpisodeId` (16 bytes) and the published types in `crates/kora-library/src/model.rs`: data-model.md `Show.id`, `Show.title`, `Show.description`, `Show.address`, `Show.previous_addresses`, `Show.podcast_guid`, `Show.last_refresh`, and `Episode.id`, `Episode.show`, `Episode.title`, `Episode.published`, `Episode.duration`, `Episode.chapters`, `Episode.audio address`, `Episode.keys`, `Episode.in_feed`, `Episode.feed_order`; failure reasons are categories plus an HTTP status, never text (verified: `cargo test -p kora-library --locked` passed. `ShowId` and `EpisodeId` are `kora-feed`'s 16-byte IDs, re-exported, so ADR-009 matching takes them directly)
- [x] T011 [P] Define listening state and Up Next types in `crates/kora-library/src/model.rs`: data-model.md `Listening state.seek`, `Listening state.furthest`, `Listening state.played`, and `Up Next entry.episode`, `Up Next entry.member`, `Up Next entry.index`, kept apart from published types (FR-004) (verified: `cargo test -p kora-library --locked` passed)
- [x] T012 Define ADR-013's operations and the batch in `crates/kora-library/src/change.rs`: data-model.md `Change and batch.Op` (subscription, progress, played and queue operations only), `Change and batch.Change` (`counter` plus `Op`), and `Change and batch.Batch` (changes plus published rows to write or delete) (verified: `cargo test -p kora-library --locked` passed)
- [x] T013 Define the `LibraryStore` trait and its errors in `crates/kora-library/src/store.rs`, with the operations in [contracts/storage.md](contracts/storage.md) § Operations; errors are categories only (verified: `cargo test -p kora-library --locked` passed)
- [x] T014 Implement `MemoryStore` in `crates/kora-library/src/memory.rs` until T007 passes: one `RwLock` over the data, a separate change mutex guarding nothing, `commit` alone takes the write lock, and a fault during `commit` makes every later call return `Unavailable` (research R2) (verified: `cargo test -p kora-library --all-features --locked` passed, including the store conformance suite and `memory::tests`)
- [x] T015 Add a test-only store wrapper in `crates/kora-library/tests/common/failing_store.rs` that fails or panics on request, and run the conformance suite over it as well; no store that writes to disk exists anywhere (FR-010) (verified: the suite also runs over `FailingStore` as `failing_store_wrapper_itself`, a test of the wrapper only; 14 tests passed)
- [x] T016 Implement the `Library` type's read-plan-commit skeleton in `crates/kora-library/src/lib.rs`: plan reads the store, builds one `Batch`, commits it; an action that changes nothing commits nothing; an action on a missing show or episode returns `NotFound` ([contracts/library-rules.md](contracts/library-rules.md) § Rules for every action) until T008 passes (verified: `cargo test -p kora-library --locked` passed)
- [x] T017 [P] Implement title folding in `crates/kora-library/src/search.rs` (lowercase, compatibility decomposition, accents removed, whitespace collapsed) with `icu_normalizer`, used for both sorting and search (research R10) (verified: `search_folds_case_and_accents` passed)
- [x] T018 Write the shared generated-sequence model in `crates/kora-library/tests/common/model.rs`: a separate, simple model written from [contracts/library-rules.md](contracts/library-rules.md)'s tables and ADR-013's rule table, plus a seeded action generator that prints a failing seed (verified: breaking the seek, `http` replacement, queue move, announced move and finishing rules each made `generated_sequences_match_the_model` fail and print the seed)
- [x] T019 Add `generated_sequences_match_the_model` in `crates/kora-library/tests/sequences.rs`: 10,000 seeds of up to 200 actions, comparing after every action (SC-004); each story's actions join the generator as they land (verified: passed in about 3 s on 14 cores in debug. Every tenth seed runs up to 200 actions and the others up to 50, so the debug run stays at seconds; seeds run on all cores)
- [x] T020 Add `kora-library` and `getrandom` 0.4 to `crates/kora-ffi/Cargo.toml`, and an ID source in `crates/kora-ffi/src/library.rs` that draws 16 random bytes before a change is planned and maps a failure to `RandomnessUnavailable` with nothing changed (research R4) (verified: `kora-ffi` depends on `kora-library` and `getrandom` 0.4 (0.4.4, already in `Cargo.lock`; the only lock change is `kora-ffi`'s two new entries), and on `kora-library`'s `fault-injection` only as a dev-dependency. `missing_randomness_changes_nothing` passed; `cargo deny check` passed)
- [x] T021 Add `NotFound`, `LibraryUnavailable`, `RandomnessUnavailable`, the four OPML errors and `OpmlTooLarge` to `KoraError` in `crates/kora-ffi/src/lib.rs`, each without text ([contracts/library-boundary.md](contracts/library-boundary.md) § Errors) (verified: `errors_carry_no_text` in `crates/kora-ffi/tests/library.rs` and `boundaryErrorsMapToFailures` passed)
- [x] T022 Run `cargo test -p kora-library --locked`, `cargo test -p kora-feed --locked`, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` and `cargo fmt --all -- --check` (verified: all four commands passed)

**Checkpoint**: Types, operations, the store and its suite, folding, IDs and errors exist; stories can start.

---

## Phase 3: User Story 1 - Add a show and browse its episodes (Priority: P1) 🎯 MVP

**Goal**: Add a previewed show, browse it, remove it, and see that nothing is saved.

**Independent Test**: Add a sanitized fixture feed on iPhone and Mac, compare the
show and episode list with the fixture, remove it, then close and reopen kora and
confirm the library is empty.

### Tests for User Story 1

- [x] T023 [P] [US1] Write `equivalent_and_previous_addresses_are_one_show`, `shows_and_episodes_are_ordered` and `removing_a_show_removes_everything` in `crates/kora-library/tests/rules.rs` (FR-002, FR-005, FR-006) (verified: `cargo test -p kora-library --locked` passed)
- [x] T024 [P] [US1] Write `preview_allocates_nothing` and `Library` add, list and remove tests in `crates/kora-ffi/tests/library.rs`, including IDs of the wrong length returning `NotFound` and a fault during commit returning `LibraryUnavailable` afterwards (verified: written first; failed to compile without `kora_ffi::library`, then `cargo test -p kora-ffi --locked` passed, 13 tests in `tests/library.rs`, including `preview_allocates_nothing`, `ids_of_the_wrong_length_are_not_found` and `a_fault_while_committing_closes_the_library`)

### Rust (PR 1)

- [x] T025 [US1] Implement add and remove in `crates/kora-library/src/lib.rs`: add returns the existing show for an equivalent current or previous address (data-model.md `Show.address`, `Show.previous_addresses`), otherwise adds the show with every audio episode, unplayed, as a `Subscribe` change; remove plans `Unsubscribe` and deletes the show, its episodes, their listening state and Up Next entries in one batch (D5) (verified: `cargo test -p kora-library --locked` passed)
- [x] T026 [US1] Implement show and episode queries in `crates/kora-library/src/lib.rs`: shows by folded title; episodes by data-model.md `Episode.published` newest first, undated last, then `Episode.feed_order`, then ID; derived status (`Unplayed`, `InProgress` from data-model.md Limits, in progress from, `Played`) and time left from data-model.md `Listening state.seek` and `Listening state.furthest` (verified: `cargo test -p kora-library --locked` passed)
- [x] T027 [US1] Add add and remove to the generator in `crates/kora-library/tests/common/model.rs`, then run T023 and T019 (verified: `generated_sequences_match_the_model` passed)

### Boundary (PR 2)

- [x] T028 [US1] Implement the `Library` object in `crates/kora-ffi/src/library.rs` with `in_memory()`, `find_show`, `add_show`, `remove_show`, `shows` and `episodes`, and the `ShowItem` and `EpisodeItem` records from [contracts/library-boundary.md](contracts/library-boundary.md), until T024 passes; no record holds an audio address, match keys, publisher ID or feed address (verified: `cargo test -p kora-ffi --all-features --locked` passed; records carry no audio address, match keys, publisher ID or feed address except `RefreshRequest.url`)
- [x] T029 [US1] Change `prepare_preview` in `crates/kora-ffi/src/lib.rs` so an `http` address (including `feed://`) succeeds with its `https` form and `PreviewRequest.was_insecure`; remove `AddressNotHttps` and its tests (D7) (verified: the contract table in `tests/boundary.rs` was changed first and failed, then passed; `AddressNotHttps` is gone from Rust and Swift)
- [x] T030 [P] [US1] Extend `scripts/apple.py`'s generated-code export check (and `scripts/test_apple.py`) to reject a non-throwing `open func` or `convenience init` in a generated class, not only top-level `public func` (research R3, plan policy change 2) (verified: `test_nonthrowing_methods_and_constructors` failed first, then passed. Adding a non-throwing `show_count` to `Library` made `python3 scripts/apple.py build` fail with `not throwing: showCount`; removing it passed. The trust lab's bindings stay under the top-level rule only: its non-throwing `LabKeyRing.empty` and `LabPeer()` constructors predate this rule, and `crates/kora-trust-lab` is outside this PR)
- [x] T031 [US1] Regenerate the Swift bindings with `python3 scripts/apple.py build` and update `apple/KoraKit/Sources/KoraKit/KoraBoundary.swift` with `ShowID` and `EpisodeID` wrappers over the 16 bytes (verified: `python3 scripts/apple.py build` passed; `ShowID` and `EpisodeID` wrap the 16 bytes)

### KoraKit (PR 2)

- [x] T032 [P] [US1] Write `LibraryServiceTests` and `LibraryModelTests` in `apple/KoraKit/Tests/KoraKitTests/` for add, list, remove, `episodeStatusIsWritten` (every status in words, FR-005) and typed failures with fixed messages (verified: `LibraryServiceTests` (5) and `LibraryModelTests` (5) passed on the Mac and the iPhone simulator, including `episodeStatusIsWritten`)
- [x] T033 [US1] Implement `LibraryService` (an actor owning `Library`, calls in order off the main thread) in `apple/KoraKit/Sources/KoraKit/LibraryService.swift` and `LibraryModel` (what screens observe, reloaded after each change) in `apple/KoraKit/Sources/KoraKit/LibraryModel.swift`, until T032 passes; `PreviewModel` hands its successful preview to `add_show` without retrieving again (verified: KoraKit tests passed (43 after the review fixes); `previewHandsItsBytesToAdd` shows one retrieval for preview and add)
- [x] T034 [P] [US1] Put the fixed user messages for the new errors, including `LibraryUnavailable`'s wording from [contracts/screens.md](contracts/screens.md) § Wording, in `apple/KoraKit/Sources/KoraKit/LibraryMessages.swift` (verified: `messagesAreFixed` passed)

### Screens (PR 2)

- [x] T035 [P] [US1] Add the notice view in `apple/Shared/SavedNotice.swift` with the exact wording from [contracts/screens.md](contracts/screens.md) § Wording, readable by VoiceOver (FR-008, D2) (verified: `testNoticeIsShown` and the Library and add-sheet audits passed)
- [x] T036 [P] [US1] Add the initials tile in `apple/Shared/InitialsTile.swift` and episode row in `apple/Shared/EpisodeRow.swift`: status in words, not colour alone (D9, FR-034) (verified: `testAddShowFromPreview` ("In progress", "Unplayed") and its audits passed; the tile scales with Dynamic Type)
- [x] T037 [US1] Turn the preview into "Add a show" in `apple/Shared/AddShowView.swift` (replacing `apple/Shared/PreviewView.swift`): preview, the notice before confirming, **Add**, and "already in your library" with an Open action (FR-001, FR-002, FR-008); address field without autocorrection (verified: `testAddShowFromPreview` passed, including "already in your library" with Open, which sits in the sheet's toolbar because a second row in that section failed the Dynamic Type audit; `PreviewTests` passed)
- [x] T038 [US1] Rebuild `apple/Shared/LibraryView.swift` (notice, shows by title, empty state, **+** menu) and add `apple/Shared/ShowView.swift` (description, episodes newest first, **…** menu with Remove and its confirmation naming what is lost) (verified: `testAddShowFromPreview` and `testRemoveShowAsksFirst` passed with audits)
- [x] T039 [US1] Wire the iPhone Library screen in `apple/Kora/KoraApp.swift`, and the Mac sidebar, main area, **+** menu and File menu in `apple/KoraMac/KoraMacApp.swift`, with the Mac window opted out of state restoration (D1, research R11) (verified: iPhone by the UI tests; the Mac app builds in Debug and Release. Its window, menus, keyboard and restoration opt-out are manual checks (research R12), not yet run)
- [x] T040 [US1] Add the Debug-only UI test support in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift` (launch argument replacing the network with synthetic feeds and failures and giving one named episode a position), compiled out of Release (research R12) (verified: the UI tests use it; `python3 scripts/apple.py test`'s Release checks found its launch argument in the Debug app and in neither Release app)
- [x] T041 [US1] Write UI tests `testAddShowFromPreview`, `testRemoveShowAsksFirst` and `testNoticeIsShown` (Library and add) in `apple/KoraUITests/LibraryTests.swift`, plus an accessibility audit of each new screen and state, and list their synthetic titles and addresses in `apple/KoraUITests/sentinels.txt` (verified: `LibraryTests` passed (4 tests) with accessibility audits, contrast excluded as in spec 002)

**Checkpoint**: Story 1 passes on both apps; the library forgets everything when kora closes.

---

## Phase 4: User Story 2 - Refresh without duplicates or lost edits (Priority: P1)

**Goal**: Refresh one or all shows without losing identity or listening state.

**Independent Test**: Add each before-and-after fixture pair from spec 001, set
listening state, refresh, and compare identities and state.

### Tests for User Story 2

- [x] T042 [P] [US2] Write `refresh_never_touches_listening_state`, `refresh_fixtures_keep_identity_and_state` (every pair in `crates/kora-feed/tests/fixtures/refresh/`, with listening state set first), `unchanged_feed_writes_nothing`, `missing_episodes_stay_and_return`, `failed_refresh_changes_only_the_reason`, `late_refresh_cannot_restore_a_show` and `announced_address_table` in `crates/kora-library/tests/refresh.rs`, one case per row of [contracts/library-rules.md](contracts/library-rules.md) § Refresh (FR-004, FR-007, FR-012–FR-014, FR-016, SC-001) (verified: `cargo test -p kora-library --locked` passed, 7 tests in `tests/refresh.rs`)

### Rust (PR 1)

- [x] T043 [US2] Implement refresh requests in `crates/kora-library/src/refresh.rs`: data-model.md `Refresh request.show`, `Refresh request.url` (always the `secured()` form) and `Refresh request.kind`, valid only while the show exists and the address still applies (verified: `cargo test -p kora-library --locked` passed)
- [x] T044 [US2] Implement completion in `crates/kora-library/src/refresh.rs`: discard stale requests; record a failure in data-model.md `Show.last_refresh` and nothing else; otherwise match by ADR-009 through `kora-feed`'s identity rules (missing episodes take part), update published fields and data-model.md `Episode.keys` and `Episode.in_feed`, add unmatched entries unplayed and not queued, write only rows that differ, and replace an `http` address once its `https` form was read (verified: `cargo test -p kora-library --locked` passed)
- [x] T045 [US2] Implement announced moves in `crates/kora-library/src/refresh.rs`: one follow-up request for an unused announced address, the move kept with the old address in data-model.md `Show.previous_addresses` once it reads, ignored if another show uses it or it equals the current one, and at most one move per refresh (verified: `cargo test -p kora-library --locked` passed)
- [x] T046 [US2] Record data-model.md `Show.podcast_guid` from each readable feed without using it for matching (#105) (verified: `cargo test -p kora-library --locked` passed)
- [x] T047 [US2] Add refresh, failure and announced moves to the generator in `crates/kora-library/tests/common/model.rs`, then run T042 and T019 (verified: `generated_sequences_match_the_model` passed)

### Boundary and KoraKit (PR 2)

- [x] T048 [US2] Export `begin_refresh`, `complete_refresh` and `fail_refresh` with `RefreshRequest` and `RefreshOutcome` in `crates/kora-ffi/src/library.rs`, with tests in `crates/kora-ffi/tests/library.rs` (verified: `refresh_keeps_identity_and_reports_new_episodes`, `refresh_failures_record_only_the_reason`, `late_refresh_of_a_removed_show_is_discarded` and `announced_address_gives_one_follow_up` passed. `RefreshOutcome` also has `Failed { reason }` for bytes that aren't a feed: see plan.md Revision 3 (proposed))
- [x] T049 [P] [US2] Write `RefreshCoordinatorTests` in `apple/KoraKit/Tests/KoraKitTests/`: `retrievesAtMostFourAtOnce` (data-model.md Limits, feeds retrieved at once), one refresh per show at a time, `stopsAndContinuesPastFailures`, `followsOneMovePerRefresh`, `refreshesOneShowOrAll`, `nothingRefreshesUnasked` (D6), `insecureAddressesAreRetrievedSecurely`, `requestsGoOnlyToTheShowsInvolved` (SC-005), `failureMessagesNeverContainAddress` and `feedRequestRedactsAddress` (verified: `RefreshCoordinatorTests` (13) passed; with the limit raised to 5 and the one-per-show check removed, `retrievesAtMostFourAtOnce`, `oneRefreshPerShowAtATime` and `stopsAndContinuesPastFailures` failed. After review, `limitHoldsAcrossSeparateRefreshes` (single refreshes then Refresh All stay at four at once), `stoppingReleasesEverySlot` and `aRunningRefreshJoinsRefreshAll` (a show already refreshing stays "Refreshing…" until its own refresh ends, and its failure is counted in Refresh All's progress and failure list) failed first, 7 issues, then passed)
- [x] T050 [US2] Implement `RefreshCoordinator` in `apple/KoraKit/Sources/KoraKit/RefreshCoordinator.swift` over the existing `FeedTransport` (spec 002's `https`-only, time and redirect limits, and data-model.md Limits, feed size), wrapping each `url` at once in the redacting `FeedRequest`, until T049 passes (verified: KoraKit tests passed on the Mac and the iPhone simulator, 43 tests. After review, the four-at-once limit is app-wide: a first-come-first-served slot queue that a stopped waiter leaves, taken after the one-per-show check and released when the refresh ends; a request for a show already refreshing waits for that refresh and gets its outcome)
- [x] T051 [P] [US2] Add the insecure-server message for addresses that began as `http` to `apple/KoraKit/Sources/KoraKit/LibraryMessages.swift` (verified: `recordedFailuresUseSpec002Messages` and `testInsecureAddressIsTriedSecurely` passed)

### Screens (PR 2)

- [x] T052 [US2] Add refresh actions: the show's **…** menu and pull to refresh on iPhone in `apple/Shared/ShowView.swift` and `apple/Shared/LibraryView.swift`; toolbar, context menu, File menu and ⌘R on Mac in `apple/KoraMac/KoraMacApp.swift` (verified: the iPhone show menu by `testRefreshOneShow`, the Library menu by `testRefreshAllWithFailuresAndRetry`; pull to refresh and the Mac toolbar, context menu, File menu and ⌘R are manual checks, not yet run)
- [x] T053 [US2] Show progress ("[n] of [total]"), the stop control, the failure count that opens the list of failed shows, per-show reasons, and "No longer in the feed" on episodes, in `apple/Shared/LibraryView.swift`, `apple/Shared/ShowView.swift` and `apple/Shared/EpisodeRow.swift` (verified: `RefreshTests` passed; "No longer in the feed" and the failure list with its reason and retry are checked. After review, `LibraryModel` clears a show's refreshing state only when a refresh it started for that show has its outcome)
- [x] T054 [US2] Write UI tests for refreshing one show, refreshing all with some failures, and a retry, using the synthetic feeds from T040, in `apple/KoraUITests/RefreshTests.swift`, with accessibility audits of each state (verified: `RefreshTests` passed (2 tests) with audits of the refreshed show, the failure count and the failure list)

### Storage proof (PR 2, plan policy change 2)

- [x] T055 [P] [US2] Extend `scripts/apple.py`'s source check (and `scripts/test_apple.py`) to reject `UserDefaults`, `@AppStorage`, `@SceneStorage`, `NSUserActivity`, Core Spotlight indexing and Apple's storage frameworks in kora's Swift sources (FR-009, research R11) (verified: `StorageSourceTests` passed; adding `UserDefaults.standard` to `apple/Shared/ShowView.swift` made the source check fail naming that file, and removing it passed)
- [x] T056 [US2] Extend `scripts/apple.py`'s Release check to require the absence of the UI test support from T040, as it does for the fault sentinel (verified: Release checks passed. They also require `kora-library`'s fault message to be absent from every `libkora_ffi.a` and Release app (Revision 2). For that to prove something, `MemoryStore`'s fault panic is now compiled only with the feature: with `--features kora-library/fault-injection` the message was in `libkora_ffi.a`, without it it wasn't)
- [x] T057 [US2] Make `python3 scripts/apple.py test` end with `scripts/trust_scan.py` over the simulator app's container using `apple/KoraUITests/sentinels.txt`, failing on any finding (SC-003), with tests in `scripts/test_trust_scan.py` (verified: `python3 scripts/apple.py test` ended with `Scanned 8 file(s) in <container>: 0 match(es) for 2 sentinel(s).` and "All Apple checks passed."; `test_report_names_the_directory_and_files_read` and `test_ui_test_sentinels_cover_the_synthetic_library` passed)
- [x] T058 [US2] Add `launchMakesNoRequests` to `apple/KoraKit/Tests/KoraKitTests/` and confirm spec 002's launch test still passes (FR-033) (verified: `launchMakesNoRequests` (now also creating and reloading the library) and spec 002's `testLaunchShowsEmptyLibraryWithoutAlerts` passed)
- [x] T059 [US2] Update the [quickstart](quickstart.md) negative checks as each lands, and run them: `std::fs` in `kora-library`, `UserDefaults` in Swift, a non-throwing `Library` method, a synthetic title written into the container (verified: each failed as expected, then passed once undone, leaving nothing in `git diff`: `use std::fs;` in `search.rs` (named the file), `UserDefaults` in `ShowView.swift` (named the file), a non-throwing `show_count` (named `showCount`), and a synthetic title written to the container (`Library/Caches/negative-check.bin: sentinel 1 (UTF-8)`). The quickstart table needed no change)

**Checkpoint**: Stories 1 and 2 pass on both apps; PR 2 is complete.

---

## Phase 5: User Story 3 - Import and export subscriptions (Priority: P1)

**Goal**: Import an OPML file with a summary first; export with a choice about private feeds.

**Independent Test**: Import the 172-show Pocket Casts fixture on both apps, compare
counts, export, close kora, import the export, compare the lists.

### Tests for User Story 3

- [x] T060 [P] [US3] Write `import_adds_new_shows_only`, `bad_opml_changes_nothing`, `export_uses_current_titles_and_addresses`, `private_shows_are_left_out_by_default` and `pocket_casts_round_trip` in `crates/kora-library/tests/subscriptions.rs`, using `crates/kora-feed/tests/fixtures/opml/` (FR-019–FR-022, SC-002) (verified: `cargo test -p kora-library --locked` passed, 5 tests in `tests/subscriptions.rs`)

### Rust (PR 1)

- [x] T061 [US3] Implement the import summary and import in `crates/kora-library/src/subscriptions.rs`: data-model.md `Import summary.new`, `Import summary.already_present` (in the library or repeated in the file) and `Import summary.skipped` with reasons, built from the bytes and never stored; import adds each new entry in file order with the file's title and `NeverRead` (data-model.md `Show.last_refresh`), leaving existing shows untouched (verified: `cargo test -p kora-library --locked` passed)
- [x] T062 [US3] Implement export in `crates/kora-library/src/subscriptions.rs`: shows by title with current title and address, private ones only when chosen, through `kora-feed`'s OPML writer (verified: `cargo test -p kora-library --locked` passed)
- [x] T063 [US3] Add import to the generator in `crates/kora-library/tests/common/model.rs`, then run T060 and T019 (verified: `generated_sequences_match_the_model` passed)

### Boundary and KoraKit (PR 3)

- [x] T064 [US3] Export `read_import`, `import_shows`, `private_export_titles` and `export_subscriptions` with `ImportSummary` in `crates/kora-ffi/src/library.rs`; refuse files over 10 MiB with `OpmlTooLarge` (data-model.md Limits, OPML file size); test in `crates/kora-ffi/tests/library.rs` (verified: `cargo test -p kora-ffi --locked` passed, with `import_summary_changes_nothing_then_import_adds`, `export_round_trips_and_leaves_private_shows_out_by_default`, `oversized_opml_is_refused_and_changes_nothing` and `bad_opml_is_its_category`; `tests/boundary.rs` lists the four exports)
- [x] T065 [P] [US3] Write KoraKit tests `summaryMakesNoRequests`, `importedShowsAreRead` (feeds read four at a time after confirming, D8), `oversizedFileIsRefusedBeforeReading` and `temporaryFilesAreRemoved` in `apple/KoraKit/Tests/KoraKitTests/` (verified: the four, with `failedShowsStayWithTheirReason` and `exportLeavesPrivateShowsOutUnlessChosen`, pass in `ImportExportTests.swift`; written alongside T066 rather than first, so checked by mutation: removing the size check fails `oversizedFileIsRefusedBeforeReading`)
- [x] T066 [US3] Implement import and export in `apple/KoraKit/Sources/KoraKit/LibraryService.swift` and `LibraryModel.swift`: check the size before reading, read once into memory, keep no copy or bookmark, hand confirmed imports to `RefreshCoordinator`, and empty kora's temporary directory after saving, cancelling or failing, and at launch, until T065 passes (verified: KoraKit's 87 tests passed on the Mac and the iPhone simulator in `python3 scripts/apple.py test`)

### Screens (PR 3)

- [x] T067 [US3] Add the import flow in `apple/Shared/ImportView.swift`: the system file picker (OPML and XML), the summary sheet with counts, titles and reasons, the notice before confirming, progress that can be stopped, and failed shows kept with their reason (verified: UI test `testImportShowsSummaryFirst` passed; the toolbar's Cancel and Import are symbols, plan Revision 5)
- [x] T068 [US3] Add the export flow in `apple/Shared/ExportView.swift`: the private-feeds choice with the exact wording and **Leave them out** as default, then the system save dialog with the name `kora subscriptions.opml` (verified: UI test `testPrivateExportChoice` passed; the save dialog itself is quickstart check 3)
- [x] T069 [US3] Add import and export to the **+** and **…** menus on iPhone and the **+** and File menus on Mac, in `apple/Shared/LibraryView.swift` and `apple/KoraMac/KoraMacApp.swift` (verified: both apps build in `python3 scripts/apple.py test`; Mac File menu ⇧⌘I and ⇧⌘E)
- [x] T070 [US3] Add the "Export your subscriptions" link to the notice in `apple/Shared/SavedNotice.swift` (verified: `testPrivateExportChoice` opens the choice from the link; its touch target passes the audit)
- [x] T071 [US3] Grant the Mac app read and write access to user-selected files in `apple/KoraMac/KoraMac.entitlements` (plan policy change 3) and confirm with `python3 scripts/apple.py build` (verified: `python3 scripts/apple.py build` and the unsigned Release build of KoraMac passed)
- [x] T072 [US3] Extend the UI test support in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift` to replace the file picker with a synthetic OPML file (verified: `UITestSupport.subscriptions`; the save dialog is replaced too, plan Revision 5)
- [x] T073 [US3] Write UI tests `testImportShowsSummaryFirst`, `testPrivateExportChoice` and the notice on the import sheet in `apple/KoraUITests/ImportExportTests.swift`, with accessibility audits, and add their sentinels to `apple/KoraUITests/sentinels.txt` (verified: both pass in `python3 scripts/apple.py test`; `KORAUITESTPRIVATE01` added to `sentinels.txt` and `markers.txt`, and the storage scan and kafkade-scan passed; the summary's audit leaves out Dynamic Type, plan Revision 5)
- [ ] T074 [US3] Verify research R9's unverified leftover: after an export and a cancelled export on the simulator and on the Mac, run `scripts/trust_scan.py` over the containers; if a copy exists outside the temporary directory, switch the export to write directly to the chosen location and record the finding in plan.md § Revisions (pending the maintainer: the UI tests replace the save dialog, so this needs the real dialog by hand)
- [ ] T075 [US3] Run [quickstart.md](quickstart.md) manual checks 2 and 3 on iPhone and Mac and record the results in plan.md's Verification table (pending the maintainer, on devices)
- [x] T076 [US3] Record #77's evidence (FR-018–FR-023, SC-002, add by address) in plan.md's Verification table, ready for the maintainer to close #77 (verified: FR-018 to FR-023 and SC-002 rows record the automated evidence; add by address was recorded in PR 2. #77 also needs T074 and T075 before the maintainer closes it)

**Checkpoint**: Story 3 passes on both apps; PR 3 is complete.

---

## Phase 6: User Story 4 - Up Next and played state (Priority: P2)

**Goal**: Build and reorder Up Next by hand; mark episodes played or unplayed.

**Independent Test**: On both apps, build a queue from two shows, reorder it with
touch, keyboard and VoiceOver, mark episodes played and unplayed, compare the order.

### Tests for User Story 4

- [x] T077 [P] [US4] Write `queue_actions_table`, `played_actions_table`, `refresh_and_import_leave_up_next_alone` and `actions_produce_adr_013_operations` in `crates/kora-library/tests/rules.rs`, one case per row of [contracts/library-rules.md](contracts/library-rules.md) § Up Next and the played rows of § Played state and progress (FR-024–FR-026, FR-031) (verified: `cargo test -p kora-library --locked` passed)

### Rust (PR 1)

- [x] T078 [US4] Implement fractional index strings in `crates/kora-library/src/queue.rs` (ADR-013): insert first, insert last, and move before an entry or to the end changing only that entry's data-model.md `Up Next entry.index` (verified: `cargo test -p kora-library --locked` passed, including `queue::tests`)
- [x] T079 [US4] Implement play next, add to end, move and remove in `crates/kora-library/src/queue.rs` as `QueueInsert`, `QueueMove` and `QueueRemove` (research R5), with at most one entry per episode (data-model.md `Up Next entry.episode`, `Up Next entry.member`) and order by index, then episode ID (verified: `cargo test -p kora-library --locked` passed)
- [x] T080 [US4] Implement mark played (`MarkPlayed`, then `QueueRemove` if queued) and mark unplayed (`MarkUnplayed`, then `Seek` to 0) in `crates/kora-library/src/listening.rs`, using data-model.md `Listening state.played` and `Listening state.seek` (verified: `cargo test -p kora-library --locked` passed)
- [x] T081 [US4] Add queue and played actions to the generator in `crates/kora-library/tests/common/model.rs`, then run T077 and T019 (verified: `generated_sequences_match_the_model` passed)

### Boundary and KoraKit (PR 4)

- [x] T082 [US4] Export `up_next`, `play_next`, `add_to_end`, `move_up_next`, `remove_from_up_next`, `mark_played` and `mark_unplayed` with `UpNextItem` in `crates/kora-ffi/src/library.rs`, tested in `crates/kora-ffi/tests/library.rs` (verified: written first, failing to compile without the exports; then `cargo test -p kora-ffi --locked` passed with `up_next_actions_follow_the_queue_rules`, `played_actions_leave_up_next_and_start_again`, `queue_and_played_actions_need_a_known_episode` and `removing_a_show_empties_its_up_next_entries`; `listening_actions_are_not_exported` lists the new exports. `up_next` returns `EpisodeItem`s, plan.md Revision 6 (proposed))
- [x] T083 [P] [US4] Add KoraKit tests for the queue and played actions and reloads in `apple/KoraKit/Tests/KoraKitTests/LibraryModelTests.swift`, then implement them in `apple/KoraKit/Sources/KoraKit/LibraryModel.swift` and `LibraryService.swift` (verified: `queueActionsReload` and `playedActionsReload` passed in KoraKit's 93 tests on the Mac and 88 on the iPhone simulator, in `python3 scripts/apple.py test`; Move Up and Move Down are `moveUp` and `moveDown`, and a drag is `move(fromOffsets:toOffset:)`)

### Screens (PR 4)

- [x] T084 [US4] Add `apple/Shared/UpNextView.swift`: the notice, the queue, an empty state, drag to reorder, "Move up" and "Move down" accessibility actions, and remove (verified: `testBuildAndReorderUpNext` passed with audits of Up Next; drag to reorder in edit mode, Move Up and Move Down as VoiceOver actions and in the context menu, a swipe to remove, and "Up Next is empty". No notice on Up Next: spec 006 shows it on Library only, plan.md Revision 6 (proposed))
- [x] T085 [US4] Add Play next, Add to end and Mark played or unplayed to episode context menus and swipe actions in `apple/Shared/EpisodeRow.swift`, and the Episode menu with ⌥⌘↑ and ⌥⌘↓ on Mac in `apple/KoraMac/KoraMacApp.swift`; no control plays audio (FR-030) (verified: `testBuildAndReorderUpNext` and `testMarkPlayedAndUnplayed` use the context menu and both swipes; the Mac's Episode menu and ⌥⌘↑ and ⌥⌘↓ build in Debug and Release and are quickstart check 6. No playback framework or call in `crates/kora-library`, `crates/kora-ffi`, `crates/kora-store` or `apple/` outside the trust lab (FR-030))
- [x] T086 [US4] Add the iPhone tabs (Library, Up Next) in `apple/Kora/KoraApp.swift` and Up Next as the first sidebar item on Mac in `apple/KoraMac/KoraMacApp.swift` (D1) (verified: the UI tests use the Library and Up Next tabs; the Mac sidebar lists Up Next first, built in Debug and Release, and is quickstart check 6)
- [x] T087 [US4] Write UI tests `testBuildAndReorderUpNext` (touch and the accessibility move actions), `testMarkPlayedAndUnplayed` and `testNoticeIsShown` on Up Next in `apple/KoraUITests/UpNextTests.swift`, with accessibility audits (verified: `testBuildAndReorderUpNext` and `testMarkPlayedAndUnplayed` passed with audits; `testNoticeIsShown` on Up Next doesn't apply, plan.md Revision 6 (proposed))

**Checkpoint**: Story 4 passes on both apps.

---

## Phase 7: User Story 5 - Resume where you stopped (Priority: P2)

**Goal**: The shared rules for progress, seek, finishing and starting again, and how
progress looks. No player (D3).

**Independent Test**: Run the table of listening sequences through the rules and
compare position and played state; show the resulting states using test data.

### Tests for User Story 5

- [x] T088 [P] [US5] Write `progress_and_seek_table`, `finishing_rule_table` (60-minute episode finishes from 59:30, 4-minute from 3:48, unknown length never finishes) and `starting_a_played_episode_begins_again` in `crates/kora-library/tests/rules.rs` (FR-027–FR-029) (verified: `cargo test -p kora-library --locked` passed)

### Rust (PR 1)

- [x] T089 [US5] Implement progress (`Advance`, keeping the furthest since the last seek), seek (`Seek` in either direction), stop, finish and start in `crates/kora-library/src/listening.rs`, using data-model.md `Listening state.seek`, `Listening state.furthest` and `Listening state.played`, and the finishing limit in data-model.md Limits (the shorter of 30 seconds and 5% of the length reported by the player) (verified: `cargo test -p kora-library --locked` passed)
- [x] T090 [US5] Add progress, seek, stop and start to the generator in `crates/kora-library/tests/common/model.rs`, then run T088 and T019 (verified: `generated_sequences_match_the_model` passed)
- [x] T091 [US5] Keep progress, seek, stop, finish and start unexported from `crates/kora-ffi/src/library.rs` until #79 (research R6), and add a check in `crates/kora-ffi/tests/boundary.rs` that the generated bindings have no such method (verified: `listening_actions_are_not_exported` passed; it reads the `#[uniffi::export]` items the bindings are generated from)

### Screens (PR 4)

- [x] T092 [US5] Show position and time left in `apple/Shared/EpisodeRow.swift` and `apple/Shared/UpNextView.swift`: time left hidden when the duration is unknown or the result isn't above zero, status in words (verified: `positionIsWritten` passed: "At [position] · [time] left", with no time left when the duration is unknown or nothing is left, and nothing unless in progress)
- [x] T093 [US5] Extend `apple/KoraUITests/UpNextTests.swift` with a test that the named episode from the UI test support shows "In progress" and its time left, and that no control suggests playback works (verified: `testProgressShowsWithoutPlayback` passed: the named episode shows "In progress", where it stopped and its time left in Up Next, and no button or text reads Play, Pause or Resume)

**Checkpoint**: Story 5's rules pass in Rust, and progress displays on both apps.

---

## Phase 8: User Story 6 - Search the library (Priority: P2)

**Goal**: Find shows and episodes by title, ignoring capitals and accents, with no network.

**Independent Test**: With a large test library and networking disabled, search known
titles with different capitals and accents and compare results.

### Tests for User Story 6

- [x] T094 [P] [US6] Write `search_folds_case_and_accents` in `crates/kora-library/tests/search.rs`: separate show and episode groups, at most 200 episodes with the total (data-model.md Limits, episodes listed in a search), and text of only spaces or symbols returning no error (FR-032) (verified: `cargo test -p kora-library --locked` passed)

### Rust (PR 1)

- [x] T095 [US6] Implement search in `crates/kora-library/src/search.rs` and `MemoryStore::search` in `crates/kora-library/src/memory.rs` as a folded substring match over show and episode titles, until T094 passes (verified: `cargo test -p kora-library --locked` passed)

### Boundary and KoraKit (PR 4)

- [x] T096 [US6] Export `search` with `SearchResults` in `crates/kora-ffi/src/library.rs`, tested in `crates/kora-ffi/tests/library.rs` (verified: `search_folds_case_and_accents_and_groups_results` passed in `cargo test -p kora-ffi --locked`)
- [x] T097 [P] [US6] Add `searchMakesNoRequests` to `apple/KoraKit/Tests/KoraKitTests/`, and make sure search terms are never kept in `LibraryModel` (verified: `searchMakesNoRequests` passed: no request, the library's revision unchanged, and no search text in the model's stored properties)

### Screens (PR 4)

- [x] T098 [US6] Add search in `apple/Shared/SearchView.swift`: the field at the top of Library on iPhone and in the toolbar on Mac, without autocorrection; grouped results with the same actions as the library; "No matches in your library" (verified: `testSearchFoldsCaseAndAccents` passed on iPhone; the Mac's toolbar field builds in Debug and Release and is quickstart check 6. The field's prompt is "Search": "Search your library" failed every Library audit, clipped at large Dynamic Type sizes)
- [x] T099 [US6] Write a UI search test in `apple/KoraUITests/SearchTests.swift` with an accessibility audit, and add its search terms to `apple/KoraUITests/sentinels.txt` (verified: `testSearchFoldsCaseAndAccents` passed with audits that skip only the system Clear text button's hit area, plan.md Revision 6 (proposed); `KORAUITESTSEARCH01` is in `sentinels.txt`, and the storage scans after `python3 scripts/apple.py test` found 0 matches for 4 sentinels)
- [x] T100 [US6] Add the large synthetic library (200 shows, 50,000 episodes) to the Debug UI test support in `apple/KoraKit/Sources/KoraKit/UITestSupport.swift` for quickstart manual check 10 (verified: `largeLibraryIsTwoHundredShowsOf250Episodes` passed; launched with `--kora-ui-test-support --kora-ui-test-large-library`, importing from the **+** menu reads 200 shows of 250 episodes each. The timings are quickstart check 10, for the maintainer)

**Checkpoint**: Stories 1–6 pass on both apps; Stage 1 is complete. #78 stays open for Stage 2.

---

## Phase 9: Polish & Cross-Cutting Concerns

- [x] T101 Update `AGENTS.md` ("Active code today"), `PRODUCT.md` and `docs/release-alpha.md` (R-02, R-03, R-06 status) to describe the in-memory library accurately, without claiming saving (plan policy change 5) (PR 2 part done: AGENTS.md, PRODUCT.md, README.md, and `docs/release-alpha.md`'s status, R-02 and R-03 describe add, browse, refresh and remove in a library held in memory and forgotten on close; PR 3 adds import and export to them and to R-02; PR 4 adds search and Up Next and played state to AGENTS.md, PRODUCT.md and README.md, search to R-03, and Up Next, played state and progress display to R-06, each gate still pending) (verified: every PR's part is in; spec 006 since saves the library, and the documents say so; `npx --no-install markdownlint-cli2@0.24.2` passed)
- [x] T102 [P] Note in spec 002's contract `specs/002-apple-foundation/contracts/kora-ffi.md` that ADR-017 amends "exports hold no state" and that the preview now accepts `http` (verified: note added above its rules, which stay as accepted; `npx --no-install markdownlint-cli2@0.24.2` passed)
- [x] T103 [P] Add `Unreleased` entries to `CHANGELOG.md` for the in-memory library, add by address, refresh, import and export, Up Next, played state, progress display and search, each saying nothing is saved yet (PR 2 part done: the library with add and browse, remove, refresh, and `http` addresses tried over `https`; PR 3: import and export; PR 4: Up Next, played state, progress display and search. Spec 006 now saves the library, so no entry says nothing is saved) (verified: `npx --no-install markdownlint-cli2@0.24.2` passed)
- [ ] T104 Run [quickstart.md](quickstart.md) manual checks 1 and 4–10 on iPhone and Mac and record device, OS, build and results
- [ ] T105 Run every check in `AGENTS.md` § Changes and checks, including `python3 scripts/apple.py test` (it ends with the storage scan), and `npx --no-install markdownlint-cli2@0.24.2` (PR 4: `cargo fmt --all -- --check`, both `cargo test --workspace` runs (303 and 304 tests), `cargo clippy … -D warnings`, `cargo build`, `python3 scripts/check-boundaries.py`, `python3 -m unittest discover -s scripts` (65 tests), `python3 scripts/apple.py test` ("All Apple checks passed."), `cargo deny check`, `actionlint` and markdownlint passed; `zizmor` isn't installed on this Mac and no workflow changed, so it stays open for CI)

## Dependencies & Execution Order

### Phase dependencies

- **Setup (Phase 1)** → **Foundational (Phase 2)** → stories.
- **Rust tasks of every story (PR 1)** need only Phase 2. They can run in any order
  and together, each adding its actions to the shared generator (T019).
- **Screens and boundary**: US1 first (PR 2 adds the `Library` object and test
  support), then US2 (same PR). US3 needs US1's screens (PR 3). US4, US5 and US6
  need US1's screens and the tabs from T086 (PR 4).
- **Polish (Phase 9)**: after the stories each PR delivers; T101–T103 grow with each PR.

### Within each story

- Tests first, failing; then Rust; then boundary; then KoraKit; then screens; then
  UI tests.
- Tasks that touch `crates/kora-library/tests/common/model.rs`,
  `crates/kora-ffi/src/library.rs`, `apple/KoraMac/KoraMacApp.swift` or
  `apple/KoraKit/Sources/KoraKit/UITestSupport.swift` run one at a time.

### Parallel opportunities

- Phase 2: T006–T008 together; T009–T011 and T017 together.
- PR 1: the story test tasks T023, T042, T060, T077, T088 and T094 together; then
  each story's Rust implementation in its own file (`refresh.rs`, `subscriptions.rs`,
  `queue.rs`, `listening.rs`, `search.rs`).
- PR 2: T030, T032, T034, T035, T036, T049, T051 and T055.
- PR 3: T065 alongside T064.

## Parallel Example: User Story 1

```bash
Task: "Write rule tests in crates/kora-library/tests/rules.rs (T023)"
Task: "Write Library boundary tests in crates/kora-ffi/tests/library.rs (T024)"
Task: "Add the notice view in apple/Shared/SavedNotice.swift (T035)"
Task: "Add the initials tile and episode row (T036)"
```

## Implementation Strategy

### MVP first

1. Phases 1–2, then the Rust tasks of every story: PR 1 (D11).
2. Story 1's boundary, KoraKit and screens, then Story 2's: PR 2. Stop and validate
   Stories 1 and 2 on both apps.

### Incremental delivery

1. PR 1: rules, store, suite and sequences; no app change.
2. PR 2: add, browse, remove, refresh, the notice and the storage proof.
3. PR 3: import and export; #77 ready to close.
4. PR 4: tabs, Up Next, played state, progress display and search.
5. Stage 2 (Story 7): tasks added in a plan revision once #82 resumes on
   kafkade-core's shared vault format, #104, #105 and #106 are settled.

## Notes

- No store that writes to disk may exist, even in tests (FR-010).
- No message, log or error may hold a feed address; logs hold no titles, searches or
  listening state (FR-036).
- Never retrieve, play or read a clock inside `kora-library`.
- Use synthetic or public fixtures only; never a private feed.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.

## Phase N+1: Verification and documentation

- [ ] TV01 Fill the plan's Verification table in `specs/004-podcast-library/plan.md` with each command, result, and evidence; Stage 2 rows stay `Blocked: Stage 2 (#82)` (PR 4 rows filled; manual rows stay Pending for the maintainer)
- [x] TV02 Update directly related documentation and the changelog's Unreleased section (T101–T103) (verified: T101 and T103)
- [ ] TV03 Update `docs/release-alpha.md` and #77's and #78's checklists only as far as the evidence supports; Stage 1 alone doesn't satisfy R-03, R-06 or N-03 (PR 4: `docs/release-alpha.md` R-03 and R-06 updated, gates pending; #77's and #78's checklists are the maintainer's to change)
