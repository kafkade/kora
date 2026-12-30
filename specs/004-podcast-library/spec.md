# Feature Specification: Podcast library, Up Next and resume

**Feature Branch**: `004-podcast-library`

**Created**: 2026-12-25

**Status**: Accepted

**Input**: User description: "Spec 004 for issue #78 (R-03, R-06, N-03): shows and
episodes, refresh without duplicates, search, Up Next, played state and resume.
Include adding a show by address and OPML import and export in the apps, which
finishes #77. Encrypted storage (#82) is paused until kafkade/kafkade-core has a
release, and kora must never ship a plaintext library. Build the rules and screens
now against a storage boundary, keep data in memory, and have the app say that
nothing is saved yet. Saving, offline reopening and crash tests come later in the
same spec."

## User Scenarios & Testing *(mandatory)*

The work has two stages:

- **Stage 1, now**: Stories 1 to 6. The library works while kora is open and is
  forgotten when it closes. The app says so.
- **Stage 2, blocked**: Story 7. The library is saved, encrypted. It can't start
  until `kafkade-core` has a release and #82 resumes.

Stage 1 alone can't close #78 or satisfy R-03, R-06 or N-03.

### User Story 1 - Add a show and browse its episodes (Priority: P1)

The listener enters a feed address, checks the preview and adds the show. It joins
their library, where they can open it, read its description, browse its episodes
and remove it. The app says plainly that nothing is saved yet.

**Why this priority**: Every other story needs a show in the library. It also
delivers the add-by-address part of #77.

**Independent Test**: Add a sanitized fixture feed on iPhone and Mac, compare the
show and its episode list with the fixture, remove it, then close and reopen kora
and confirm the library is empty.

**Acceptance Scenarios**:

1. **Given** a successful preview, **When** the listener adds the show, **Then** it
   appears in Library with the title and every audio episode from the preview,
   without retrieving the feed again.
2. **Given** a show already in the library, **When** the listener enters an
   equivalent address, or an address the show used before, **Then** kora says it's
   already there and offers to open it; no second copy is made.
3. **Given** a library with shows, **When** the listener opens one, **Then** its
   episodes are listed newest first, with title, date and duration where known.
4. **Given** any library content, **When** the listener looks at the main screens,
   **Then** they can read that nothing is saved yet and the library is forgotten
   when kora closes (D2).
5. **Given** a show with episodes in Up Next, **When** the listener removes the
   show, **Then** kora first says what will be lost, and on confirmation the show
   and its Up Next entries disappear (D5).
6. **Given** a library with shows, **When** kora closes and reopens, **Then** the
   library is empty and kora has left nothing from it on the device.

---

### User Story 2 - Refresh without duplicates or lost edits (Priority: P1)

The listener refreshes one show or all of them. New episodes appear. Episodes they
already have keep their place in Up Next, played state and position, even if the
publisher changed the audio address or the title.

**Why this priority**: This is the core of R-03. Every later feature depends on an
episode staying the same episode.

**Independent Test**: Add each before-and-after fixture pair from spec 001, set
listening state on its episodes, refresh, and compare the result with the expected
identities and state.

**Acceptance Scenarios**:

1. **Given** an episode that is in Up Next with a known position, **When** a refresh
   brings a new audio address for it, **Then** there is still one episode, with the
   same Up Next place, played state and position.
2. **Given** a refreshed feed that no longer lists an episode, **When** the listener
   opens the show, **Then** the episode is still there, marked "No longer in the
   feed", with its state intact.
3. **Given** no connection, a server error or a damaged feed, **When** a refresh
   fails, **Then** the show keeps everything it had, shows a specific reason, and
   can be retried.
4. **Given** a refresh of all shows where some fail, **When** it finishes, **Then**
   the others are updated and kora says how many failed and which.
5. **Given** a show removed while its refresh is running, **When** the feed arrives,
   **Then** the show does not come back.
6. **Given** a feed that announces a new address, **When** the new address works,
   **Then** the show moves to it, stays the same show, and is still recognized by
   its old address.

---

### User Story 3 - Import and export subscriptions (Priority: P1)

The listener brings their shows from another app by choosing an OPML file. kora
summarizes the file before doing anything, then adds the shows. They can export
their list at any time, with a clear choice about private feeds.

**Why this priority**: Subscription migration is a release gate (R-02), and this
finishes #77. While nothing is saved, export is also the only way to keep a list.

**Independent Test**: Import the sanitized Pocket Casts fixture (172 shows) on both
apps against a local test server, compare the counts, export, close kora, import the
export, and compare the lists.

**Acceptance Scenarios**:

1. **Given** an OPML file, **When** the listener chooses it, **Then** kora shows how
   many shows are new, already in the library or can't be added, before adding
   anything or contacting any server.
2. **Given** the summary, **When** the listener confirms, **Then** the new shows
   appear at once under the file's titles, and their episodes fill in as chosen in
   D8, with visible progress that can be stopped.
3. **Given** an import where some feeds fail, **When** it finishes, **Then** those
   shows stay in the library with their reason and a way to retry.
4. **Given** a file that is damaged or isn't OPML, **When** the listener chooses it,
   **Then** kora says so and the library is unchanged.
5. **Given** a library with private feeds, **When** the listener exports, **Then**
   kora names the affected shows and offers to leave them out (the default), include
   them, or cancel. Including them comes with a warning that anyone who has the file
   can read the addresses.
6. **Given** an exported file, **When** it is imported into an empty library,
   **Then** the same shows and titles return, except any that were left out.

---

### User Story 4 - Up Next and played state (Priority: P2)

The listener builds a queue by hand: add an episode to the top or the end, reorder
it, remove it. They can mark any episode played or unplayed.

**Why this priority**: R-06's queue is what the player (#79) will play from. It
needs Stories 1 and 2 first.

**Independent Test**: On both apps, build a queue from two shows, reorder it with
touch, with the keyboard and with VoiceOver, mark episodes played and unplayed, and
compare with the expected order.

**Acceptance Scenarios**:

1. **Given** an episode, **When** the listener chooses "Play next" or "Add to end",
   **Then** it appears at the top or end of Up Next exactly once. If it was already
   there, it moves.
2. **Given** a queue, **When** the listener reorders or removes entries, **Then** the
   order is what they chose, and a refresh doesn't change it.
3. **Given** an episode in Up Next, **When** it's marked played, **Then** it shows
   "Played" and leaves Up Next (D4).
4. **Given** a played episode, **When** it's marked unplayed, **Then** it shows as
   unplayed and starts from the beginning. It doesn't rejoin Up Next.
5. **Given** newly refreshed episodes, **When** the listener opens Up Next, **Then**
   nothing has been added that they didn't add.

---

### User Story 5 - Resume where you stopped (Priority: P2)

kora remembers how far the listener got in each episode. Listening moves the
position forward, and deliberately going back is respected. Stopping partway never
counts as finishing.

**Why this priority**: Resume is half of R-06, and its rules must be settled before
the player (#79) reports positions to them. Stage 1 delivers the rules and how
progress looks, not a player (D3).

**Independent Test**: Run a table of listening sequences through the shared rules and
compare position and played state; show the resulting states on each screen using
test data.

**Acceptance Scenarios**:

1. **Given** an episode stopped partway, **When** it's opened again, **Then** its
   position is where it stopped, it shows the time left, and it isn't played.
2. **Given** an episode at 40 minutes, **When** the listener deliberately seeks back
   to 10 minutes and stops, **Then** it resumes from 10 minutes.
3. **Given** an episode at 40 minutes with no later seek, **When** an ordinary
   progress report of 35 minutes arrives late, **Then** the position stays at 40
   minutes.
4. **Given** an episode that reaches its end, **When** playback finishes, **Then** it
   becomes played and leaves Up Next (D4).
5. **Given** a played episode, **When** it's started again, **Then** it begins at the
   start and is no longer marked played.
6. **Given** a Stage 1 build, **When** the listener uses kora, **Then** no control
   suggests that playback works.

---

### User Story 6 - Search the library (Priority: P2)

The listener types part of a title and sees matching shows and episodes from their
own library. Nothing is sent anywhere.

**Why this priority**: R-03 requires it, and a 172-show import is hard to use
without it. It depends on Stories 1 to 3.

**Independent Test**: With a large test library and networking disabled, search for
known titles with different capitals and accents, and compare the results.

**Acceptance Scenarios**:

1. **Given** a library, **When** the listener types part of a title, **Then**
   matching shows and episodes appear in separate groups, ignoring capitals and
   accents.
2. **Given** a result, **When** the listener opens it, **Then** it offers the same
   actions as in the library.
3. **Given** no match, **When** the search finishes, **Then** kora says so and that it
   searches only this library.
4. **Given** no network connection, **When** the listener searches, **Then** results
   are the same, and no request is ever made for a search.

---

### User Story 7 - Keep the library (Priority: P1, blocked by #82)

> **Moved to spec 006** (decision D1 A, 2026-12-29): this story, FR-037 to FR-041
> and SC-009 to SC-011 are specified and verified in
> [spec 006](../006-encrypted-library-storage/spec.md); FR-041 continues as its
> FR-017. The text below is kept as it was accepted.

The library survives closing kora, restarting the device and losing the connection.
Everything is stored encrypted, and a crash never damages or empties it.

**Why this priority**: Without it kora isn't usable daily, and R-03, R-06 and N-03
can't pass. It comes last only because the shared encrypted storage isn't released.

**Independent Test**: Build a library, stop the app abruptly at scripted moments,
reopen it with networking disabled, compare every value, and scan all files for
known titles and addresses.

**Acceptance Scenarios**:

1. **Given** a library with shows, a queue, played episodes and positions, **When**
   kora is closed and reopened offline, **Then** all of it is there.
2. **Given** kora stops abruptly during a change, an import or a refresh, **When** it
   reopens, **Then** each change is either complete or absent, and earlier data is
   intact.
3. **Given** the library can't be unlocked or is damaged, **When** kora opens,
   **Then** it says so, leaves the files untouched, and never starts an empty or
   unencrypted library in their place.
4. **Given** a removed show, **When** kora reopens and refreshes, **Then** the show
   stays removed.
5. **Given** a build that saves, **When** the listener uses it, **Then** no text says
   that nothing is saved.

---

### Edge Cases

- iPhone closes kora in the background to free memory: in Stage 1 this empties the
  library too. The notice covers it, and the library reopens empty, not broken.
- A feed has no episodes, or thousands: the show is added either way, and long lists
  stay usable.
- A feed repeats publisher IDs or omits them: matching follows ADR-009; uncertain
  matches become new episodes instead of merging two.
- An episode has no title or date: it's shown as "Untitled episode", and undated
  episodes come last.
- A published duration is missing or wrong: time left is hidden or shown as zero,
  never negative, and the finishing rule uses the length known during playback, not
  the published one.
- An announced new address belongs to another show in the library: the move is
  ignored, and the two shows stay separate.
- A feed announces a chain or loop of new addresses: kora follows one move per
  refresh.
- An import contains a private feed: it's imported, and no message shows its address.
- An import is stopped halfway: added shows remain, and unread ones can be refreshed.
- An OPML file is extremely large: kora refuses it above a documented limit.
- Two refreshes of one show overlap: only one runs.
- The listener reorders Up Next while a refresh finishes: their order wins.
- Search text contains only spaces or symbols: no error.

## Requirements *(mandatory)*

### Functional Requirements

#### Library and shows (Story 1)

- **FR-001**: The listener MUST be able to add a show from a successful preview of
  its address, and find it in the library, on both apps.
- **FR-002**: The library MUST NOT hold the same feed twice. Equivalent addresses and
  a show's earlier addresses count as the same feed.
- **FR-003**: Each show and episode MUST get an identity allocated by kora when it
  joins the library, never derived from source data (ADR-009). A preview that isn't
  added gets none.
- **FR-004**: What the publisher says (titles, dates, addresses) MUST be kept apart
  from what the listener did (subscription, queue, played state, position), so
  updating the first can't change the second.
- **FR-005**: Shows MUST be listed by title, and episodes newest first. Each episode
  MUST show in words whether it's played, in progress, in Up Next or no longer in
  the feed.
- **FR-006**: Removing a show MUST ask for confirmation, say what is lost, and follow
  D5.
- **FR-007**: kora MUST NOT add a show, or bring back a removed one, without an
  explicit action by the listener.

#### Nothing is saved yet (Stage 1)

- **FR-008**: Until Story 7 is delivered, both apps MUST state that nothing is saved
  and that the library is forgotten when kora closes: as chosen in D2, and also
  where the listener adds or imports shows. VoiceOver MUST be able to read it.
- **FR-009**: Until Story 7 is delivered, kora MUST NOT write any library content to
  the device: no titles, addresses, queue, positions, searches or feed copies, in
  files, preferences, caches, saved window or screen state, system search, recent
  file lists or logs. A file the listener exports is the only exception.
- **FR-010**: The rules and screens MUST reach library data only through one storage
  boundary, so saving can be added without changing them. kora MUST NOT contain an
  unencrypted way to save the library, even for development or tests.

#### Refresh (Story 2)

- **FR-011**: The listener MUST be able to refresh one show or all shows. When else
  kora refreshes follows D6.
- **FR-012**: A refresh MUST match episodes by ADR-009's rules, keep each matched
  episode's identity and listening state, and update its published details.
- **FR-013**: A refresh MUST NOT delete an episode. One missing from the feed MUST
  stay, labelled, and lose the label if it returns.
- **FR-014**: A failed or cancelled refresh MUST leave the show as it was. Its reason
  MUST be shown without an address, and retry MUST be possible.
- **FR-015**: Refreshing many shows MUST limit how many feeds are retrieved at once,
  show progress, be stoppable, and continue when one fails.
- **FR-016**: A show MUST follow its feed's announced new address only after that
  address returns a readable feed, keeping its identity and remembering earlier
  addresses.
- **FR-017**: Feeds MUST be retrieved over secure connections only, within the
  preview's existing size, time and redirect limits. Plain `http` addresses follow
  D7.

#### Import and export (Story 3)

- **FR-018**: The listener MUST be able to choose an OPML file on both apps and see a
  summary (new, already in the library, can't be added with reasons) before
  anything is added or contacted.
- **FR-019**: A confirmed import MUST add shows as chosen in D8, and MUST NOT change
  shows already in the library.
- **FR-020**: An unreadable, truncated, oversized or non-OPML file MUST be refused
  with its own message and change nothing.
- **FR-021**: The listener MUST be able to export all shows to an OPML file in a
  place they choose, using each show's current title and address.
- **FR-022**: An export with private feeds MUST name those shows without their
  addresses, and require a choice: leave out (default), include after a warning, or
  cancel.
- **FR-023**: kora MUST NOT keep a copy of an imported or exported file, including
  after a failed or cancelled operation.

#### Up Next and played state (Story 4)

- **FR-024**: The listener MUST be able to add an episode to the top or end of Up
  Next, reorder it and remove it. An episode MUST NOT appear more than once.
- **FR-025**: Up Next MUST change only through the listener's actions, including
  removing a show, and D4's finishing rule. Refreshes and imports MUST NOT change
  it.
- **FR-026**: The listener MUST be able to mark an episode played or unplayed.
  Marking it played MUST remove it from Up Next; marking it unplayed MUST reset its
  position to the start.

#### Resume (Story 5)

- **FR-027**: The shared rules MUST distinguish ordinary forward progress from a
  deliberate seek: progress keeps the furthest position since the last seek, and a
  seek in either direction sets it (ADR-013).
- **FR-028**: An episode MUST become played only through an explicit mark or D4's
  finishing rule. Other partial listening MUST NOT mark it played.
- **FR-029**: Starting a played episode again MUST begin at the start and clear its
  played state.
- **FR-030**: Library rules MUST NOT start playback.
- **FR-031**: Queue, played, position and subscription changes MUST be expressed as
  the changes ADR-013 defines, so sync (#83) can carry them without redefining what
  they mean.

#### Search (Story 6)

- **FR-032**: The listener MUST be able to search show and episode titles in the
  library, ignoring capitals and accents. Results MUST come only from the library,
  and search MUST NOT make a network request or keep the terms.

#### Both apps

- **FR-033**: Launching kora MUST NOT make a network request (spec 002, FR-004).
- **FR-034**: Every screen MUST have clear empty, loading and error states, and work
  with VoiceOver, Dynamic Type, light and dark mode and reduced motion. On Mac,
  every action MUST be possible with the keyboard. Status MUST NOT depend on colour
  alone.
- **FR-035**: Every action MUST exist on both apps, following each platform's
  conventions and the layout chosen in D1.
- **FR-036**: Messages, logs and errors MUST NOT contain feed addresses, and logs
  MUST NOT contain titles, searches or listening state.

#### Saving (Story 7, Stage 2)

These requirements moved to [spec 006](../006-encrypted-library-storage/spec.md)
(D1 A); FR-041 is its FR-017.

- **FR-037**: The library MUST be saved only through the approved encrypted storage
  from #82, with no unencrypted fallback.
- **FR-038**: Shows, episodes, matching details, Up Next, played state and positions
  MUST be intact after closing, restarting and reopening offline.
- **FR-039**: Every change MUST be saved completely or not at all, including across an
  abrupt stop.
- **FR-040**: A library that can't be unlocked or read MUST be reported and left
  untouched, never replaced.
- **FR-041**: D10's identity question MUST be settled before any build saves a
  library.

### Key Entities

- **Show**: A subscription in the library. It has kora's identity, published details
  (title, description), a current address, earlier addresses, and the result of its
  last refresh.
- **Episode**: Belongs to one show. It has kora's identity, published details (title,
  date, duration, audio address, chapters), the details used to match it at the
  next refresh, and whether the feed still lists it.
- **Listening state**: What the listener did with an episode: position, played or
  not, and the order of their deliberate actions. Never changed by a refresh.
- **Up Next entry**: One episode's place in the listener's queue.
- **Import summary**: Counts, titles and reasons from one file. It exists only until
  the import is confirmed or cancelled.
- **Library change**: One listener action, in the form ADR-013's merge rules use.
- **Storage boundary**: The single point through which library data is read and
  changed: in memory in Stage 1, encrypted storage in Stage 2.

## Success Criteria *(mandatory)*

### Measurable Outcomes

#### Stage 1

- **SC-001**: Every spec 001 before-and-after refresh fixture gives its expected
  identities in the library, with zero deletions and zero changes to queue, played
  state or position. Refreshing an unchanged feed twice changes nothing.
- **SC-002**: The 172-show fixture imports on both apps with its expected counts.
  Exporting it with private feeds included and importing the result into an empty
  library gives the same titles and addresses.
- **SC-003**: After a scripted session (add, import, refresh, search, queue, mark,
  export, cancel, force a failure, quit), a scan of everything kora wrote to its
  storage finds zero of the known titles, addresses, search terms or positions.
- **SC-004**: At least 10,000 generated sequences of listening, queue, refresh and
  removal actions give exactly the state that ADR-013's rules and this spec
  predict.
- **SC-005**: Launching and searching make zero network requests. Previewing,
  refreshing and importing contact only the servers of the shows involved,
  including their redirects and announced addresses.
- **SC-006**: Every screen and state in Stories 1 to 6 passes the automated
  accessibility checks used in spec 002, and the queue can be built and reordered
  using only the keyboard on Mac and only VoiceOver on iPhone.
- **SC-007**: With 200 shows and 50,000 episodes, opening a show, searching and
  scrolling are measured on the maintainer's iPhone and Mac and recorded as an N-02
  baseline. No budget is claimed.
- **SC-008**: Someone who hasn't seen kora can say correctly, after adding one show,
  what happens to it when the app closes.

#### Stage 2

These criteria moved to [spec 006](../006-encrypted-library-storage/spec.md) (D1 A).

- **SC-009**: After closing and reopening offline, 100% of shows, episodes, queue
  order, played states and positions are intact on both apps.
- **SC-010**: Across at least 1,000 abrupt stops during changes, imports and
  refreshes, every reopened library is readable and holds each change completely or
  not at all.
- **SC-011**: SC-003's scan, repeated on a build that saves and including its
  journals and temporary files, still finds zero readable values.

## Assumptions

- No kora build has listeners or saved data, so nothing needs migrating.
- Stage 1 builds are for development and the maintainer's own testing. Nothing here
  authorizes distributing them.
- Search covers titles only, not descriptions or show notes.
- A newly added show's episodes are all unplayed. There are no unplayed counts or
  badges, so a long back catalogue doesn't look like a to-do list.
- An episode counts as in progress once its position passes 10 seconds, so opening
  one by accident leaves no mark.
- Imported titles are used until a show's feed has been read. Folders in an OPML
  file are flattened, as in spec 001.
- Screens use system components and colours. The app tint and the full journey audit
  stay with #86.
- Rust owns these rules and Swift owns the screens and network requests, as
  `AGENTS.md` requires. The plan settles the package and interface changes, including
  any update to the active-boundary guard.
- The interface is English-only for alpha.

## Traceability *(mandatory)*

- **Release requirements**: R-03, R-06, N-03 (complete only with Stage 2); R-02
  (Story 3 and add by address); contributes to R-10, N-01, N-02 and N-04
- **Issue**: [#78](https://github.com/kafkade/kora/issues/78); finishes
  [#77](https://github.com/kafkade/kora/issues/77); Stage 2 needs
  [#82](https://github.com/kafkade/kora/issues/82)
- **Related ADRs**: [ADR-007](../../docs/adr/007-shared-core-and-dormant-cli.md),
  [ADR-008](../../docs/adr/008-encrypted-vault-and-icloud.md),
  [ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md),
  [ADR-010](../../docs/adr/010-apple-app-foundation.md),
  [ADR-011](../../docs/adr/011-vault-storage-and-cryptography.md) and
  [ADR-013](../../docs/adr/013-merge-rules-tombstones-and-deletion.md)

Issue #78 lists #82 as a prerequisite. The maintainer asked on 2026-12-25 to build Stage 1
first, in memory, because #82 is
[paused for kafkade-core](https://github.com/kafkade/kafkade-core/blob/main/docs/roadmap.md#paused).

## Current behavior and evidence *(mandatory)*

Read from the code on 2026-12-25; the test suites were not rerun for this spec.

| Surface | Current behavior | Source |
| --- | --- | --- |
| Library screen | Always empty; says shows can't be saved and offers a preview | [LibraryView.swift](../../apple/Shared/LibraryView.swift) |
| Preview screen | Checks an address, retrieves the feed and lists episodes; no way to add it | [PreviewView.swift](../../apple/Shared/PreviewView.swift) |
| Feed retrieval | `https` only, 25 MB, 30 s idle and 60 s total, five redirects, no cache or cookies | [FeedPreviewService.swift](../../apple/KoraKit/Sources/KoraKit/FeedPreviewService.swift) |
| Plain `http` addresses | Accepted by the parser, refused by the preview. `feed://`, `pcast://` and similar become `http`, so they're refused too | [address.rs](../../crates/kora-feed/src/address.rs), [kora-ffi](../../crates/kora-ffi/src/lib.rs) |
| Boundary | Two operations, address check and feed preview; nothing kept between calls | [kora-ffi](../../crates/kora-ffi/src/lib.rs) |
| OPML | Import with report, export with private-feed choice; tested in Rust, not available in the apps | [opml.rs](../../crates/kora-feed/src/opml.rs) |
| Refresh matching | Implemented and tested in Rust; the apps don't use it | [identity.rs](../../crates/kora-feed/src/identity.rs) |
| Merge rules | Proven in the development-only prototype, which the apps must not use | [merge.rs](../../crates/kora-trust-lab/src/merge.rs) |
| Artwork and show notes | Not read from feeds | [feed.rs](../../crates/kora-feed/src/feed.rs) |
| Playback | None (#79) | No playback code in `apple/` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Stage 1 saves nothing. Stage 2 creates kora's
  first saved library, with its own version number; its format is planned with #82
  and `kafkade-core`. Identities and match details become permanent then, which is
  why D10 comes first.
- **Encryption, keys, and secrets**: Stage 1 adds none. Stage 2 uses the shared
  encrypted storage and fails closed. Feed addresses are treated as credentials
  throughout. OPML export stays an explicit plaintext exception, with a warning
  before private addresses are included.
- **Interruption and recovery**: In Stage 1, any stop loses the library, and an
  exported list is the only recovery. In Stage 2, changes are complete or absent.
  Interrupted refreshes and imports can be retried in both stages.
- **Privacy**: Refresh and import contact each show's own server, which learns the
  device's IP address and the show requested. Importing contacts many servers at
  once, so the summary says so first. There is no telemetry, directory or
  recommendation request.
- **Known limit, not verified**: The operating system may keep a picture of kora's
  last screen for the app switcher, and may move memory to disk. kora doesn't write
  these, so SC-003 doesn't count them, but its scan records any such picture. The
  N-04 review decides before Stage 2 ships whether to cover the screen.

## Out of scope

- Playing audio, the player and its controls (#79); downloads (#80).
- The encrypted storage itself (#82), sync (#83), backup (#84) and deletion
  features beyond removing a show (#85).
- Show notes, directory search, saved episodes, playlists, filters, folders and
  history lists (A-04).
- Adding new episodes to Up Next automatically, notifications, and badges.
- Importing another app's queue, positions or history.
- Sharing (R-10), the app tint, and the full accessibility audit (#86).
- The licence and document updates in #104.

## Decisions

Mockups for D1, D2 and D9 were prepared for the maintainer with this draft.

### D1: Where Library, Up Next and search live

- **Options**:
  - A: Two iPhone tabs, Library and Up Next, with search at the top of Library. On
    Mac, a sidebar with Up Next and the shows, and search in the toolbar.
  - B: Three iPhone tabs, with Search as its own. Mac as in A.
  - C: One iPhone screen, with Up Next above the shows. Mac as in A.
- **Recommendation**: A. Search covers only the library, so it belongs there, and a
  separate tab suggests a directory kora doesn't have. C gets crowded as the queue
  grows. A leaves room for the player above the tabs.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D2: How kora says nothing is saved

- **Options**:
  - A: A permanent note at the top of Library and Up Next on iPhone, and in the
    sidebar on Mac, with an export link once export exists.
  - B: A strip on every screen.
  - C: One message when the first show is added.
- **Recommendation**: A. It's there whenever the listener returns, without taking
  space from every screen. C is easily forgotten by the time the library is gone.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D3: Resume before there is a player

- **Options**:
  - A: Build and test the resume rules and how progress looks, with no playback
    controls. Listeners see progress when #79 arrives.
  - B: Add a basic player to this spec.
  - C: Leave resume entirely to #79.
- **Recommendation**: A. #79 then has settled rules to report to, and nothing in the
  app pretends to play. B pulls in background audio, interruptions and system
  controls, which are #79's work. C leaves part of #78 undone.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D4: When an episode counts as played

- **Options**:
  - A: When playback reaches the end, or stops within the last 30 seconds or last
    5% of the episode, whichever is shorter; and whenever the listener marks it.
    Either way it leaves Up Next.
  - B: Only at the very end, or when marked. It leaves Up Next as in A.
  - C: Past a larger share, such as 90%, or when marked. It leaves Up Next as in A.
- **Recommendation**: A. Skipping the closing credits still finishes an episode, but
  stopping five minutes before the end of an hour doesn't, as it would with C. B
  leaves many finished episodes at "10 seconds left". Finishing is recorded as an
  ordinary "played" change, so ADR-013's rules don't change.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D5: What removing a show removes

- **Options**:
  - A: Everything: its episodes, Up Next entries, played states and positions, after
    a confirmation. Adding it again later starts fresh.
  - B: The show and its Up Next entries, while keeping played states and positions
    out of sight in case it's added again.
  - C: Ask each time.
- **Recommendation**: A. Removed means removed, which fits kora's privacy promise.
  B is kinder after a mistake but keeps a hidden listening history. C asks a
  question most people can't judge. For sync, only the marker needed to stop the
  show returning is kept (ADR-013).
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D6: When kora refreshes

- **Options**:
  - A: Only when the listener asks, and when adding or importing.
  - B: Also when kora opens or returns to the front.
  - C: Also in the background.
- **Recommendation**: A for this spec. An in-memory library has nothing to refresh at
  launch, and B changes spec 002's promise of no network use at launch. Automatic
  refresh is worth having once the library is saved; decide it then, in its own
  issue.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D7: Shows with plain http addresses

- **Options**:
  - A: Try the same address over `https`, and never use `http`. If that fails, keep
    an imported show and say its server doesn't offer a secure connection.
  - B: Allow `http` after a warning.
  - C: Refuse these shows, as the preview does today.
- **Recommendation**: A. It gives old addresses, including `feed://` and `pcast://`
  links, a chance to work without exposing which shows someone follows. B lets
  anyone on the network read or change the feed. The Pocket Casts fixture has no
  `http` addresses. Audio addresses are decided with #79 and #80.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D8: What a confirmed import does

- **Options**:
  - A: Add every new show and read their feeds straight away, a few at a time.
  - B: Let the listener tick which shows to add first, then as A.
  - C: Add every show, but read each feed only when it's opened.
- **Recommendation**: A. Moving apps means bringing everything, and unwanted shows
  can be removed. B is a long list to work through; it can be added later. C
  contacts fewer servers but leaves search and dates empty.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D9: Show pictures

- **Options**:
  - A: Initials in a neutral tile for now. Publisher artwork becomes its own issue
    after saving works.
  - B: Publisher artwork now, kept only in memory.
  - C: Text only.
- **Recommendation**: A. Artwork means more servers to contact, and without storage
  every picture is downloaded again after each launch. A stored picture also reveals
  the show, so it needs encrypted storage. A keeps the space, so rows don't move
  later. B is the easiest to scan, at that cost.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D10: The same episode on two devices

ADR-009 has kora allocate each identity. If an iPhone and a Mac both refresh a show,
each gives the same new episode a different identity. The same happens when both
add the same show. ADR-013 merges by identity, so sync could show the episode twice
and split its progress. Neither ADR covers this.

- **Options**:
  - A: Build Stage 1 with ADR-009 as it is, and settle this before Stage 2 saves
    anything, by amending the ADRs. The likely answer is to use ADR-009's matching
    rules during sync to join two identities into one.
  - B: Settle it now, before planning Stage 1.
  - C: Leave it to sync (#83), and drop FR-041.
- **Recommendation**: A. In-memory identities are disposable, so nothing is lost by
  waiting, but C could mean changing identities in saved libraries. FR-041 enforces
  the order.
- **Status**: Accepted 2026-12-25: option A (maintainer)

### D11: Delivery

- **Options**:
  - A: Five pull requests: (1) the library rules and storage boundary, with tests;
    (2) add, browse, remove and refresh; (3) import and export; (4) Up Next, played
    state, progress display and search; (5) saving, after #82.
  - B: One pull request for Stage 1 and one for Stage 2.
  - C: Move Stage 2 to its own spec.
- **Recommendation**: A. Each part can be reviewed and tested alone. #77 can be
  closed after (3), once the maintainer has reviewed the evidence; #78 stays open
  until (5).
- **Status**: Accepted 2026-12-25: option A (maintainer)

## Approval

<!--
  Only the maintainer approves. Add a row only when the maintainer states the
  approval in the session, then update **Status** at the top
  (Draft → Accepted → Implemented). Accepting a spec doesn't authorize
  planning or implementation.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-25 | Spec | Accepted by the maintainer, with D1-D11 decided as option A. Planning not yet authorized. |
