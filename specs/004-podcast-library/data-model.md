# Data model: Podcast library, Up Next and resume

Types live in `crates/kora-library` unless noted. In Stage 1 they exist only in
memory. What crosses to Swift is in
[contracts/library-boundary.md](contracts/library-boundary.md).

## Published by the source

Changed only by adding, importing and refreshing.

### Show

| Field | Meaning | Rules |
| --- | --- | --- |
| id | `ShowId` | Allocated when added; never reused |
| title | Feed title, or the OPML title until the feed is read | "Untitled show" if empty |
| description | From the feed | May be empty |
| address | Current `FeedAddress` | Unique by equivalence across all shows' current and previous addresses |
| previous_addresses | Addresses it had before | Kept while the show exists |
| podcast_guid | From the feed, if any | Recorded for #105; not used for matching |
| last_refresh | `NeverRead`, `Succeeded` or `Failed(reason)` | A failure changes nothing else |

`reason` is a category plus an HTTP status where relevant. It never holds text from
the network or an address.

### Episode

| Field | Meaning | Rules |
| --- | --- | --- |
| id | `EpisodeId` | Allocated when first seen |
| show | `ShowId` | Fixed |
| title, published, duration, chapters, audio address | From the feed | Replaced at each matched refresh |
| keys | `EpisodeKeys` | Recorded from the same snapshot |
| in_feed | Whether the last readable feed listed it | `false` shows "No longer in the feed" |
| feed_order | Position in that feed | Breaks ties when dates are equal |

Order: publication date, newest first; undated last; then `feed_order`, then ID.

## Done by the listener

Changed only by listener actions and the finishing rule, always as
[operations](contracts/library-rules.md). Kept apart from published data (FR-004).

### Listening state, per episode

| Field | Meaning |
| --- | --- |
| seek | Latest seek: counter and position |
| furthest | Furthest progress since that seek |
| played | Latest played or unplayed mark, with its counter |

Derived:

- **position** = the larger of `seek` and `furthest`, or 0.
- **status** = `Played` if marked played; otherwise `InProgress` if position is over
  10 seconds; otherwise `Unplayed`.
- **time left** = duration minus position. Absent if the duration is unknown or the
  result isn't above zero.

```text
             Advance, Seek (over 10 s)
 Unplayed ─────────────────────────────▶ InProgress
    ▲  ▲                                    │   │
    │  └── MarkUnplayed, Seek to under 10 s ┘   │ finish, or MarkPlayed
    │                                           ▼
    └────── MarkUnplayed, or start again ──── Played
```

### Up Next entry

| Field | Meaning |
| --- | --- |
| episode | `EpisodeId`, at most one entry each |
| member | Latest insert or remove, with its counter |
| index | Fractional index string from the latest insert or move, with its counter |

Order: index, then episode ID.

### Subscription

A show in the library is subscribed. Removing it deletes the show, its episodes,
their listening state and their Up Next entries in one commit, after an
`Unsubscribe` operation. In Stage 1 nothing remains. In Stage 2 only the marker
ADR-013 needs remains. Adding the feed again creates new IDs.

> **Revision (spec 006, D1 A)**: Stage 2 became spec 006, which doesn't store the
> unsubscribe marker or the operation log: nothing reads them before sync, so they
> move to #83, as a later migration step
> ([spec 006 research R4](../006-encrypted-library-storage/research.md#r4-koras-schema-and-the-seven-guarantees)).

## Change and batch

| Type | Fields | Rules |
| --- | --- | --- |
| `Op` | ADR-013's subscription, progress, played and queue operations | No others. Show settings and cloud deletion come with the features that use them |
| `Change` | `counter`, `Op` | Counter increases by one per change and is committed with it |
| `Batch` | Changes, plus published rows to write or delete | Applied completely or not at all |

## Transient values

### Import summary

Counts and titles for one file: `new`, `already_present` (in the library, or repeated
in the file) and `skipped` with a reason. Built from the file's bytes, never stored.

### Refresh request

| Field | Meaning |
| --- | --- |
| show | `ShowId` |
| url | The address to retrieve, always `https`. Secret: Swift wraps it at once |
| kind | `Current`, or `Announced` for a follow-up |

Valid only while the show exists and, for `Current`, still has that address, or, for
`Announced`, no other show uses it.

## Limits

| Limit | Value |
| --- | --- |
| Feed size | 25 MiB (unchanged) |
| OPML file size | 10 MiB |
| Feeds retrieved at once | 4 |
| Episodes listed in a search | 200, with the total |
| In progress from | 10 seconds |
| Finished within | The shorter of 30 seconds and 5% of the length |
