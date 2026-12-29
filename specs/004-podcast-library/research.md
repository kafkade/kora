# Research: Podcast library, Up Next and resume

Decisions behind the [plan](plan.md). "Probed" means run on the maintainer's Mac on
2026-12-25 in a throwaway project outside the repository.

## R1: Where the rules live

- **Decision**: A new crate, `kora-library`, over a `LibraryStore` trait, with an
  in-memory store. `kora-ffi` exposes it as one `Library` object
  ([ADR-017](../../docs/adr/017-library-core-and-storage-boundary.md)).
- **Rationale**: The rules stay testable without Apple tools and survive the change
  of storage. `kora-feed` may not hold listening state.
- **Alternatives considered**: See ADR-017.

## R2: Faults with state

- **Decision**: One lock serializes changes and guards no data. Reads and planning
  hold only a read lock on the store; `commit` alone takes the write lock. A fault
  while planning is ignored by the next call. A fault in `commit` reports
  `LibraryUnavailable` from then on.
- **Rationale**: Probed: a panic under a read guard doesn't poison an `RwLock`, and
  does poison the `Mutex` held with it. The mutex guards nothing, so its poison can
  be cleared safely.
- **Alternatives considered**: One mutex around everything (any fault while reading
  disables the library); clearing all poison (might continue with half a change).

## R3: Bindings for an object

- **Decision**: UniFFI's `Object`, already used by the trust lab. Extend
  `apple.py`'s export check to reject a non-throwing `open func` or `convenience
  init` in a generated class.
- **Rationale**: The generated class is `Sendable`, and methods with `Result` become
  `throws`. The current check matches only top-level `public func`, so a method that
  can't throw would pass it unnoticed.
- **Alternatives considered**: Free functions taking a handle number (hand-made
  lifetime management).

## R4: Identities

- **Decision**: 16 random bytes from `getrandom`, drawn in `kora-ffi` before a change
  is planned. IDs cross to Swift as bytes, wrapped in distinct `ShowID` and
  `EpisodeID` types. A failure to get randomness is an error and changes nothing.
- **Rationale**: Follows ADR-009. `getrandom` 0.4.4 is already in `Cargo.lock`.
  Joining the IDs of two devices is
  [#105](https://github.com/kafkade/kora/issues/105); the library keeps match keys,
  `podcast:guid` and all addresses so that it can be solved without an ID migration.
- **Alternatives considered**: UUID strings (longer, no benefit); IDs from Swift
  (splits the rule across languages).

## R5: Listening rules and ADR-013

- **Decision**: Each action becomes ADR-013 operations with an increasing local
  counter. Per episode the library keeps the latest seek with its counter, the
  furthest progress since it, and played state, queue membership and queue position
  with their counters.

  | Action | Operations |
  | --- | --- |
  | Add, remove a show | `Subscribe`, `Unsubscribe` |
  | Play next, add to end | `QueueInsert`, or `QueueMove` if already queued |
  | Reorder, remove from Up Next | `QueueMove`, `QueueRemove` |
  | Mark played | `MarkPlayed`, then `QueueRemove` if queued |
  | Mark unplayed | `MarkUnplayed`, then `Seek` to 0 |
  | Progress, deliberate seek | `Advance`, `Seek` |
  | Stop near the end, or finish | `Advance`, `MarkPlayed`, then `QueueRemove` if queued |
  | Start a played episode | `Seek` to 0, `MarkUnplayed` |

- **Rationale**: No new operation is needed. Queue positions use ADR-013's
  fractional index strings, so a move changes one entry.
- **Not included**: Merging changes from other devices, change IDs, device IDs and a
  kept log. They belong to #83; the counter and operation types leave room for them.
- **Alternatives considered**: Storing only the final values (loses what the merge
  needs); building the full merge now (unused code).

## R6: Resume without a player

- **Decision**: Progress, seek, stop and start are implemented and tested in
  `kora-library`, and **not exported** until #79 calls them. Screens can show
  progress from the start. UI tests get it from Debug-only test support (R12).
- **Rationale**: Spec 002's contract forbids an export without a calling journey.
- **Alternatives considered**: Exporting now (unused boundary); a hidden control that
  sets a position (could ship by accident).

## R7: Refresh

- **Decision**: Swift asks the library what to retrieve, retrieves it, and hands the
  bytes back with the same request. The library checks that the request still applies
  before changing anything. At most four feeds are retrieved at once.

  | At completion | Result |
  | --- | --- |
  | The show was removed, or its address changed meanwhile | Discarded, no change |
  | The feed can't be read | The show is unchanged; the reason is recorded |
  | The feed is read | Episodes are matched and updated in one commit |
  | It announces an unused new address | One follow-up request for that address |
  | The follow-up is read | The show takes the new address and keeps the old one |
  | The follow-up fails | The show keeps its address; the refresh still counts as successful |

- **Rationale**: No reservation or token has to be cleaned up after a cancelled
  retrieval. Four keeps at most 100 MiB of feed bytes in memory and avoids a burst
  against one host.
- **Details**: Episodes missing from the feed take part in matching, so one that
  returns is recognized. Only rows that differ are written. A web redirect doesn't
  change the stored address; only an announced move does.
- **Alternatives considered**: Recording permanent redirects as moves (servers often
  misuse them; the old address keeps working anyway).

## R8: Plain `http` addresses (D7)

- **Decision**: `kora-feed` gains `FeedAddress::secured()`, the same address with
  `https`. Requests always use it. The original is stored until the secure address
  has been read, then replaced. The preview does the same, so `AddressNotHttps` goes
  away. If retrieval of an address that began as `http` can't reach its server, the
  message says the server may not offer a secure connection.
- **Rationale**: Keeping the original means an export still works in another app if
  the secure address never does. Both forms already count as the same feed.
- **Alternatives considered**: Storing the secured form at once (can export an
  address that never worked).

## R9: Import and export files

- **Decision**: The summary and the confirmed import both read the same bytes, so
  nothing is held between them. Files over 10 MiB are refused before reading. The
  system's file dialogs choose the locations. The Mac app gains the entitlement for
  files the user selects.
- **Rationale**: The 172-show fixture is about 50 KB, so 10 MiB is ample.
- **Leftovers**: SwiftUI's exporter may write a temporary copy inside kora's
  container. This is **unverified**. kora empties its temporary directory after every
  export or cancelled export and at launch, and the storage scan (R11) checks it. If
  the scan finds a copy anywhere else, the export writes directly to the chosen
  location instead.
- **Alternatives considered**: Sharing the export through the share sheet (another
  copy, and easier to send private addresses by mistake).

## R10: Search and title order

- **Decision**: Titles are folded: lowercase, Unicode compatibility decomposition,
  accents removed, whitespace collapsed. A search matches a folded substring. Shows
  sort by folded title. At most 200 episodes are listed, with the total. The crate
  uses `icu_normalizer`, already in the dependency graph through `url`.
- **Rationale**: Probed: "Épisode DEUX" matches "episode deux", and scanning 50,000
  titles took 0.2 ms in a release build. No index is needed in memory.
- **Limits**: Letters such as "ø" and "ß" have no accent to remove, so they match only
  themselves. "The" isn't ignored when sorting.
- **Alternatives considered**: Searching in Swift (moves all titles across the
  boundary and splits the rule).

## R11: Proving nothing is written

- **Decision**: Three layers:
  1. The boundary guard rejects file, network and process access in `kora-library`
     and `kora-ffi`.
  2. `apple.py`'s source check also rejects preferences, saved scene state, user
     activities, system search indexing and Apple's storage frameworks in Swift.
  3. After the UI tests, `scripts/trust_scan.py` searches the app's container for
     the synthetic titles, addresses and search terms used.
- **System copies**: The Mac window opts out of state restoration, because its title
  is a show's name. Search and address fields turn off autocorrection. App switcher
  pictures are recorded but not judged
  ([#106](https://github.com/kafkade/kora/issues/106)).
- **Alternatives considered**: Review alone (misses what the system writes for kora).

## R12: Testing screens without a network

- **Decision**: A Debug-only launch argument replaces the network with synthetic
  feeds and failures, the file picker with a synthetic OPML file, and gives one named
  episode a position. It is compiled out of Release, and the Release check looks for
  its absence, as it does for the fault sentinel.
- **Rationale**: Feeds must use `https`, so a local test server would need a trusted
  certificate. The real file dialogs and network stay in the manual checks.
- **Mac**: No Mac UI test target. Shared logic is tested in KoraKit on both systems;
  the window, menus and keyboard are manual checks, as in spec 002.
- **Alternatives considered**: A Mac UI test target (takes over the keyboard and
  mouse, and has been unreliable on shared machines).

## R13: Native screens

- **Decision**: System components only. iPhone: `TabView` with a `NavigationStack`
  per tab. Mac: `NavigationSplitView` with Up Next and the shows in the sidebar.
  Reordering works by dragging, by "Move up" and "Move down" actions for VoiceOver,
  and by keyboard shortcuts on Mac. Calls into the library run off the main thread,
  in order.
- **Rationale**: Matches D1, D2 and D9 as accepted. No colour or type is chosen; the
  contrast audit stays off until #86 picks a tint, as in spec 002.

## R14: Stage 2

- **Decision**: Outline only. The store is planned in a revision when all of these are
  true: `kafkade-core` has a release and #82 resumes; kora's licence change is done
  (#104); identities are settled (#105); the screen picture question is decided
  (#106).
- **Rationale**: `kafkade-core` has no storage code yet, only its rehearsal crate, so
  any detail now would be a guess.
