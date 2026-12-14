---
description: "Task list for feed and subscription portability"
---

# Tasks: Feed and subscription portability

**Input**: Design documents from `specs/001-feed-portability/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-14), [spec.md](spec.md)
(accepted 2026-12-14), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md), accepted
[ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md)

**Tests**: Required. The plan's Verification table names a test for every FR
and SC, so each story writes its tests first and confirms they fail before
implementing.

**Organization**: One phase per user story, delivered as one PR per story (D4).
All paths are relative to the repository root. Fixtures contain only synthetic
titles and `example.com`, `example.org` or `example.net` hosts (N-04).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependency on unfinished tasks)
- **[Story]**: User story from spec.md (US1-US4)

---

## Phase 1: Setup (PR 1)

**Purpose**: Approved dependency and policy changes, and the fixture layout

- [X] T001 Add `quick-xml = { version = "0.42", features = ["encoding"] }` and `url = "2"` to `[dependencies]` in crates/kora-feed/Cargo.toml (research R1, R2). Refresh only the `kora-feed` entry in Cargo.lock with `cargo metadata --format-version 1 > /dev/null`, then confirm `cargo tree -p kora-feed -d` shows no duplicate `quick-xml` or `url` versions (verified: Cargo.lock gains only the two dependency names; `cargo tree -p kora-feed -d` prints nothing)
- [X] T002 Add `"quick-xml": False` and `"url": False` to `ALLOWED["kora-feed"]` in scripts/check-boundaries.py (verified: python3 scripts/check-boundaries.py passed)
- [X] T003 Add the two dependencies to the `kora-feed` metadata fixture in `setUp` in scripts/test_boundaries.py, so the allowed-graph test reflects the new allowlist (verified: python3 -m unittest discover -s scripts OK)
- [X] T004 [P] Create crates/kora-feed/tests/fixtures/README.md stating that fixtures are synthetic, use `example.*` hosts only and must never contain real feeds, libraries or tokens. Create the `opml/`, `feeds/` and `refresh/` subdirectories (verified: fixtures README and directories created)

**Checkpoint**: `python3 -m unittest discover -s scripts` and `python3 scripts/check-boundaries.py` pass; `cargo build --workspace --all-features --locked` passes

---

## Phase 2: Foundational (PR 1)

**Purpose**: XML reading and address canonicalization that every story uses

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T005 Create the private module crates/kora-feed/src/xml.rs: (verified: cargo test -p kora-feed --lib xml:: 4 passed)
  - an `NsReader` constructor over `&[u8]` that honours a BOM and the declared encoding
  - case-insensitive attribute lookup by local name
  - single-pass unescape via `quick_xml::escape::unescape`, where any undefined entity is an error
  - mapping of reader errors to the categories not-XML, truncated and encoding (research R1)

  Include unit tests for `&amp;lt;` → `&lt;`, `&#38;`, `&#x41;` and an undefined entity
- [X] T006 Create crates/kora-feed/src/address.rs with `FeedAddress::parse`, `equivalent` and `expose_canonical`, and `AddressError` (data-model.md `FeedAddress.AddressError`), implementing data-model.md `FeedAddress.canonical` and `FeedAddress.equivalence key` by the rules in research R2. Implement `Debug` showing only the host; add no `Display`. The `private` field is added in T025 (verified: cargo test -p kora-feed --test address equivalence 2 passed)
- [X] T007 Declare `mod xml;` and `pub mod address;` in crates/kora-feed/src/lib.rs, and update the crate doc comment to say that parsed types are source metadata and stable IDs come from callers (ADR-009) (verified: cargo build --workspace --all-features --locked passed)
- [X] T008 [P] Create crates/kora-feed/tests/common/mod.rs with `assert_no_address(rendered: &str, addresses: &[&str])`, used by the privacy assertions in later phases (verified: used by no_address_in_errors, 1 passed)
- [X] T009 [P] Create crates/kora-feed/tests/address.rs with an `equivalence` table: host case, default port, trailing slash, `http` against `https`, and different query or user information (not equivalent) (verified: cargo test -p kora-feed --test address equivalence 2 passed)

**Checkpoint**: `cargo test -p kora-feed --locked` passes, including the new `xml` unit tests and `--test address equivalence`

---

## Phase 3: User Story 1 - Bring my subscriptions from another app (Priority: P1) 🎯 MVP (PR 1)

**Goal**: Import any OPML layout once each, with a report; invalid files import
nothing (FR-001 to FR-005, FR-015).

**Independent Test**: `cargo test -p kora-feed --locked --test opml_import`
([quickstart Story 1](quickstart.md#story-1-import-p1))

### Tests for User Story 1 ⚠️

> Write these first and confirm they fail before T019-T022.

- [X] T010 [P] [US1] Add layout fixtures to crates/kora-feed/tests/fixtures/opml/: `single_line.opml`, `multiline_attributes.opml`, `nested.opml` (folders three levels deep) and `overcast_shaped.opml` (shows with nested `podcast-episode` outlines that must not be imported) (verified: layout fixtures plus conventional.opml added)
- [X] T011 [P] [US1] Add fixtures for entities, duplicates and skipped entries to crates/kora-feed/tests/fixtures/opml/: (verified: fixtures added; used by entities, report and duplicates tests)
  - `entities.opml`: named, decimal and hex references, plus `&amp;lt;`
  - `duplicates.opml`: the same feed with an uppercase host, a trailing slash, `http` instead of `https`, and an `itpc://` form
  - `bom.opml` (UTF-8 with a byte-order mark), `latin1.opml` (declared ISO-8859-1 with non-ASCII titles) and `text_title_differ.opml` (an outline whose `text` and `title` differ)
  - `skipped.opml`: an entry with `type="rss"` and no `xmlUrl`, and one with a `file:` address
  - `empty_valid.opml`: a valid file with no entries
- [X] T012 [P] [US1] Add invalid-input fixtures to crates/kora-feed/tests/fixtures/opml/invalid/: `plain.txt`, `page.html`, `data.json`, `truncated.opml`, `wrong_root.xml` and `undecodable.opml` (declares UTF-8 but contains invalid UTF-8 bytes) (verified: six invalid fixtures added; invalid_input passed)
- [X] T013 [US1] Create crates/kora-feed/tests/opml_import.rs with a `layout` module: each T010 fixture matches its expected titles and addresses, and the same shows in conventional layout give the same result. Add a test that generates a 5,000-outline export and asserts all 5,000 are imported (FR-001) (verified: failed to compile before T019-T020; layout 4 passed)
- [X] T014 [US1] Add an `entities` module to crates/kora-feed/tests/opml_import.rs asserting each title decodes exactly once (FR-002). Also assert that `bom.opml` and `latin1.opml` import with the correct titles, and that `text_title_differ.opml` uses the `text` value (contracts/opml.md) (verified: entities 3 passed)
- [X] T015 [US1] Add an `invalid_input` module to crates/kora-feed/tests/opml_import.rs: every T012 fixture returns the expected `OpmlError` variant, and `empty_valid.opml` returns `Ok` with all three lists empty (FR-003, SC-002) (verified: invalid_input 3 passed)
- [X] T016 [US1] Add a `report` module (positions, titles and skip reasons from `skipped.opml`; FR-004) and a `duplicates` module (in-file duplicates and duplicates against a supplied `existing` list, including a show's previous address; FR-005) to crates/kora-feed/tests/opml_import.rs (verified: report 1 passed, duplicates 1 passed)
- [X] T017 [US1] Add a `no_address_in_errors` test to crates/kora-feed/tests/opml_import.rs: format every `OpmlError`, `Skipped` and `EntryRef` from the fixtures with `{:?}` and `{}`, and check each with `common::assert_no_address` (FR-015) (verified: no_address_in_errors 1 passed)
- [X] T018 [US1] Add `pocket_casts_export` to crates/kora-feed/tests/opml_import.rs, marked `#[ignore = "awaiting maintainer-sanitized fixture"]`. It reads `fixtures/opml/pocket_casts.opml` and the expected counts in `fixtures/opml/pocket_casts.expected` (SC-001). **Blocked** until the maintainer adds both files (verified 2026-12-14: maintainer's export sanitized into pocket_casts.opml, 172 shows, expected 172 0 0; `--test opml_import pocket_casts_export` 1 passed)

### Implementation for User Story 1

- [X] T019 [US1] In crates/kora-feed/src/opml.rs, replace `OpmlEntry` with the types defined in data-model.md: (verified: cargo test -p kora-feed --test opml_import 15 passed, 1 ignored)
  - `SubscriptionEntry` (data-model.md `SubscriptionEntry.position`, `SubscriptionEntry.title`, `SubscriptionEntry.address`)
  - `EntryRef` and `Skipped`
  - `SkipReason` (data-model.md `ImportReport.SkipReason`)
  - `ImportReport` (data-model.md `ImportReport.imported`, `ImportReport.duplicates`, `ImportReport.skipped`)
  - `OpmlError` (data-model.md `ImportReport.OpmlError`), implementing `std::error::Error` with messages that contain no addresses (research R6)
- [X] T020 [US1] Implement `import_opml(bytes: &[u8], existing: &[FeedAddress]) -> Result<ImportReport, OpmlError>` in crates/kora-feed/src/opml.rs, following the reading rules in contracts/opml.md and using `xml.rs` and `FeedAddress`. Its doc comment states that `existing` must contain every current and previous address of the listener's shows, so a moved show is detected as a duplicate (research R5). Delete `extract_attr` and `unescape_xml` (verified: cargo test -p kora-feed --test opml_import 15 passed, 1 ignored)
- [X] T021 [US1] Change the existing `export_opml` in crates/kora-feed/src/opml.rs to take `&[SubscriptionEntry]` with no change in behaviour, as an interim step until T028 replaces it. Move the old inline tests that still apply into crates/kora-feed/tests/opml_import.rs and delete the rest (verified: interim_export 2 passed; obsolete inline tests removed)
- [X] T022 [US1] Update the OPML items in "Known limitations before alpha" in crates/kora-feed/README.md to describe what is now handled and what remains (export privacy is pending US2) (verified: markdownlint 0 issues)

**Checkpoint**: `cargo test -p kora-feed --locked --test opml_import` passes, with only `pocket_casts_export` ignored. Fill rows FR-001 to FR-005, FR-015 (OPML part), SC-001 (format part) and SC-002 in the plan

---

## Phase 4: User Story 2 - Take my subscriptions with me (Priority: P2) (single PR; see plan Revisions)

**Goal**: Export OPML 2.0 that round-trips, with an explicit choice about
private feeds, defaulting to leaving them out (FR-006 to FR-008).

**Independent Test**: `cargo test -p kora-feed --locked --test opml_export --test address`
([quickstart Story 2](quickstart.md#story-2-export-p2))

### Tests for User Story 2 ⚠️

- [X] T023 [P] [US2] Add a `private` table to crates/kora-feed/tests/address.rs covering each research R3 rule (user information, each listed query name, token-like query value, token-like path segment). Include public rows that must not be flagged, such as short host IDs, `feed.xml` and `rss` paths, and 15-character segments (FR-007). Add a `redaction` module: format private and public `FeedAddress` values and every `AddressError` with `{:?}` (and `{}` where implemented), and check each with `common::assert_no_address`, so only the host and the privacy flag appear (FR-015) (verified: --test address private 2 passed, redaction 2 passed)
- [X] T024 [P] [US2] Create crates/kora-feed/tests/opml_export.rs with these modules: (verified: --test opml_export round_trip 2, private_choice 3, format 1 passed)
  - `round_trip`: titles containing `&`, `<`, `"`, a newline and a tab survive export with `Include` followed by `import_opml` (FR-006, SC-003)
  - `private_choice`: `preview_export` lists the private entries; `PrivateFeeds::default()` output contains none of their addresses (checked with `common::assert_no_address`); `Include` contains them (FR-008, SC-004)
  - `format`: the output matches the template in contracts/opml.md byte for byte for a fixed input

### Implementation for User Story 2

- [X] T025 [US2] In crates/kora-feed/src/address.rs, add data-model.md `FeedAddress.private`, computed in `parse` using the research R3 rules. Add `is_private()`, and add the flag to the `Debug` output (verified: --test address private 2 passed; redaction 2 passed)
- [X] T026 [US2] Add `ExportPreview` and `preview_export` to crates/kora-feed/src/opml.rs (data-model.md "OPML export") (verified: private_choice 3 passed)
- [X] T027 [US2] Add `PrivateFeeds` (data-model.md `OPML export.PrivateFeeds`) to crates/kora-feed/src/opml.rs with `#[derive(Default)]` (verified: private_choice 3 passed (default is LeaveOut))
- [X] T028 [US2] Replace `export_opml` in crates/kora-feed/src/opml.rs with `export_opml(entries, private: PrivateFeeds) -> String`, following the writing rules in contracts/opml.md, including numeric references for control characters. Remove `escape_xml` if nothing else uses it (verified: --test opml_export 6 passed; escape_xml removed; interim_export tests removed from opml_import.rs)
- [X] T029 [US2] Update crates/kora-feed/README.md: export privacy is handled; the private-address detection rules are in research R3 (verified: markdownlint 0 issues)

**Checkpoint**: `cargo test -p kora-feed --locked --test opml_export --test address` passes. Fill rows FR-006 to FR-008, SC-003 and SC-004

---

## Phase 5: User Story 3 - Add a show and see its episodes correctly (Priority: P3) (single PR; see plan Revisions)

**Goal**: Validate entered addresses, and read RSS and Atom audio episodes with
publisher IDs and correctly associated, ordered chapters (FR-009 to FR-011).

**Independent Test**: `cargo test -p kora-feed --locked --test address --test feed_read`
([quickstart Story 3](quickstart.md#story-3-add-a-show-and-read-episodes-p3))

### Tests for User Story 3 ⚠️

- [X] T030 [P] [US3] Add a `canonical` table of entered addresses to crates/kora-feed/tests/address.rs (FR-009): (verified: --test address canonical 2 passed)
  - surrounding whitespace
  - `feed:https://…`
  - `feed://`, `itpc://`, `pcast://` and `podcast://` mapped to `http://`
  - uppercase host
  - default port
  - a fragment
  - rejections with the expected `AddressError`: empty, relative, no host, and the `file`, `data` and `javascript` schemes
- [X] T031 [P] [US3] Add feed fixtures to crates/kora-feed/tests/fixtures/feeds/: (verified: 7 feed fixtures added)
  - `rss_mixed.xml`: audio and video items, guids present and missing, `itunes:new-feed-url` and `podcast:guid`
  - `atom_chapters.xml`: entries with PSC chapters under a non-`psc` prefix
  - `chapters_unordered.xml`
  - `chapters_edge.xml`: two chapters with the same start time, and a chapter that starts after the episode's duration
  - `rss1.rdf` and `json_feed.json`: valid feeds in formats kora doesn't support
  - `malformed.xml`
- [X] T032 [US3] Create crates/kora-feed/tests/feed_read.rs with these modules: (verified: failed to compile before T034-T036; --test feed_read 8 passed)
  - `episodes`: only audio entries are listed; each has title, UTC publication timestamp, duration, `publisher_id` (`None` when the guid is missing) and an `enclosure` `FeedAddress`; the feed has `podcast_guid` and `announced_address` (FR-010)
  - `chapters`: the Atom fixture's chapters belong to the right entries; unordered chapters are sorted and end times are derived after sorting (FR-011, SC-006)
  - `chapters` also covers `chapters_edge.xml`: only the first of same-start chapters is kept, and the chapter past the duration is dropped
  - `malformed`: returns `FeedError::Malformed`, checked with `common::assert_no_address`
  - `unsupported`: `rss1.rdf` and `json_feed.json` return `FeedError::Unsupported`
  - a generated 3,000-episode feed parses completely

### Implementation for User Story 3

- [X] T033 [US3] Rework crates/kora-feed/src/chapters.rs so chapters are built from start, title and href values supplied by the feed side pass. Sort by start, keep only the first chapter for any repeated start time, and drop chapters that start at or after the episode's duration when it is known, then derive `end_ms`. Keep `parse_timestamp`, `current_chapter_index` and `format_chapter_display`. Remove the line-based `parse_psc_chapters` and its `extract_attr` and `xml_unescape` helpers, and update its unit tests (verified: --lib chapters:: 8 passed; parse_timestamp hardened against multi-byte input and overflow)
- [X] T034 [US3] In crates/kora-feed/src/feed.rs, add `FeedError` (data-model.md `ParsedEpisode.FeedError`) implementing `std::error::Error`. Map `feed-rs` errors to a variant without keeping their message (research R6). Return `Unsupported` when `feed_rs::model::Feed::feed_type` is anything other than `RSS2` or `Atom` (verified: malformed 1 passed, unsupported 1 passed)
- [X] T035 [US3] In crates/kora-feed/src/feed.rs, add a side pass over the feed with an `NsReader` that collects two things: (verified: --lib feed:: 2 passed; function named pair_entry_extras (also carries itunes:duration; see plan Revisions))
  - per-entry PSC chapters, from RSS `channel/item` and Atom `feed/entry`, matched by namespace URI
  - the channel's `itunes:new-feed-url` and `podcast:guid`

  Expose a pure `pair_chapters(entry_count, side_pass) -> Vec<Vec<Chapter>>` that returns all-empty when the counts differ, and unit test the mismatch case in the same file (research R4)
- [X] T036 [US3] Change `parse_feed_bytes` in crates/kora-feed/src/feed.rs to `parse_feed_bytes(bytes: &[u8]) -> Result<(ParsedFeed, Vec<ParsedEpisode>), FeedError>`: (verified: --test feed_read 8 passed)
  - Register an `id_generator` that returns an empty string.
  - Fill data-model.md `ParsedFeed.podcast_guid`, `ParsedFeed.announced_address`, `ParsedEpisode.publisher_id`, `ParsedEpisode.enclosure`, `ParsedEpisode.published` (UTC seconds) and `ParsedEpisode.chapters`.
  - Remove `ParsedFeed.url` and `extract_all_item_chapters`.
  - Move the existing inline tests to crates/kora-feed/tests/feed_read.rs.
- [X] T037 [US3] Update the PSC and chapter items in "Known limitations before alpha" in crates/kora-feed/README.md (verified: markdownlint 0 issues)

**Checkpoint**: `cargo test -p kora-feed --locked --test address --test feed_read` passes. Fill rows FR-009 to FR-011 and SC-006

---

## Phase 6: User Story 4 - Episodes keep their identity when a feed changes (Priority: P4) (single PR; see plan Revisions)

**Goal**: Kora-allocated opaque IDs and tiered, conservative reconciliation per
accepted ADR-009 (FR-012, FR-013).

**Independent Test**: `cargo test -p kora-feed --locked --test reconcile`
([quickstart Story 4](quickstart.md#story-4-identity-p4))

### Tests for User Story 4 ⚠️

- [X] T038 [P] [US4] Add before-and-after RSS pairs to crates/kora-feed/tests/fixtures/refresh/, one subdirectory per case: (verified: 10 cases added (task list plus changed_guid))
  - `changed_enclosure`
  - `edited_title`
  - `reordered`
  - `no_guids`
  - `no_guids_changed_enclosure_and_title` (expected: new)
  - `duplicate_guids`
  - `ambiguous_title_date`
  - `removed_episode`
  - `new_feed_url`

  Each subdirectory also holds an `expected.txt` listing the matched entries (with tier), new entries and missing episodes
- [X] T039 [US4] Create crates/kora-feed/tests/reconcile.rs. Build `KnownEpisode`s from each `before.xml` using a counter allocator, reconcile `after.xml`, and compare with `expected.txt`. Include these modules: (verified: failed to compile before T040; --test reconcile 5 passed)
  - `identity`: every ID comes from the allocator, and matched episodes keep theirs (FR-012)
  - `buckets`: every input lands in exactly one bucket, nothing is deleted, and `announced_address` is reported (FR-013, SC-005)
  - `determinism`: the same inputs give the same output

### Implementation for User Story 4

- [X] T040 [US4] Create crates/kora-feed/src/identity.rs and add `pub mod identity;` to crates/kora-feed/src/lib.rs. Define these types: (verified: --lib identity:: 1 passed)
  - `ShowId` and `EpisodeId`: opaque `[u8; 16]` newtypes with `from_bytes`, `Eq` and `Hash`, but no constructor from source data. `ShowId` is defined for #78 to use; nothing in this crate matches shows, so its doc comment says the caller identifies the show being refreshed (research R5)
  - `EpisodeKeys`, built from a `ParsedEpisode` (data-model.md `EpisodeKeys.publisher_id`, `EpisodeKeys.enclosure equivalence key`, `EpisodeKeys.normalized title + UTC publication date`)
  - `KnownEpisode` (data-model.md `KnownEpisode.id`, `KnownEpisode.keys`)
  - `MatchTier`
  - `Reconciliation` (data-model.md `Reconciliation.matched`, `Reconciliation.new`, `Reconciliation.missing`, `Reconciliation.announced_address`)

  Add a unit test for title normalization: trimming, whitespace collapsed and Unicode lowercase
- [X] T041 [US4] Implement `reconcile(known, snapshot, allocate)` in crates/kora-feed/src/identity.rs following research R5 and ADR-009: (verified: --test reconcile 5 passed)
  - three tiers, each considering only what is still unmatched
  - duplicate publisher IDs ignored for tier 1
  - ambiguous candidates match nothing at that tier
  - leftover entries become new and leftover stored episodes become missing
  - no deletion
- [X] T042 [US4] Update the identity item in "Known limitations before alpha" in crates/kora-feed/README.md: stable IDs come from callers under ADR-009, and storage is #78 and #82 (verified: markdownlint 0 issues)

**Checkpoint**: `cargo test -p kora-feed --locked --test reconcile` passes. Fill rows FR-012, FR-013 and SC-005

---

## Phase 7: Polish & Cross-Cutting Concerns (single PR)

- [X] T043 [P] Create crates/kora-feed/tests/robustness.rs with `truncated_prefixes`: for every fixture under `tests/fixtures/`, call the matching parser (`import_opml` or `parse_feed_bytes`) on each byte prefix and assert it returns without panicking (plan, panic safety) (verified: --test robustness truncated_prefixes 1 passed (every prefix of small fixtures; ~2,000 sampled prefixes of large ones))
- [X] T044 [P] Check crates/kora-feed/src/ for `std::net`, `std::fs`, `println!`, `eprintln!`, `log::` and `tracing::` and record the result for the FR-014 row (verified: no std::net, std::fs, print/log/tracing, process or env use in crates/kora-feed/src)
- [X] T045 If `anyhow` is no longer used in crates/kora-feed/src/, remove it from crates/kora-feed/Cargo.toml, from `ALLOWED["kora-feed"]` in scripts/check-boundaries.py and from the fixture in scripts/test_boundaries.py (verified: anyhow removed from Cargo.toml, Cargo.lock, ALLOWED and the test fixture; boundary checks pass)
- [X] T046 **Policy wording change: needs the maintainer's explicit approval at review.** Update the `kora-feed` sentence under "Non-negotiable boundaries" in AGENTS.md: parsed types are source metadata, and stable IDs are caller-allocated per ADR-009. Keep the no-HTTP, no-filesystem and no-persistence rules unchanged (verified: AGENTS.md updated; maintainer approval still required at review)
- [X] T047 Run every command in AGENTS.md "Changes and checks" and `npx --no-install markdownlint-cli2@0.24.2 --config .github/.markdownlint.json "**/*.md"`, and fix failures in the files this feature changed (verified: all AGENTS.md checks pass after cargo fmt; markdownlint 0 issues)
- [X] T048 Run `cargo check --manifest-path legacy/cli/Cargo.toml` and record the result in the plan as information only. Don't edit `legacy/` (verified: legacy check fails with 8 errors, recorded in the plan (informational))
- [X] T049 Run every command in [quickstart.md](quickstart.md) and compare the results with its expected outcomes (verified: all four quickstart story commands pass)

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy; don't commit unless `AGENTS.md` allows
  it.

## Phase 8: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence (verified: plan Verification table filled)
- [X] TV02 Update directly related documentation and the changelog's Unreleased section (verified: CHANGELOG Unreleased entry and crate README updated)
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports (verified: R-02 note in docs/release-alpha.md updated; issue #77 not changed (needs maintainer authorization))

For TV02, add one `CHANGELOG.md` Unreleased entry per PR, worded as a
shared-core capability rather than an app feature (no app exists yet). For
TV03, R-02 in docs/release-alpha.md can say the line-oriented parser has been
replaced, but the R-02 gate stays pending while the Pocket Casts fixture (T018)
is blocked and while the app journeys (#76, #86) don't exist. Issue #77's
checklists change only with your authorization.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)** → **Foundational (Phase 2)** → user stories.
- **US1 (P1)**: needs Phase 2 only. It is the MVP and ships as PR 1 with
  Phases 1-2.
- **US2 (P2)**: needs US1's `SubscriptionEntry` (T019) and the interim export
  (T021).
- **US3 (P3)**: needs Phase 2 only. T030 and T031 can start after Phase 2; the
  plan orders its PR after US2.
- **US4 (P4)**: needs US3's `ParsedEpisode` fields (T036).
- **Polish (Phase 7)** and **Verification (Phase 8)**: after the stories they
  cover. T045 runs after the last `anyhow` use is gone (T034 and T036).

### Within Each Story

Fixtures → failing tests → types → functions → README. Tasks that change the
same source file (for example T019-T021 in `opml.rs`, T034-T036 in `feed.rs`)
run sequentially.

### Parallel Opportunities

- Phase 1: T004 alongside T001-T003.
- Phase 2: T008 and T009 alongside T005-T007.
- US1: fixture tasks T010, T011 and T012 together.
- US2: T023 and T024 together.
- US3: T030 and T031 together, and alongside US2 once Phase 2 is done.
- US4: T038 while US3's implementation is in progress.
- Polish: T043 and T044 together.

## Parallel Example: User Story 1

```bash
# Fixtures for US1 together:
Task: "Add layout fixtures in crates/kora-feed/tests/fixtures/opml/"            # T010
Task: "Add entity/duplicate/skip fixtures in crates/kora-feed/tests/fixtures/opml/" # T011
Task: "Add invalid-input fixtures in crates/kora-feed/tests/fixtures/opml/invalid/" # T012
```

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Phase 1 Setup and Phase 2 Foundational.
2. Phase 3 (US1). **Stop and validate**:
   `cargo test -p kora-feed --locked --test opml_import`.
3. Prepare PR 1 for maintainer review (the maintainer commits).

### Incremental Delivery

Each story is one PR, in priority order: US1 → US2 → US3 → US4 (D4). Each PR
fills its rows of the plan's Verification table and adds its Unreleased
changelog entry.

## Notes

- [P] tasks = different files, no dependencies on unfinished tasks.
- Agents leave all changes uncommitted; the maintainer reviews, commits and
  opens PRs (AGENTS.md "Git and remote policy").
- Never put a real feed address, token or personal library in fixtures, test
  names or messages.
- Implementation needs the maintainer's separate authorization.
