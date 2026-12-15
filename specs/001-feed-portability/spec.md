# Feature Specification: Feed and subscription portability

**Feature Branch**: None. Spec Kit's Git extension is not installed; the maintainer
chooses any branch.

**Created**: 2026-12-14

**Status**: Implemented

**Input**: User description: "Start with #77 — feat(feeds): harden RSS and OPML for
real subscription migration"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Bring my subscriptions from another app (Priority: P1)

A listener leaving Pocket Casts, Overcast or Apple Podcasts exports their
subscriptions as an OPML file and imports it into kora. Every show in the file
arrives once, and the listener sees what was imported, what was already
subscribed and what could not be imported and why.

**Why this priority**: Subscription OPML migration is an alpha release gate
(PRODUCT.md, R-02). Without it, no one can switch to kora.

**Independent Test**: Import the sanitized Pocket Casts fixture and each format
fixture, then compare the resulting subscription list and import report with
the expected results in the fixture.

**Acceptance Scenarios**:

1. **Given** a sanitized Pocket Casts subscription export, **When** the listener
   imports it, **Then** every show in the file becomes exactly one subscription
   with its title and feed address, and the report counts match the file.
2. **Given** an export whose content is on a single line, or whose outlines
   spread attributes across several lines, **When** it is imported, **Then** the
   result equals the same export in conventional formatting.
3. **Given** shows nested inside folders, **When** the file is imported,
   **Then** every show is imported and the folders themselves are not treated as
   shows.
4. **Given** titles that contain escaped characters (named, decimal or
   hexadecimal entities, including an escaped ampersand), **When** the file is
   imported, **Then** each title reads exactly as the source app displayed it,
   decoded once.
5. **Given** a file that lists the same feed more than once, or a feed the
   listener already follows, **When** it is imported, **Then** no duplicate
   subscription is created and the report lists it as a duplicate.
6. **Given** a file that is not OPML, is truncated or cannot be read, **When**
   the listener imports it, **Then** kora reports that the file could not be
   imported, adds no subscriptions, and never presents the result as an empty
   but successful import.
7. **Given** a valid file in which some entries lack a feed address or use an
   unsupported address, **When** it is imported, **Then** the valid entries are
   imported and each skipped entry is reported with its position, title and
   reason.

---

### User Story 2 - Take my subscriptions with me (Priority: P2)

A listener exports their kora subscriptions as an OPML file that other podcast
apps can import. If some feeds are private (their address carries a
credential), the listener is told which shows are affected and chooses what to
do before anything is written.

**Why this priority**: Portability works in both directions (R-02), and private
feed addresses are credentials (AGENTS.md, PRODUCT.md). Export follows import
because import is the release gate's first step.

**Independent Test**: Export a fixture subscription list that includes
synthetic private feeds, check each choice's output, and import each export
back to confirm the round trip.

**Acceptance Scenarios**:

1. **Given** subscriptions with no private feeds, **When** the listener exports
   them, **Then** the file imports into kora (and is valid OPML for other apps)
   with the same titles and feed addresses.
2. **Given** subscriptions that include private feeds, **When** the listener
   starts an export, **Then** kora names the affected shows and requires an
   explicit choice before writing: include them, leave them out, or cancel.
3. **Given** the listener chooses to leave private feeds out, **When** the
   export is written, **Then** no private feed address appears anywhere in the
   file.
4. **Given** titles with characters that need escaping, **When** they are
   exported and imported again, **Then** the titles are unchanged.

---

### User Story 3 - Add a show and see its episodes correctly (Priority: P3)

A listener adds a show by entering its feed address. kora reads the feed and
lists its audio episodes with titles, publication dates, durations and
chapters. Non-audio entries are left out, and a feed that cannot be read gives
a clear error.

**Why this priority**: Adding by address is part of R-02, and correct episode
and chapter data is what the library (#78) and playback (#79) build on.
Fetching the feed over the network belongs to the Apple apps (#76); this story
covers checking the address and reading the feed content supplied to the
shared core.

**Independent Test**: Validate a table of entered addresses, and read RSS and
Atom fixtures, comparing episode and chapter output with expected results.

**Acceptance Scenarios**:

1. **Given** an entered address with a supported scheme, or a common podcast
   link form that maps to one, **When** the listener adds it, **Then** it is
   accepted in a single canonical form; unsupported or malformed addresses are
   rejected with a reason.
2. **Given** an RSS or Atom feed with audio and non-audio entries, **When** it is
   read, **Then** only audio episodes are listed, each with the metadata the
   feed provides.
3. **Given** episodes that carry chapter markers, in RSS or Atom, **When** the
   feed is read, **Then** each episode lists its own chapters in time order, and
   no episode receives another episode's chapters.
4. **Given** malformed feed content, **When** it is read, **Then** the listener
   sees an error that does not include the feed's private address.

---

### User Story 4 - Episodes keep their identity when a feed changes (Priority: P4)

When a show's feed is refreshed and its publisher has changed an episode's
audio address, title or order, or moved the feed, kora recognizes the same
episodes. Nothing is duplicated, and anything the listener attached to an
episode (queue position, progress, played state) can stay with it.

**Why this priority**: Stable show and episode identity is required by R-03 and
is the foundation for the library, queue and sync (#78, #83). It comes last in
this spec because it builds on correct feed reading (Story 3).

**Independent Test**: Reconcile pairs of feed snapshots (before and after a
change) and compare the matched, new and missing episodes with the expected
results for each fixture.

**Acceptance Scenarios**:

1. **Given** a refreshed feed in which an episode's audio address changed but its
   publisher identifier did not, **When** it is reconciled, **Then** it matches
   the existing episode and no duplicate appears.
2. **Given** an episode whose title or description was edited, **When** it is
   reconciled, **Then** it keeps its identity and takes the new metadata.
3. **Given** a feed without publisher identifiers, **When** it is reconciled,
   **Then** episodes are matched by the fallback rules in Decision D2, and any
   episode that cannot be matched with confidence is reported as new rather
   than silently merged.
4. **Given** an episode that disappears from the feed, **When** it is
   reconciled, **Then** it is reported as missing from the source, not deleted,
   so the library (#78) can decide what to keep.
5. **Given** a feed that announces a new address, **When** it is reconciled,
   **Then** the show keeps its identity and the new address is reported.

---

### Edge Cases

- An OPML file with a byte-order mark, a declared non-UTF-8 encoding, or
  `text`/`title` attributes that differ for the same outline.
- The same feed listed under different address forms (letter case in the host,
  trailing slash, `http` and `https`, podcast link schemes).
- Very large exports (thousands of shows) and very large feeds (thousands of
  episodes).
- Outlines with feed types other than RSS, and OPML that also lists non-podcast
  links.
- Feeds whose entries share an identifier, or reuse an identifier for a
  different episode.
- Chapter markers that are out of order, overlap, or start after the episode's
  duration.
- A private feed address embedded in an error, report or export by accident.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Import MUST read OPML regardless of line breaks, whitespace or
  attribute layout, and MUST include outlines nested at any depth.
- **FR-002**: Import MUST decode XML entities exactly once, including named,
  decimal and hexadecimal character references.
- **FR-003**: Import MUST distinguish an unreadable, non-OPML or truncated file
  (an error that imports nothing) from a valid file with no subscriptions (an
  empty success).
- **FR-004**: Import MUST produce a report with counts of imported, duplicate
  and skipped entries, and a reason, position and title for each skipped entry.
- **FR-005**: Import MUST detect duplicates within the file and against
  existing subscriptions, using the address-equivalence rules in FR-009.
- **FR-006**: Export MUST produce OPML that kora can re-import with identical
  titles and feed addresses.
- **FR-007**: Kora MUST identify feed addresses that carry credentials (for
  example user information, or tokens in the query or path) and treat them as
  secrets in every report, error and export.
- **FR-008**: Export MUST require an explicit listener choice (include, leave
  out, or cancel) when private feeds are present, and MUST NOT write any private
  address unless the listener chose to include them.
- **FR-009**: Kora MUST accept and validate a listener-entered feed address,
  convert common podcast link forms to a canonical address, and reject
  unsupported schemes with a reason.
- **FR-010**: Reading a feed MUST list audio episodes only, with title,
  publication date, duration and chapters when the feed provides them, for
  both RSS and Atom.
- **FR-011**: Chapters MUST be associated with the episode that contains them
  and listed in time order.
- **FR-012**: Kora MUST assign each show and episode an identity that is not
  derived from its audio address and stays the same across refreshes,
  following the matching rules chosen in Decision D2.
- **FR-013**: Reconciling a refreshed feed MUST report matched, new and missing
  episodes and changed show addresses, without deleting anything.
- **FR-014**: The shared core MUST NOT make network requests; it works only on
  content the apps supply, and makes no catalog or recommendation requests.
- **FR-015**: Errors and reports MUST identify entries by position and title,
  never by a private feed address.

### Key Entities

- **Subscription entry**: a show listed in an OPML file: title as given and feed
  address, plus its position in the file. Not a library record.
- **Import report**: the outcome of one import: imported, duplicate and skipped
  entries with reasons.
- **Feed address**: a validated, canonical address, with a flag when it carries
  a credential.
- **Show identity**: a stable kora identifier for a show, linked to its current
  and previous feed addresses.
- **Episode identity**: a stable kora identifier for an episode, linked to the
  source keys used to match it (publisher identifier, audio address,
  publication details).
- **Reconciliation result**: matched, new and missing episodes and any show
  address change for one refresh.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of shows in the sanitized Pocket Casts fixture and in every
  format fixture (single-line, multi-line attributes, nested, entities,
  duplicates) are imported exactly once, with report counts that match the
  expected results.
- **SC-002**: Every malformed or non-OPML fixture produces an import error and
  adds zero subscriptions; none is reported as an empty success.
- **SC-003**: An export followed by an import reproduces 100% of titles and
  feed addresses for the fixture subscription lists.
- **SC-004**: When private feeds are left out, zero private addresses appear in
  the export; in every report and error fixture, zero private addresses appear.
- **SC-005**: Across all refresh fixtures (changed audio address, edited
  metadata, reordering, feed move), zero duplicate episodes are produced, and
  every episode with a publisher identifier keeps its identity.
- **SC-006**: Every RSS and Atom chapter fixture lists each episode's own
  chapters in time order, with no chapters assigned to the wrong episode.

## Assumptions

- The Apple apps (#76) fetch feeds and read files; this spec covers the shared
  core's handling of the supplied content. Adding a show end-to-end is verified
  when #76 exists.
- Saving subscriptions and identities in encrypted storage belongs to the
  library and vault work (#78, #82). This spec defines identities and matching,
  not their storage.
- The Pocket Casts fixture is built from a real export sanitized by the
  maintainer (synthetic titles and public example addresses only), so its
  structure matches what Pocket Casts writes.
- OPML folders are not kept as kora organization; richer organization follows
  alpha (A-04).
- Performance budgets come from the first vertical slice (N-02); this spec
  invents no performance numbers, but it includes large fixtures.
- The dormant terminal player uses this parser on a best-effort basis
  (ADR-007); changes here don't have to keep it compiling.

## Traceability *(mandatory)*

- **Release requirements**: R-02 (subscription portability), R-03 (stable IDs
  and refresh reconciliation; library browsing and search belong to #78), N-01
  (no catalog requests), N-04 (private addresses and sanitized fixtures).
- **Issue**: #77
- **Related ADRs**: [ADR-006](../../docs/adr/006-apple-first-podcast-pivot.md),
  [ADR-007](../../docs/adr/007-shared-core-and-dormant-cli.md),
  [ADR-008](../../docs/adr/008-encrypted-vault-and-icloud.md)

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-14 at commit `776992d` (`kora-feed` is unchanged since
`2f6cca9`). "Probe" rows come from a throwaway program that called `kora-feed`
from outside the repository; it was not committed.

| Surface | Current behavior | Source |
| --- | --- | --- |
| OPML import, layout | Reads line by line and only examines lines that start with `<outline`. A single-line export imports nothing; an outline with attributes on separate lines is skipped. | [opml.rs](../../crates/kora-feed/src/opml.rs) `import_opml`; probe |
| OPML import, entities | Replaces five named entities in sequence, so `&amp;lt;` becomes `<` (decoded twice); numeric references such as `&#38;` are left as written. | `unescape_xml`; probe |
| OPML import, invalid input | Non-OPML input (plain text, JSON, HTML) returns an empty success, not an error. | test `parse_non_xml_returns_empty`; probe |
| OPML import, duplicates | The same feed listed twice produces two entries. | probe |
| OPML import, nesting | Nested outlines on separate lines are imported; folder outlines without a feed address are skipped. | tests `parse_nested_outline_groups`, `import_skips_outlines_without_xml_url` |
| OPML import, attribute case | Only `xmlUrl`, `xmlurl` and `XMLURL` are recognized; the mixed-case test uses the conventional spelling only. | `import_opml`; test `import_handles_mixed_case_attributes` |
| OPML export | Writes every entry, including any credential-bearing address, with no warning; escapes `&`, `<`, `>` and `"`. | `export_opml`; tests `export_escapes_xml_entities`, `round_trip_with_special_chars` |
| Feed reading | Parses supplied RSS/Atom bytes, keeps entries with an `audio/` enclosure or link, and takes title, duration and publication date. Malformed input is an error. | [feed.rs](../../crates/kora-feed/src/feed.rs); tests `parses_metadata_and_filters_non_audio_without_losing_chapters`, `malformed_feed_is_an_error` |
| Chapters | Scans raw `<item>` blocks line by line and pairs them with entries by position. Atom `<entry>` chapters are dropped; end times are computed before sorting. | `extract_all_item_chapters`; [chapters.rs](../../crates/kora-feed/src/chapters.rs); probe; [crate README](../../crates/kora-feed/README.md) |
| Identity | No show or episode identity and no reconciliation exist; publisher identifiers are not read. | [crate README](../../crates/kora-feed/README.md); `ParsedEpisode` |
| Address validation | Entered addresses are not validated or canonicalized. | `parse_feed_bytes` takes the URL as given |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Defines show and episode identities and
  matching rules that the library (#78) will persist inside the vault (#82).
  OPML is a portable, versioned external format; kora writes OPML 2.0. Nothing
  is stored by this spec, so there is no migration. The provisional types stay
  out of any persisted schema.
- **Encryption, keys, and secrets**: Private feed addresses are credentials. The
  core flags them; reports and errors never contain them; export writes them
  only after an explicit choice. OPML is the plaintext exception in PRODUCT.md,
  so the listener's choice is informed before export. No keys are involved.
- **Interruption and recovery**: Import and reconciliation produce results
  without side effects. The caller applies them, so an interrupted import or
  refresh leaves the existing library unchanged. An invalid file imports
  nothing.
- **Privacy**: No network requests from the core, and no catalog or
  recommendation lookups. Fixtures use synthetic titles and example addresses
  only. No logging in the core; errors identify entries by position and title.

## Out of scope

- Fetching feeds, HTTP caching, redirects and authentication (#76 and the Apple
  apps).
- Storing subscriptions, identities or user state, and encryption at rest (#78,
  #82).
- Importing historical queues, positions, played state, playlists or folders
  (A-04).
- Directory search or recommendations.
- User interface for import, export and add-by-address (#86); this spec
  defines behavior and messages, not screens.
- Keeping the dormant terminal player compatible.

## Decisions

### D1: How to read XML

- **Options**: A: adopt a maintained XML parsing library for OPML and chapters
  (needs an approved change to the dependency list in
  `scripts/check-boundaries.py`); B: rewrite the hand-written scanner to handle
  layout and entities; C: rely on the existing feed library's parser for feeds
  and use A or B for OPML only.
- **Recommendation**: A. It is the only option that handles arbitrary layout,
  entities, encodings and truncation reliably; B repeats the current class of
  bugs. The plan names the library and checks its maintenance and licence.
- **Status**: Accepted 2026-12-14: option A (maintainer)

### D2: Episode identity and matching rules

- **Options**: A: kora assigns an opaque identity and matches refreshed
  entries by publisher identifier, then by audio address, then by title plus
  publication date; anything uncertain is new. B: derive identity from the
  publisher identifier alone; entries without one are always new. C: derive
  identity from a hash of the source keys.
- **Recommendation**: A. An opaque identity survives a changed publisher
  identifier or address, the ordered fallback covers feeds without
  identifiers, and refusing uncertain matches avoids silently merging two
  episodes. C breaks when any hashed key changes.
- **Status**: Accepted 2026-12-14: option A (maintainer)

### D3: What counts as a private feed address, and the export default

- **Options**: A: flag addresses with user information or a credential-like
  query or path segment (token, key, auth, a long random segment), and preselect
  "leave out" in the export choice; B: the same detection, with no preselected
  answer; C: flag only addresses with user information.
- **Recommendation**: A. Broad detection with a safe default leaks nothing
  unless the listener opts in; false positives cost one extra choice. C misses
  the token-in-path form that most private podcast feeds use.
- **Status**: Accepted 2026-12-14: option A (maintainer)

### D4: Delivery slices

- **Options**: A: one spec, delivered as one PR per user story in priority
  order; B: split identity and reconciliation (Story 4) into a separate spec.
- **Recommendation**: A. The stories share fixtures and the XML decision, and
  each can be tested on its own. Revisit if planning shows Story 4 needs its own
  ADR.
- **Status**: Accepted 2026-12-14: option A (maintainer)

## Approval

<!--
  Only the maintainer approves. Add a row only when the maintainer states the
  approval in the session, then update **Status** at the top
  (Draft → Accepted → Implemented). Accepting a spec doesn't authorize
  planning or implementation.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-14 | Spec | Accepted by the maintainer, with D1-D4 decided as option A. Planning not yet authorized. |
| 2026-12-14 | Implemented | Marked implemented by the maintainer: delivered in #96 and #98; every task and verification row passes. R-02 still needs the app journey for adding a show by address (#76). |
