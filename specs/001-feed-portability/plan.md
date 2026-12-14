# Implementation Plan: Feed and subscription portability

**Branch**: None. Spec Kit's Git extension is not installed; the maintainer
chooses any branch. | **Date**: 2026-12-14 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/001-feed-portability/spec.md`
(accepted 2026-12-14, decisions D1-D4 as option A)

## Summary

Make `kora-feed` a dependable shared core for subscription migration and
refresh. Replace the line-based OPML scanner with a streaming XML reader that
handles any layout and decodes entities once. Import produces a report of
imported, duplicate and skipped entries, and errors on invalid input instead of
returning an empty success. Export is OPML 2.0 and requires an explicit choice
about private feeds, defaulting to leaving them out. Feed addresses are
validated and canonicalized. Feed reading gains publisher IDs and correctly
associated, ordered chapters for RSS and Atom. Kora-allocated opaque show and
episode IDs come with tiered, conservative reconciliation. Everything stays
pure: supplied bytes in, typed values out, no I/O or logging. Delivery is one
PR per user story (D4).

## Technical Context

**Language/Version**: Rust, edition 2024, current stable (1.100 locally)

**Primary Dependencies**: `feed-rs` 3.1 (existing). `quick-xml` 0.42 and `url`
2.5 become direct dependencies; both are already in the locked graph through
`feed-rs` ([research R1, R2](research.md)). `anyhow` is removed if unused after
the change. `serde` stays optional.

**Storage**: N/A. The crate persists nothing; identities are stored by #78 in
the vault (#82).

**Testing**: `cargo test` unit tests plus integration tests in
`crates/kora-feed/tests/`, table-driven, with synthetic fixtures

**Target Platform**: Portable Rust library; consumed by the Apple apps through
the future Swift/Rust boundary (#76). CI runs on Ubuntu and macOS.

**Project Type**: Library (single active crate)

**Performance Goals**: No numeric budget (N-02 sets budgets from the first
vertical slice). Streaming parse, no recursion over nesting. Generated
5,000-outline and 3,000-episode inputs must complete in the test suite.

**Constraints**: No network, filesystem, logging, clock or randomness. No
panics on any input. No address or source text in errors, reports or `Debug`
output. Only allowlisted direct dependencies.

**Scale/Scope**: About 5 modules in one crate, 4 PRs, roughly 25 fixtures

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Pre-research | Post-design |
| --- | --- | --- | --- |
| I. AGENTS.md governs: Non-negotiable boundaries | `kora-feed` parses supplied bytes only; no HTTP, filesystem, UI/audio or persisted state. Rust owns shared rules. Private feed URLs treated as credentials. No telemetry or catalog requests. Legacy is not imported or edited. | Pass | Pass: the contracts are pure functions, IDs are allocated by the caller, and `FeedAddress` hides its value |
| I. AGENTS.md governs: Changes and checks | Typed, surgical changes; table-driven tests; errors with context but no secrets; documented checks; Cargo.lock tracked | Pass | Pass: typed error enums (R6), verification table below |
| I. AGENTS.md governs: Git and remote policy | Read-only Git; no branches, commits or PRs; the maintainer submits | Pass | Pass: `setup-plan.sh` printed a branch name but created none (`git branch --show-current` is `main`) |
| II. Product truth and scope | Traces R-02, R-03, N-01, N-04; A-04 excluded; ROADMAP not used as scope | Pass | Pass |
| III. Approval gates | Spec accepted 2026-12-14; this plan awaits approval; tasks and implementation separately | Pass | Pass |
| IV. Evidence over claims | Every FR and SC has a named check; the Pocket Casts fixture is Blocked until the maintainer supplies it | Pass | Pass |
| V. Git and tracker boundaries | No issue or milestone edits | Pass | Pass |
| VI. Specs are not releases | No version bump or tag; Unreleased entries only | Pass | Pass |

**Dependency allowlist** (Non-negotiable boundaries, "No HTTP… dependency";
`scripts/check-boundaries.py`): adding `quick-xml` and `url` is an explicit
policy change. D1 accepted the approach; approving this plan approves these two
names. No gate violation, so Complexity Tracking is empty.

## Project Structure

### Documentation (this feature)

```text
specs/001-feed-portability/
├── spec.md
├── plan.md              # this file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── kora-feed-api.md # Rust public API contract
│   └── opml.md          # OPML read/write contract
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not created here
```

### Source Code (repository root)

```text
crates/kora-feed/
├── Cargo.toml           # + quick-xml (encoding), url; anyhow removed if unused
├── README.md            # known limitations rewritten
├── src/
│   ├── lib.rs
│   ├── xml.rs           # new, private: NsReader helpers, case-insensitive attributes, single unescape
│   ├── address.rs       # new: FeedAddress, canonical form, equivalence key, privacy detection
│   ├── opml.rs          # rewritten: import report, export with PrivateFeeds
│   ├── feed.rs          # typed FeedError, publisher_id, side pass for chapters/new-feed-url/podcast:guid
│   ├── chapters.rs      # sort before deriving ends; built from side-pass events
│   └── identity.rs      # new: ShowId, EpisodeId, EpisodeKeys, reconcile
└── tests/
    ├── fixtures/{opml,feeds,refresh}/
    ├── opml_import.rs
    ├── opml_export.rs
    ├── address.rs
    ├── feed_read.rs
    └── reconcile.rs
scripts/check-boundaries.py   # allowlist: + quick-xml, url (− anyhow if removed)
scripts/test_boundaries.py    # updated if it asserts the allowlist contents
```

**Structure Decision**: Everything stays in the single active crate
`crates/kora-feed` (ADR-007). No new crate: identity and reconciliation are pure
podcast rules that belong with the parser until the library crate (#78)
exists.

### Delivery (D4: one PR per story, in order)

1. **PR 1 (Story 1, P1)**: dependencies and allowlist, `xml.rs`, `address.rs`
   (canonical form and equivalence, needed for duplicates), OPML import.
2. **PR 2 (Story 2, P2)**: privacy detection, export preview, `export_opml` with
   `PrivateFeeds`.
3. **PR 3 (Story 3, P3)**: entered-address validation table, feed reading with
   publisher IDs and the side pass, chapter fixes.
4. **PR 4 (Story 4, P4)**: `identity.rs` and reconciliation fixtures, following
   the accepted ADR-009.

## Complexity Tracking

No violations.

## Architecture decisions

- [ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md)
  (Accepted 2026-12-14): opaque kora-allocated show and episode IDs with tiered,
  conservative reconciliation that never deletes.
- XML and address libraries are recorded in [research R1, R2](research.md); no
  ADR, because they are replaceable behind the crate's API.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: No persisted data, so no migration. OPML
  output is OPML 2.0; input accepts 1.0 and 2.0. The public API breaks
  ([contract](contracts/kora-feed-api.md#breaking-changes)). The only consumer
  is the dormant `legacy/cli`, which is not adapted (ADR-007, best-effort). ADR-009
  fixes identity semantics before #78 persists them, so no ID migration is
  needed later.
- **Failure and interruption handling**: Every function is pure and returns a
  complete value or a typed error, so an interruption leaves the caller's state
  unchanged.
  - Invalid OPML imports nothing (FR-003).
  - A malformed feed is an error.
  - A chapter pairing mismatch drops chapters rather than guessing.
  - Reconciliation never deletes; missing episodes are only reported.
  - No `unwrap` or indexing on input-derived data; a property-style test feeds
    truncated prefixes of every fixture and asserts `Err` or `Ok` without
    panics.
- **Security boundaries**:
  - Private addresses are detected by the rules in research R3, and the export
    default is to leave them out.
  - `FeedAddress` has no `Display`, and its `Debug` shows only the host and the
    privacy flag. The canonical string comes only from `expose_canonical()`.
  - Error and report types contain positions, titles and categories only, and
    `feed-rs` error messages are dropped.
  - `ParsedFeed.url` is removed.
  - XML entity expansion is limited to predefined and numeric references; DTD
    entities are rejected.
  - No logging.
  - Fixtures use synthetic data only (N-04).
  - Nothing crosses a language boundary yet; #76 will expose these types.
- **Unchanged guarantees**: no network or catalog requests (N-01); no
  persistence in `kora-feed`; no publishing; `legacy/` untouched; CI job names
  and **CI Pass** unchanged.

## Verification *(mandatory)*

Test names are planned; `/speckit-tasks` fixes them. Results and Evidence are
filled in during implementation.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `cargo test -p kora-feed --locked --test opml_import layout` (single-line, attributes across lines, deep nesting, generated 5,000-outline export) | Pass | `layout`: 4 passed (2026-12-14) |
| FR-002 | `cargo test -p kora-feed --locked --test opml_import entities` (named, decimal, hex, `&amp;lt;` decodes once) | Pass | `entities`: 3 passed; `xml::` unit tests: 4 passed |
| FR-003 | `cargo test -p kora-feed --locked --test opml_import invalid_input` (non-XML, HTML, JSON, truncated, wrong root → `Err`; valid empty → `Ok` empty) | Pass | `invalid_input`: 3 passed |
| FR-004 | `cargo test -p kora-feed --locked --test opml_import report` (counts, positions, titles, reasons) | Pass | `report`: 1 passed |
| FR-005 | `cargo test -p kora-feed --locked --test opml_import duplicates` (in-file and against existing, address variants) | Pass | `duplicates`: 1 passed; `--test address equivalence`: 2 passed |
| FR-006 | `cargo test -p kora-feed --locked --test opml_export round_trip` | Pass | `round_trip`: 2 passed |
| FR-007 | `cargo test -p kora-feed --locked --test address private` (synthetic public and private table) | Pass | `--test address private`: 2 passed |
| FR-008 | `cargo test -p kora-feed --locked --test opml_export private_choice` (preview lists entries; `LeaveOut` default omits them) | Pass | `private_choice`: 3 passed |
| FR-009 | `cargo test -p kora-feed --locked --test address canonical` (schemes, podcast links, rejections) | Pass | `--test address canonical`: 2 passed |
| FR-010 | `cargo test -p kora-feed --locked --test feed_read episodes` (RSS and Atom, audio only, metadata) | Pass | `--test feed_read episodes`: 3 passed; `unsupported`: 1 passed |
| FR-011 | `cargo test -p kora-feed --locked --test feed_read chapters` (Atom chapters, ordering, count mismatch → none) | Pass | `--test feed_read chapters`: 3 passed; `--lib feed::`: 2 passed (count mismatch drops chapters) |
| FR-012 | `cargo test -p kora-feed --locked --test reconcile identity` (IDs come only from the allocator; stable across fixtures) | Pass | `--test reconcile identity`: 2 passed |
| FR-013 | `cargo test -p kora-feed --locked --test reconcile buckets` (matched, new, missing; announced address; nothing deleted) | Pass | `--test reconcile buckets`: 2 passed |
| FR-014 | `python3 scripts/check-boundaries.py` (allowlist) and review that `src/` has no `std::net`, `std::fs` or logging imports | Pass | `python3 scripts/check-boundaries.py` passed; no `std::net`, `std::fs`, print, log or tracing use in `crates/kora-feed/src` |
| FR-015 | `cargo test -p kora-feed --locked no_address_in_errors` (OPML errors and reports) and `cargo test -p kora-feed --locked --test address redaction` (`FeedAddress` and `AddressError`) | Pass | `no_address_in_errors`: 1 passed; `--test address redaction`: 2 passed |
| SC-001 | `cargo test -p kora-feed --locked --test opml_import` all format fixtures; Pocket Casts fixture test | Pass | `--test opml_import`: 14 passed, including `pocket_casts_export` (172 imported, 0 duplicates, 0 skipped) |
| SC-002 | Same as FR-003 | Pass | `invalid_input`: 3 passed |
| SC-003 | Same as FR-006 | Pass | `round_trip`: 2 passed |
| SC-004 | FR-008 and FR-015 tests | Pass | `private_choice`: 3 passed; `no_address_in_errors`: 1 passed; `redaction`: 2 passed |
| SC-005 | `cargo test -p kora-feed --locked --test reconcile` (all refresh pairs, zero duplicates) | Pass | `--test reconcile`: 5 passed across 10 refresh cases |
| SC-006 | Same as FR-011 | Pass | `--test feed_read chapters`: 3 passed |
| Panic safety | `cargo test -p kora-feed --locked truncated_prefixes` | Pass | `--test robustness truncated_prefixes`: 1 passed (every prefix of small fixtures, ~2,000 sampled prefixes of large ones); `parse_timestamp` invalid-input table passed |
| Repository checks | All commands in AGENTS.md "Changes and checks" | Pass | fmt, both test runs (57 passed, 0 ignored), clippy, build, boundaries, Python tests, markdownlint 0 issues |
| Legacy (informational) | `cargo check --manifest-path legacy/cli/Cargo.toml` (expected to fail; recorded, not a gate) | Fails as expected (informational) | 8 errors after all stories: removed `OpmlEntry`, `ParsedFeed.url` and `ParsedEpisode.audio_url`; changed `import_opml`, `export_opml` and `parse_feed_bytes` signatures |

## Revisions

### 2026-12-14: after `/speckit-analyze`

The maintainer approved these refinements; none changes the spec's
requirements.

- **Feed formats (U1)**: only RSS 2.0 and Atom are read. Other formats that
  `feed-rs` can read (RSS 0.9x, RSS 1.0, JSON Feed) return
  `FeedError::Unsupported` ([research R4](research.md#r4-reading-feeds-publisher-ids-and-chapters-fr-010-fr-011-d2-inputs)).
- **Odd chapters (E4)**: the first chapter for a repeated start time is kept,
  and chapters starting at or after a known duration are dropped.
- **AGENTS.md wording (C1)**: T046 stays in this feature, marked as a policy
  wording change the maintainer approves explicitly at review.
- **Coverage (E1, E2, E3, U2)**: tasks now cite `data-model.md` for every
  constrained enum, test that `FeedAddress` and `AddressError` hide addresses,
  add BOM, Latin-1, differing `text`/`title` and undecodable-input fixtures,
  and document that `import_opml`'s `existing` list includes previous show
  addresses. `ShowId` is a type for #78; this crate doesn't match shows.

### 2026-12-14: US1 and US2 delivered together

The maintainer chose to deliver US1 (import) and US2 (export and private feeds)
as one PR instead of two, because PR 1 was not yet committed and US2 edits the
same files. This changes the delivery under D4 only: US3 and US4 remain one PR
each, and every story keeps its own tests and verification rows.

### 2026-12-14: whole feature delivered as one PR

The maintainer chose to submit all four stories, polish and verification as a
single PR. This supersedes the per-story delivery under D4 and the US1+US2
revision above. Each story keeps its own tests and verification rows.

### 2026-12-14: implementation details

Found during implementation; none changes a requirement or ADR-009.

- `feed-rs` 3.1 discards an item's iTunes data unless it also has an iTunes
  title, description or content, so `itunes:duration` was lost. The side pass
  also reads per-entry `itunes:duration`, used when `feed-rs` gives none; the
  pairing function is `pair_entry_extras` (T035 named it `pair_chapters`).
- `Reconciliation.matched` and `.new` hold `MatchedEpisode` and `NewEpisode`
  structs instead of tuples; `EpisodeKeys` has public fields so the library
  can store and restore them.
- `parse_timestamp` now rejects non-ASCII and overflowing input instead of
  panicking; the panic-safety test covers it.
- Extra fixtures: `opml/conventional.opml` (layout baseline) and
  `refresh/changed_guid` (identity survives a changed publisher ID).
- `anyhow` is no longer a dependency of `kora-feed`.

### 2026-12-14: Pocket Casts fixture

- The maintainer supplied a real Pocket Casts export with no private feeds. It
  was sanitized locally without printing any value: every show title and feed
  address was replaced with a synthetic one (`Example Show N`,
  `https://showN.example.com/feed`), keeping the file's layout byte for byte. A
  check confirmed no original title, address or host remains. The expected
  counts (172 imported, 0 duplicates, 0 skipped) were computed from the
  original with an independent XML parser, not with `kora-feed`.
- The panic-safety test samples about 2,000 evenly spaced prefixes of large
  fixtures, because every prefix of the 54 KB export took 74 seconds.

## Approval

<!--
  Only the maintainer approves. Implementation needs its own explicit
  authorization, recorded as a separate row.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-14 | Plan | Accepted by the maintainer, including the `quick-xml` and `url` allowlist additions and ADR-009. Tasks and implementation not yet authorized. |
| 2026-12-14 | Implement | Authorized by the maintainer (`/speckit-implement`). Delivered one PR at a time (D4); this run covers PR 1 (Setup, Foundational, US1). |
