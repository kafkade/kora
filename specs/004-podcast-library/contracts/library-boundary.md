# Contract: library boundary between Rust and Swift

Extends [spec 002's `kora-ffi` contract](../../002-apple-foundation/contracts/kora-ffi.md).
Its rules stay, except that one object, `Library`, now holds state
([ADR-016](../../../docs/adr/016-library-core-and-storage-boundary.md)).

## Rules

1. Every constructor, method and function returns `Result<T, KoraError>`, so its
   Swift form `throws`. `apple.py` checks functions, methods and constructors.
2. Addresses cross to Swift only in `url` fields and in an export the listener asked
   for. `KoraKit` wraps `url` at once in the redacting `FeedRequest`.
3. A fault before `commit` changes nothing, and the next call works. A fault during
   `commit` makes every later call return `LibraryUnavailable`.
4. Each export arrives in the pull request that adds the screen using it.
5. IDs cross as 16 bytes. Any other length is `NotFound`.

## Free functions

| Function | Change |
| --- | --- |
| `prepare_preview(address)` | An `http` address, including one from `feed://` and similar links, now succeeds with its `https` form. `PreviewRequest` gains `was_insecure` for the message in D7 |
| `read_feed_preview(bytes)` | Unchanged |

## `Library`

| Method | Returns | PR |
| --- | --- | --- |
| `in_memory()` (constructor) | An empty library | 2 |
| `find_show(address)` | The matching show's ID, if any | 2 |
| `add_show(address, bytes)` | Show ID, and whether it was already there | 2 |
| `remove_show(show)` | Nothing | 2 |
| `shows()` | `[ShowItem]`, by title | 2 |
| `episodes(show)` | `[EpisodeItem]`, newest first | 2 |
| `begin_refresh(show)` | `RefreshRequest` | 2 |
| `complete_refresh(request, bytes)` | `RefreshOutcome` | 2 |
| `fail_refresh(request, reason)` | Nothing | 2 |
| `read_import(bytes)` | `ImportSummary` | 3 |
| `import_shows(bytes)` | IDs of the added shows, in file order | 3 |
| `private_export_titles()` | Titles of private shows | 3 |
| `export_subscriptions(include_private)` | OPML text | 3 |
| `up_next()` | `[UpNextItem]`, in order | 4 |
| `play_next(episode)`, `add_to_end(episode)` | Nothing | 4 |
| `move_up_next(episode, before)` | Nothing; no `before` means the end | 4 |
| `remove_from_up_next(episode)` | Nothing | 4 |
| `mark_played(episode)`, `mark_unplayed(episode)` | Nothing | 4 |
| `search(text)` | `SearchResults` | 4 |

Not exported until #79 uses them: progress, seek, stop, finish and start.

## Records

| Record | Fields |
| --- | --- |
| `ShowItem` | id, title, description, latest episode date, last refresh result, whether its address began as `http`, counts of queued and listened episodes |
| `EpisodeItem` | id, show ID, show title, title, date, duration, status, position, time left, in Up Next, in feed |
| `UpNextItem` | `EpisodeItem` |
| `RefreshRequest` | show ID, url, is private, kind |
| `RefreshOutcome` | `Updated(new episode count, follow-up request if any)` or `Discarded` |
| `ImportSummary` | titles of new shows, titles already present, skipped entries with position, title and reason |
| `SearchResults` | shows, episodes (at most 200), total episodes |

No record holds an audio address, match keys, a publisher ID or a feed address other
than `RefreshRequest.url`.

## Errors added to `KoraError`

| Error | Meaning |
| --- | --- |
| `NotFound` | The show or episode isn't in the library |
| `LibraryUnavailable` | The library can't be trusted after a fault; reopen kora |
| `RandomnessUnavailable` | No new ID could be made; nothing changed |
| `OpmlNotXml`, `OpmlTruncated`, `OpmlNotOpml`, `OpmlEncoding` | As in spec 001 |
| `OpmlTooLarge` | Over 10 MiB |

`AddressNotHttps` is removed. No error carries text.

## `KoraKit`

- `LibraryService`: an actor that owns the `Library`. Calls run in order, off the main
  thread, and return typed failures with fixed messages.
- `LibraryModel`: what the screens observe. It reloads after each change.
- `RefreshCoordinator`: retrieves at most four feeds at once and each show only once at
  a time, reports progress, can be stopped, and passes each result or failure to the
  service.
- Neither app calls the generated code directly.
