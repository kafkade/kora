# Contract: library rules

What each action does. Implemented in `kora-library` and tested without the apps.
Values are defined in the [data model](../data-model.md).

## Rules for every action

1. Read and plan first, then commit one batch. An error leaves the library unchanged.
2. An action on a show or episode that no longer exists returns `NotFound`.
3. An action that would change nothing commits nothing.
4. No action starts playback, retrieves anything or reads a clock.

## Shows

| Action | Result |
| --- | --- |
| Add (address, feed) | If any show has or had an equivalent address: returns that show, no change. Otherwise adds the show and all its audio episodes, unplayed |
| Remove | Deletes the show and everything belonging to it |
| Import (file) | Adds a show for each new entry, in file order, titled from the file and `NeverRead`. Existing shows are untouched |
| Export | Shows by title, with current title and address. Private ones only if chosen |

## Refresh

| Input | Result |
| --- | --- |
| Request for a removed show, or an address no longer current | `Discarded` |
| Unreadable feed, or a retrieval failure | `last_refresh = Failed`; nothing else changes |
| Readable feed, matched episode | Published fields, keys and `in_feed` updated; ID and listening state kept |
| Readable feed, unmatched entry | New episode, unplayed, not in Up Next |
| Readable feed, stored episode not listed | `in_feed = false` |
| Same feed again | No writes |
| New address announced, unused by another show | Follow-up request returned |
| New address announced, used by another show or equal to the current one | Ignored |
| Readable feed from the announced address | Address moved, old one kept, episodes matched |
| Readable feed from the announced address that announces another | The second is left for the next refresh |
| Unreadable feed at the announced address | No change |

An address stored as `http` is replaced by its `https` form once that has been read.

## Up Next

| Action | Result |
| --- | --- |
| Play next | First place; moves the episode if already queued |
| Add to end | Last place; moves the episode if already queued |
| Move before another entry, or to the end | Only that entry's index changes |
| Remove | Leaves the queue; played state and position unchanged |

## Played state and progress

| Action | Position | Played | Up Next |
| --- | --- | --- | --- |
| Mark played | Unchanged | Yes | Removed |
| Mark unplayed | 0 | No | Unchanged |
| Progress to P | Larger of current and P | Unchanged | Unchanged |
| Seek to P | P | Unchanged | Unchanged |
| Stop at P, not near the end | As progress | Unchanged | Unchanged |
| Stop at P, near the end | As progress | Yes | Removed |
| Reach the end | As progress | Yes | Removed |
| Start, when played | 0 | No | Unchanged |
| Start, otherwise | Unchanged; returned to the player | Unchanged | Unchanged |

**Near the end** means the time left is at most the shorter of 30 seconds and 5% of
the length reported by the player. An unknown length is never near the end.

Examples: a 60-minute episode finishes from 59:30; a 4-minute one from 3:48.

## Tests that define this contract

- One table-driven case per row above.
- Every `crates/kora-feed/tests/fixtures/refresh/` pair, with listening state set
  before the refresh.
- 10,000 seeded sequences of up to 200 actions, compared after each action with a
  separate, simple model written from these tables and ADR-013's rule table. A
  failing seed is printed.
