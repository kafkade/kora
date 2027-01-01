# Implementation Plan: Podcast library, Up Next and resume

**Branch**: `004-podcast-library` | **Date**: 2026-12-25 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/004-podcast-library/spec.md`
(accepted 2026-12-25, decisions D1-D11 as option A)

## Summary

Build the library in memory now, so that encrypted saving can be added without
changing its rules or screens:

- **Rules**: a new Rust crate, `kora-library`, owns shows, episodes, refresh, Up Next,
  played state, resume and search. It reaches data only through a storage trait. Its
  one implementation keeps everything in memory.
- **Boundary**: `kora-ffi` gains one stateful object, `Library`. Spec 002 allowed only
  stateless exports, so this needs a new decision, ADR-017.
- **Apps**: the preview becomes "Add a show". Library, show, import, export, Up Next
  and search screens follow, with a permanent note that nothing is saved.
- **Checks**: guards against any way to save, and a scan of the app's storage after
  the UI tests.

Stage 1 is four pull requests. Stage 2, saving, is only outlined here, because the
shared storage it needs doesn't exist yet.

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned, edition 2024); Swift 6 language mode;
Xcode 26.0 or later; Python 3.11+ for scripts. All unchanged.

**Primary Dependencies**: New direct dependencies: `icu_normalizer` 2 in
`kora-library`, `getrandom` 0.4 in `kora-ffi`. Both are already in `Cargo.lock`
through other packages. No Swift packages.

**Storage**: In memory only. `LibraryStore` is the boundary
([contract](contracts/storage.md)).

**Testing**: `cargo test`, including a store conformance suite and 10,000 generated
sequences; Swift Testing for `KoraKit` on Mac and simulator; XCUITest on iPhone; a
storage scan; manual checks in [quickstart.md](quickstart.md)

**Target Platform**: iPhone on iOS 17.0+, Mac on macOS 14.0+, Apple Silicon.
Unchanged. The Rust crates still build on Linux.

**Project Type**: Native mobile and desktop apps over a shared Rust library

**Performance Goals**: None set. SC-007 records a baseline with 200 shows and 50,000
episodes.

**Constraints**: No saving, no network at launch, `https` only, no logging of
addresses, titles or activity, no playback controls.

**Scale/Scope**: 1 new crate, 1 object with about 20 methods, about 7 screens or
sheets on each app, 4 pull requests

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Pre-research | Post-design |
| --- | --- | --- | --- |
| I. AGENTS.md: Non-negotiable boundaries | Rust owns rules and state; Swift owns screens, network and files. `kora-feed` stays pure. No plaintext library. OPML is the explicit exception. Private addresses are credentials. The trust lab and legacy never reach the apps. | Pass | Pass: [ADR-017](../../docs/adr/017-library-core-and-storage-boundary.md), [R9](research.md#r9-import-and-export-files), [R11](research.md#r11-proving-nothing-is-written) |
| I. AGENTS.md: Changes and checks | Typed boundary, table-driven tests, documented checks, existing CI jobs | Pass | Pass: the new checks run inside existing commands and jobs |
| I. AGENTS.md: Git Policy | Agents stage and propose commits; the maintainer commits and merges | Pass | Pass: the feature lives on `004-podcast-library` |
| II. Product truth and scope | R-02, R-03, R-06, N-03; parts of R-10, N-01, N-02, N-04. Artwork and automatic refresh stay out. | Pass | Pass: neither is assumed to be in the alpha (#107, #108) |
| III. Approval gates | Spec accepted 2026-12-25; plan, ADR-017, tasks and implementation separately | Pass | Pass |
| IV. Evidence over claims | Every FR and SC has a named check. Stage 2 rows are Blocked. | Pass | Pass |
| V. Git and tracker boundaries | Issues only when asked | Pass | Pass: the maintainer asked for the gaps found as issues; #105 to #108 were created |
| VI. Specs are not releases | `Unreleased` changelog entries only | Pass | Pass |

**Policy changes that approving this plan approves** (none is a violation, so
Complexity Tracking is empty):

1. `scripts/check-boundaries.py`: a fourth active package, `kora-library`, with direct
   dependencies `kora-feed` and `icu_normalizer`; `kora-library` and `getrandom` added
   to `kora-ffi`; a new rule rejecting file, network and process access in
   `kora-library` and `kora-ffi`.
2. `scripts/apple.py`: the export check covers methods and constructors; the source
   check rejects saved preferences and state; the Release check covers the test
   support; `test` ends with a storage scan.
3. The Mac app's sandbox gains read and write access to files the user selects.
4. Spec 002's rules that change: exports hold no state (one object now does), and the
   preview refuses `http` (it now tries `https`, D7).
5. Wording in AGENTS.md, PRODUCT.md and `docs/release-alpha.md` about what is active,
   reviewed with the pull request that changes it.

## Project Structure

### Documentation (this feature)

```text
specs/004-podcast-library/
├── spec.md
├── plan.md                  # this file
├── research.md              # Phase 0
├── data-model.md            # Phase 1
├── quickstart.md            # Phase 1
├── contracts/
│   ├── library-rules.md     # what each action does
│   ├── storage.md           # the storage boundary
│   ├── library-boundary.md  # Rust ↔ Swift interface
│   └── screens.md           # places, actions, wording, files
├── checklists/requirements.md
└── tasks.md                 # /speckit-tasks, not created here
docs/adr/017-library-core-and-storage-boundary.md   # Proposed with this plan
```

### Source Code (repository root)

```text
Cargo.toml                         # members += crates/kora-library
crates/kora-feed/src/address.rs    # + secured(); equivalence_key() public
crates/kora-library/
├── Cargo.toml                     # publish = false
├── README.md
├── src/
│   ├── lib.rs                     # Library: actions and queries
│   ├── model.rs                   # shows, episodes, listening state, items
│   ├── change.rs                  # ADR-013 operations, counters, batches
│   ├── store.rs                   # LibraryStore, errors
│   ├── memory.rs                  # MemoryStore
│   ├── refresh.rs                 # requests, matching, moves
│   ├── queue.rs                   # fractional indexes
│   ├── listening.rs               # progress, played, finishing
│   ├── search.rs                  # folding and search
│   └── subscriptions.rs           # import and export
└── tests/                         # rules, refresh, store conformance, sequences
crates/kora-ffi/
├── src/lib.rs                     # errors, preview functions
├── src/library.rs                 # Library object, records, ID source
└── tests/
apple/
├── KoraKit/Sources/KoraKit/       # LibraryService, LibraryModel, RefreshCoordinator,
│                                  # messages, Debug-only UITestSupport
├── KoraKit/Tests/KoraKitTests/
├── Shared/                        # Library, Show, AddShow, Import, Export, UpNext,
│                                  # Search, notice, rows, initials tile
├── Kora/KoraApp.swift             # tabs (PR 4)
├── KoraMac/                       # sidebar, menus, no window restoration; entitlement
└── KoraUITests/                   # journeys, accessibility, sentinels.txt
scripts/                           # policy changes above, with tests
```

**Structure Decision**: One new crate keeps the rules apart from UniFFI and the
parser. The Apple layout from spec 002 is unchanged.

### Delivery (D11 A)

| PR | Content | Done when |
| --- | --- | --- |
| 1 | `kora-library` with every Stage 1 rule, the store and its suite, guard changes, ADR-017 | Rust checks pass. No app change |
| 2 | `Library` object; add, browse, remove, refresh; the notice; `http` handling; storage scan; test support | Stories 1 and 2 pass on both apps |
| 3 | Import and export; the notice's export link | Story 3 passes. #77 is ready for the maintainer to close |
| 4 | Tabs and sidebar entry for Up Next, played state, progress display, search | Stories 4 to 6 pass. Stage 1 done; #78 stays open |
| 5 | Saving (Stage 2) | Planned later, in a revision |

**Stage 2 can be planned when** #82 resumes on `kafkade-core`'s shared vault format
([ADR-016](../../docs/adr/016-shared-vault-format.md); released as v0.2.1 on 2026-12-29), #104's remaining
document updates are done (the licence change itself landed in #111), identities across devices are settled
([#105](https://github.com/kafkade/kora/issues/105)), and the app switcher picture is
decided ([#106](https://github.com/kafkade/kora/issues/106)). It adds an encrypted
`LibraryStore` that passes the same suite, removes the notice, and runs SC-009 to
SC-011.

Issues for work this spec leaves out:
[#107](https://github.com/kafkade/kora/issues/107) (artwork) and
[#108](https://github.com/kafkade/kora/issues/108) (automatic refresh).

## Complexity Tracking

No violations. The policy changes above are explicit approvals, not exceptions to a
principle.

## Architecture decisions

- [ADR-017](../../docs/adr/017-library-core-and-storage-boundary.md) (Proposed): the
  library rules live in `kora-library` over one storage trait, exposed as one stateful
  object whose changes are planned first and committed whole.
- ADR-009 and ADR-013 are used as they are. #105 may amend them before Stage 2.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Nothing is saved, so nothing migrates. Stage 2
  introduces the first saved format with its own version. `kora-feed` only gains
  functions. The preview's `AddressNotHttps` error is removed along with its only
  user.
- **Failure and interruption handling**:

  | Interruption | State left behind |
  | --- | --- |
  | Fault while planning a change | Unchanged library; the next call works |
  | Fault while committing | Library reported unavailable; reopening starts empty (Stage 1) |
  | Retrieval fails, or is stopped | Show unchanged, with a reason if it failed; can be retried |
  | Import stopped | Shows stay, some not read yet |
  | Show removed during its refresh | Result discarded |
  | Export cancelled or failed | No file kept by kora |
  | App closed or ended by the system | Library forgotten, as the notice says |

- **Security boundaries**:
  - Feed addresses cross to Swift only to be retrieved, already wrapped so they can't
    be printed, or in an export the listener asked for.
  - Errors and failure reasons are categories. No text from a feed, file or server is
    in them.
  - The network rules of spec 002 stay: `https` only, no cookies, cache or saved
    credentials, bounded size, time and redirects.
  - The Mac app can read or write only files the listener picks.
  - Private feeds are left out of an export unless chosen, after a warning.
- **Unchanged guarantees**: no telemetry or account; no network request at launch;
  `kora-feed` does no I/O; the trust lab and legacy code stay out of the apps; no
  publishing; **CI Pass** and existing job names.

## Verification *(mandatory)*

Test names are planned; `/speckit-tasks` fixes them. "Rust" is
`cargo test -p kora-library --locked`; "Apple" is `python3 scripts/apple.py test`;
"Manual n" is a step in [quickstart.md](quickstart.md).

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | Apple: UI test `testAddShowFromPreview`; Manual 1 | Pending | |
| FR-002 | Rust: `equivalent_and_previous_addresses_are_one_show` | Pass | `cargo test -p kora-library --locked`: `equivalent_and_previous_addresses_are_one_show` passed (2026-12-28, PR 1) |
| FR-003 | Rust: `ids_come_from_the_caller`; `cargo test -p kora-ffi --locked` `preview_allocates_nothing` | Pass | `ids_come_from_the_caller` (PR 1) and `preview_allocates_nothing` passed (2026-12-28, PR 2) |
| FR-004 | Rust: `refresh_never_touches_listening_state` | Pass | `refresh_never_touches_listening_state` passed (2026-12-28, PR 1) |
| FR-005 | Rust: `shows_and_episodes_are_ordered`; Apple: `episodeStatusIsWritten` | Pass | `shows_and_episodes_are_ordered` (PR 1) and `episodeStatusIsWritten` passed; `python3 scripts/apple.py test` passed (2026-12-28, PR 2) |
| FR-006 | Rust: `removing_a_show_removes_everything`; Apple: UI test `testRemoveShowAsksFirst` | Pass | `removing_a_show_removes_everything` (PR 1) and UI test `testRemoveShowAsksFirst` passed (2026-12-28, PR 2) |
| FR-007 | Rust: `late_refresh_cannot_restore_a_show`; generated sequences | Pass | `late_refresh_cannot_restore_a_show` and `generated_sequences_match_the_model` passed (2026-12-28, PR 1) |
| FR-008 | Apple: UI test `testNoticeIsShown` on Library, Up Next, add and import; Manual 1 | Pending: Manual 1 | Import: UI test `testImportShowsSummaryFirst` finds the notice on the import summary before confirming (2026-12-31, PR 3). Spec 006's notice replaces this one, on Library only: `testNoticeIsShown` passed there; Up Next has none (Revision 6, proposed) (2026-12-31, PR 4) |
| FR-009 | Apple: source check and storage scan; Manual 9 | Pending: Manual 9 | `python3 scripts/apple.py test` passed: the source check, and three storage scans of the simulator container (0 matches for 4 sentinels each, including the search term) and kafkade-scan; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1 (2026-12-31, PR 4) |
| FR-010 | `python3 scripts/check-boundaries.py`; `python3 -m unittest discover -s scripts` | Pass | `python3 scripts/check-boundaries.py` passed; `python3 -m unittest discover -s scripts` passed, 39 tests (2026-12-28, PR 2) |
| FR-011 | Apple: `refreshesOneShowOrAll`, `nothingRefreshesUnasked` | Pass | `refreshesOneShowOrAll` and `nothingRefreshesUnasked` passed (2026-12-28, PR 2) |
| FR-012 | Rust: `refresh_fixtures_keep_identity_and_state` | Pass | `refresh_fixtures_keep_identity_and_state` passed over all 10 pairs in `crates/kora-feed/tests/fixtures/refresh/` (2026-12-28, PR 1) |
| FR-013 | Rust: `missing_episodes_stay_and_return` | Pass | `missing_episodes_stay_and_return` passed (2026-12-28, PR 1) |
| FR-014 | Rust: `failed_refresh_changes_only_the_reason`; Apple: `failureMessagesNeverContainAddress` | Pass | `failed_refresh_changes_only_the_reason` (PR 1) and `failureMessagesNeverContainAddress` passed (2026-12-28, PR 2) |
| FR-015 | Apple: `retrievesAtMostFourAtOnce`, `stopsAndContinuesPastFailures` | Pass | `retrievesAtMostFourAtOnce` and `stopsAndContinuesPastFailures` passed (2026-12-28, PR 2) |
| FR-016 | Rust: `announced_address_table`; Apple: `followsOneMovePerRefresh` | Pass | `announced_address_table` (PR 1) and `followsOneMovePerRefresh` passed (2026-12-28, PR 2) |
| FR-017 | `cargo test -p kora-feed --locked` `secured_addresses`; Apple: `insecureAddressesAreRetrievedSecurely` and spec 002's transport tests | Pass | `secured_addresses` (PR 1), `insecureAddressesAreRetrievedSecurely` and spec 002's `FeedPreviewServiceTests` passed (2026-12-28, PR 2) |
| FR-018 | Apple: UI test `testImportShowsSummaryFirst`; `summaryMakesNoRequests`; Manual 2 | Pending: Manual 2 | UI test `testImportShowsSummaryFirst` (summary and notice before anything changes) and `summaryMakesNoRequests` passed; `python3 scripts/apple.py test` passed (2026-12-31, PR 3) |
| FR-019 | Rust: `import_adds_new_shows_only`; Apple: `importedShowsAreRead` | Pass | `import_adds_new_shows_only` (PR 1), `cargo test -p kora-ffi --locked` `import_summary_changes_nothing_then_import_adds`, and `importedShowsAreRead` (at most four feeds at once, D8) passed (2026-12-31, PR 3) |
| FR-020 | Rust: `bad_opml_changes_nothing`; Apple: `oversizedFileIsRefusedBeforeReading` | Pass | `bad_opml_changes_nothing` (PR 1), `kora-ffi`'s `oversized_opml_is_refused_and_changes_nothing` and `bad_opml_is_its_category`, and `oversizedFileIsRefusedBeforeReading` passed; removing the size check makes the last fail (2026-12-31, PR 3) |
| FR-021 | Rust: `export_uses_current_titles_and_addresses`; Manual 2 | Pending: Manual 2 | `export_uses_current_titles_and_addresses` (PR 1) and `kora-ffi`'s `export_round_trips_and_leaves_private_shows_out_by_default` passed (2026-12-31, PR 3) |
| FR-022 | Rust: `private_shows_are_left_out_by_default`; Apple: UI test `testPrivateExportChoice`; Manual 3 | Pending: Manual 3 | `private_shows_are_left_out_by_default` (PR 1), `exportLeavesPrivateShowsOutUnlessChosen` and UI test `testPrivateExportChoice` (the wording, Leave Them Out as default, Include Them, Cancel) passed (2026-12-31, PR 3) |
| FR-023 | Apple: `temporaryFilesAreRemoved`, storage scan; Manual 9 | Pending: T074, Manual 9 | `temporaryFilesAreRemoved` passed; the storage scan and kafkade-scan of the simulator container passed, including the private test address's token (2026-12-31, PR 3). The save dialog's leftovers (research R9) need T074 on a device |
| FR-024 | Rust: `queue_actions_table`; Apple: UI test `testBuildAndReorderUpNext` | Pass | `queue_actions_table` (PR 1); `kora-ffi`'s `up_next_actions_follow_the_queue_rules`, KoraKit's `queueActionsReload` and UI test `testBuildAndReorderUpNext` (context menu, swipe, Move Up and Move Down, drag, remove) passed; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1 (2026-12-31, PR 4) |
| FR-025 | Rust: `refresh_and_import_leave_up_next_alone`; generated sequences | Pass | `refresh_and_import_leave_up_next_alone` and `generated_sequences_match_the_model` passed (2026-12-28, PR 1; again 2026-12-31, PR 4) |
| FR-026 | Rust: `played_actions_table`; Apple: UI test `testMarkPlayedAndUnplayed` | Pass | `played_actions_table` (PR 1); `kora-ffi`'s `played_actions_leave_up_next_and_start_again`, KoraKit's `playedActionsReload` and UI test `testMarkPlayedAndUnplayed` passed; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1 (2026-12-31, PR 4) |
| FR-027 | Rust: `progress_and_seek_table` | Pass | `progress_and_seek_table` passed (2026-12-28, PR 1) |
| FR-028 | Rust: `finishing_rule_table` | Pass | `finishing_rule_table` passed (2026-12-28, PR 1) |
| FR-029 | Rust: `starting_a_played_episode_begins_again` | Pass | `starting_a_played_episode_begins_again` passed (2026-12-28, PR 1) |
| FR-030 | Review: no playback type or call in `kora-library`, `kora-ffi` or `apple/` | Pass | No AVFoundation, AVPlayer, AVAudio, MediaPlayer, Now Playing, remote command, CPAL, rodio or symphonia in `crates/kora-library`, `crates/kora-ffi`, `crates/kora-store` or `apple/` outside the trust lab; `listening_actions_are_not_exported` and UI test `testProgressShowsWithoutPlayback` (no Play, Pause or Resume) passed (2026-12-31, PR 4) |
| FR-031 | Rust: `actions_produce_adr_013_operations` | Pass | `actions_produce_adr_013_operations` passed (2026-12-28, PR 1) |
| FR-032 | Rust: `search_folds_case_and_accents`; Apple: `searchMakesNoRequests`; Manual 4 | Pending: Manual 4 | `search_folds_case_and_accents` (PR 1); `kora-ffi`'s `search_folds_case_and_accents_and_groups_results`, KoraKit's `searchMakesNoRequests` and UI test `testSearchFoldsCaseAndAccents` passed; macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1 (2026-12-31, PR 4) |
| FR-033 | Apple: `launchMakesNoRequests`; Manual 5 | Pending: Manual 5 | `launchMakesNoRequests` passed in `python3 scripts/apple.py test` (2026-12-31, PR 4) |
| FR-034 | Apple: UI accessibility audits of every screen and state (contrast excluded until #86); Manual 6, 7, 8 | Pending: Manual 6, 7, 8 | Every UI test's audits passed, 23 tests, including Up Next (empty and full), the show with queued and played episodes, and search results and no results (Revision 6 item 4); macOS 27.3.1, Xcode 27.3, the `kora tests` iPhone Simulator (iOS 27.0), Rust 1.100.1 (2026-12-31, PR 4) |
| FR-035 | Manual 6 and 7, against the [actions table](contracts/screens.md#actions) | Pending | |
| FR-036 | `cargo test -p kora-ffi --locked` `errors_carry_no_text`; Apple: source check, `feedRequestRedactsAddress` | Pass | `errors_carry_no_text` (both `kora-ffi` suites), the Apple source check and `feedRequestRedactsAddress` passed (2026-12-28, PR 2) |
| FR-037 | The encrypted store passes the conformance suite; storage scan | Blocked: Stage 2 (#82) | |
| FR-038 | Reopening test over the encrypted store | Blocked: Stage 2 (#82) | |
| FR-039 | Abrupt-stop test | Blocked: Stage 2 (#82) | |
| FR-040 | Wrong-key, locked and damaged library tests | Blocked: Stage 2 (#82) | |
| FR-041 | #105 closed, with its ADR accepted, before PR 5 | Blocked: Stage 2 (#82) | |
| SC-001 | Rust: `refresh_fixtures_keep_identity_and_state`, `unchanged_feed_writes_nothing` | Pass | `refresh_fixtures_keep_identity_and_state` and `unchanged_feed_writes_nothing` passed (2026-12-28, PR 1) |
| SC-002 | Rust: `pocket_casts_round_trip`; Manual 2 | Pending: Manual 2 | `pocket_casts_round_trip` (PR 1) and `kora-ffi`'s `export_round_trips_and_leaves_private_shows_out_by_default` (172 shows in, 173 back out) passed (2026-12-31, PR 3) |
| SC-003 | Apple: storage scan after the scripted UI session; Manual 9 | Pending: Manual 9 | Three storage scans of the simulator container after the UI tests: 0 matches for 4 sentinels each (2026-12-31, PR 4) |
| SC-004 | Rust: `generated_sequences_match_the_model` (10,000 seeds) | Pass | `generated_sequences_match_the_model` passed: 10,000 seeds, every tenth up to 200 actions and the rest up to 50, compared after every action (2026-12-28, PR 1) |
| SC-005 | Apple: `requestsGoOnlyToTheShowsInvolved`; Manual 5 | Pending | |
| SC-006 | Apple: UI accessibility audits; Manual 6 and 7 | Pending: Manual 6 and 7 | As FR-034 (2026-12-31, PR 4) |
| SC-007 | Manual 10 | Pending: Manual 10 | The Debug build's large synthetic library exists: `--kora-ui-test-large-library`, then import from the **+** menu (`largeLibraryIsTwoHundredShowsOf250Episodes` passed, 2026-12-31, PR 4) |
| SC-008 | Manual 1, with a person new to kora | Pending | |
| SC-009 | Offline reopening on both apps | Blocked: Stage 2 (#82) | |
| SC-010 | At least 1,000 abrupt stops | Blocked: Stage 2 (#82) | |
| SC-011 | Storage scan including journals and temporary files | Blocked: Stage 2 (#82) | |

## Revisions

<!-- Append approved changes to the plan here instead of rewriting it. -->

### Reconciliation before acceptance (2026-12-28, agent; not an approval)

`main` moved on after this plan was drafted. Changed to match, with no change to
the design:

1. The library decision is now **ADR-017**
   (`docs/adr/017-library-core-and-storage-boundary.md`): `main` accepted a
   different ADR-016, the shared kafkade vault format, on 2026-12-26.
2. Stage 2's prerequisites name the shared vault format (ADR-016) and say what is
   left of #104: its licence item landed in #111 and its release-contract item in
   spec 005; the other document updates are still open.
3. The branch is `004-podcast-library`, and the constitution row checks the Git
   Policy that replaced "Git and remote policy" (#112). The spec's branch line was
   updated to match; nothing else in the accepted spec changed.

Before implementing, merge `main` into `004-podcast-library`. `docs/adr/README.md`
will conflict: keep both the ADR-016 (shared vault format) and ADR-017 rows.

### Revision 1 (accepted 2026-12-28)

The maintainer reported that `kafkade-core` has a release (v0.2.1), so Stage 2's
prerequisite now names it; #82 must still resume. No change to Stage 1.

### Revision 2 (accepted 2026-12-28)

`kora-library` gains an opt-in `fault-injection` feature, as `kora-ffi` already has.
It adds `MemoryStore::fault_next_commit()`, so the store conformance suite can fault
a store inside its own commit and prove guarantee 6 (closed failure) for each store,
not for a wrapper around it. Without the feature, that one test is ignored with its
reason; `cargo test --workspace --all-features` runs it. PR 2 must not enable the
feature in app builds; `apple.py`'s Release check should treat it like `kora-ffi`'s
fault sentinel.

### Revision 3 (proposed 2026-12-28 by the agent, not accepted)

PR 2 found that `contracts/library-boundary.md` lists `RefreshOutcome` as
`Updated` or `Discarded`, but `kora-library`'s `complete_refresh` has a third
result: the retrieved bytes aren't a readable feed, so the show's reason is
recorded and nothing else changes. Neither listed form fits it: `Updated` would
count a failure as a success, and an error would break the rule that an error
leaves the library unchanged. PR 2's `kora-ffi` therefore adds
`Failed { reason }` to `RefreshOutcome`, and `RefreshCoordinator` counts it as a
failed refresh (or, for an announced address, as a move that didn't happen).
Proposed change: add `Failed(reason)` to the contract's `RefreshOutcome` row.
No other design change.

PR 2 also compiles `MemoryStore`'s fault panic only with `kora-library`'s
`fault-injection` feature (Revision 2), so the Release check can look for its
message; before, the message was in every Debug library even though it could
never fire.

### Revision 4 (from spec 006 decision D1 A, 2026-12-29)

Spec 006 (encrypted library storage, #82), accepted by the maintainer with D1 A,
replaces this spec's Stage 2. Story 7, FR-037 to FR-041 and SC-009 to SC-011 are
specified, planned and verified there
([spec 006](../006-encrypted-library-storage/spec.md)); this plan's Stage 2
Verification rows (SC-009 to SC-011) are recorded in spec 006's plan instead.
FR-041, settling D10's identity question before any build saves, continues as
spec 006's FR-017, which gates its PR 3 on #105.

### Revision 5 (accepted 2026-12-31)

PR 3 (import and export) differs from the plan in four small ways; no design
change:

1. The Debug UI test support replaces the system save dialog as well as the file
   picker (T072 named only the picker): after the private-feeds choice, a
   Debug-only label on Library names it ("Left out private shows" or "Included
   private shows"). The save dialog itself, and research R9's leftover check
   (T074), stay manual (quickstart checks 2, 3 and 9).
2. With this SDK, SwiftUI's save dialog offers its cancellation callback only for
   its newer document type, so the export empties kora's temporary folder
   whenever the dialog closes (saved, cancelled or failed) through its
   presentation binding, rather than in a separate cancellation callback.
3. The import summary's **Cancel** and **Import** buttons are symbols with those
   names, as on Add Show: navigation bar text doesn't grow with Dynamic Type.
4. The import summary's accessibility audit leaves out Dynamic Type. Once the
   audit enlarges the text, the summary is longer than the sheet, and the audit
   flags whichever text the sheet's edge cuts (a different one each run).
   Quickstart check 8 covers the largest text on that sheet.

Two follow-ons, so neither spec drops them:

- The unsubscribe marker and the operation log that this spec's data model
  planned for Stage 2 aren't stored by spec 006; they move to sync (#83), as a
  later migration step ([spec 006 research R4](../006-encrypted-library-storage/research.md#r4-koras-schema-and-the-seven-guarantees)).
- Spec 006 replaces FR-008's "nothing is saved" notice with one that says where
  the library is kept. Whichever of this spec's PR 3 (OPML import and export) and
  spec 006's PR 3 merges second adds the export sentence to that notice, with its
  test ([spec 006 research R19](../006-encrypted-library-storage/research.md#r19-backends-release-checks-and-evidence-gates-c2-f11-f9-b1-f10)).

### Revision 6 (proposed 2026-12-31 by the agent, not accepted)

PR 4 (Up Next, played state, progress display and search) differs from the
plan in five small ways; no design change:

1. **No notice on Up Next.** Spec 006 replaced FR-008's notice with one that
   says where the library is kept, shown on the Library screen only (spec 006
   contracts/refusals.md § Notices), and PR 3 already took it off Add and
   Import. So T084's Up Next has no notice, and T087's `testNoticeIsShown` on
   Up Next doesn't apply. On Mac the notice stays at the bottom of the sidebar,
   under Up Next. FR-008's Verification row records the Library notice's tests.
2. **`up_next()` returns `[EpisodeItem]`.** The boundary contract defines
   `UpNextItem` as an `EpisodeItem`, and UniFFI has no type alias, so a second
   record would only copy it.
3. **The Move Up and Move Down actions are also in Up Next's context menu.**
   They are VoiceOver actions as the contract says, but XCUITest can't invoke
   VoiceOver's custom actions, so `testBuildAndReorderUpNext` uses the same
   actions from the context menu. Hearing them with VoiceOver stays quickstart
   check 7.
4. **The search accessibility audit skips one system control.** With text in
   the search field, the audit flags the field's own Clear text button as
   smaller than its touch target. The system draws it, so `SearchTests` ignores
   that one hit-area issue and fails on every other.
5. **The Mac's Episode menu acts on the selected episode** in Up Next, an open
   show or search results; the contract named the menu but not what it acts on.
   The selection clears when the main area changes, and choosing in the
   sidebar leaves a search, so the menu never acts on an episode out of view.

## Approval

<!--
  Only the maintainer approves. Implementation needs its own explicit
  authorization, recorded as a separate row.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-28 | Plan | Accepted by the maintainer, as reconciled on 2026-12-28 (see Revisions). ADR-017 stays Proposed until accepted separately. Tasks and implementation not yet authorized. |
| 2026-12-28 | ADR-017 | Accepted by the maintainer, with Revision 1 (kafkade-core v0.2.1 released). Tasks and implementation not yet authorized. |
| 2026-12-28 | Implementation | PR 1 authorized by the maintainer (`/speckit-implement` "spec 004 PR 1"). Later PRs not yet authorized. |
| 2026-12-28 | Revision 2 | Accepted by the maintainer: `kora-library`'s opt-in `fault-injection` feature for the closed-failure conformance test. |
| 2026-12-28 | Implementation | PR 2 authorized by the maintainer (`/speckit-implement` "spec 004 PR2"). PRs 3 and 4 not yet authorized. |
| 2026-12-30 | Implementation | PR 3 authorized by the maintainer (chosen as the next PR, then `/speckit-implement`). PR 4 not yet authorized. |
| 2026-12-31 | Revision 5 | Accepted by the maintainer: PR 3's four deviations (the Debug save-dialog label, cleanup through the dialog's binding, symbol toolbar buttons on the import summary, and its audit without Dynamic Type). |
| 2026-12-31 | Implementation | PR 4 authorized by the maintainer ("implement PR 4"). |
