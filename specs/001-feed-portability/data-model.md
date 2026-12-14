# Data model: Feed and subscription portability

All types live in `crates/kora-feed`. None of them is persisted by the crate.
The library (#78) persists identities inside the encrypted vault (#82). Type
names are the planned Rust names; the exact signatures are in
[contracts/kora-feed-api.md](contracts/kora-feed-api.md).

## FeedAddress

A validated, canonical feed address.

| Field | Meaning | Rules |
| --- | --- | --- |
| canonical | Address used to fetch and to export | `http`/`https` only; podcast schemes mapped; fragment removed ([research R2](research.md#r2-address-parsing-and-canonical-form-fr-009)) |
| equivalence key | Comparison key for duplicates | Scheme folded, one trailing `/` removed; never displayed |
| private | Address carries a credential | [research R3](research.md#r3-private-address-detection-decision-d3-option-a) |

- Created only by parsing (`FeedAddress::parse`), so an invalid address can't
  exist.
- `Debug` shows only the host and the `private` flag. There is no `Display`.
  The canonical string is reachable only through an explicitly named accessor,
  so it can't end up in logs by accident.
- `AddressError`: `Empty`, `Malformed`, `UnsupportedScheme`, `MissingHost`.
  Its `Debug` output contains no part of the input.

## OPML import

### SubscriptionEntry

| Field | Meaning |
| --- | --- |
| position | 1-based index of the entry among the file's entry outlines |
| title | `text` attribute, else `title`, else `"Untitled show"`; decoded once |
| address | `FeedAddress` |

An *entry outline* has an `xmlUrl` attribute (name compared case-insensitively)
or a `type` of `rss`. Every other outline is structure (a folder, or a non-feed
outline such as an episode). Structure outlines are neither entries nor
reported.

### ImportReport

| Field | Meaning |
| --- | --- |
| imported | `SubscriptionEntry` list in file order, first occurrence of each equivalence key |
| duplicates | Position and title of entries whose key already appeared in the file or in the caller's existing subscriptions |
| skipped | Position, title and `SkipReason` |

- `SkipReason`: `MissingAddress`, `InvalidAddress(AddressError)`.
- `OpmlError` (nothing imported): `NotXml`, `Truncated`, `NotOpml` (root
  isn't `opml` or there is no `body`), `Encoding`.
- A valid file with no entries is `Ok` with an empty report (FR-003).

## OPML export

- `ExportPreview`: position and title of each private entry, so the app can
  name the affected shows before anything is written (FR-008).
- `PrivateFeeds`: `LeaveOut` (the default) or `Include`. Cancelling is the
  app's job: it simply doesn't call export.
- The output is OPML 2.0 with one `<outline type="rss" text=… xmlUrl=…/>` per
  entry, in input order. Attribute values escape `&`, `<`, `>`, `"` and control
  characters, so titles survive a round trip ([contracts/opml.md](contracts/opml.md)).

## Feed reading

### ParsedFeed (extended)

| Field | Meaning |
| --- | --- |
| title, description | As today |
| podcast_guid | Channel `podcast:guid`, if present |
| announced_address | Channel `itunes:new-feed-url` parsed as `FeedAddress`, if present and valid |

`ParsedFeed.url` is removed. The caller already holds the `FeedAddress`, and
copying it into parse output only spreads a possibly private string.

### ParsedEpisode (extended)

| Field | Meaning |
| --- | --- |
| title, duration, published, chapters | As today; `published` becomes a UTC timestamp (seconds) rather than a formatted string |
| publisher_id | `<guid>` or Atom `<id>`, trimmed; `None` when absent or empty |
| enclosure | Audio address as a `FeedAddress` |

- Only entries with an `audio/*` enclosure or link become episodes (FR-010).
- `chapters` are sorted by start time. Only the first chapter for a repeated
  start time is kept, and chapters starting at or after a known duration are
  dropped. End times are derived afterwards. They are empty
  if the side pass and `feed-rs` disagree on the entry count
  ([research R4](research.md#r4-reading-feeds-publisher-ids-and-chapters-fr-010-fr-011-d2-inputs)).
- `FeedError`: `Malformed`, `Unsupported` (a readable feed that is not RSS 2.0
  or Atom, such as RSS 1.0, RSS 0.9x or JSON Feed), `Encoding`. No source text or
  address is included.

## Identity and reconciliation

### ShowId, EpisodeId

Opaque 128-bit newtypes. They are constructed from raw bytes by the caller's
allocator and compared for equality only. They carry no source data.

### KnownEpisode (input)

| Field | Meaning |
| --- | --- |
| id | `EpisodeId` |
| keys | `EpisodeKeys` recorded at the last refresh |

### EpisodeKeys

| Field | Used in tier |
| --- | --- |
| publisher_id | 1 |
| enclosure equivalence key | 2 |
| normalized title + UTC publication date | 3 |

### Reconciliation (output)

| Field | Meaning |
| --- | --- |
| matched | `(EpisodeId, ParsedEpisode, tier)` with updated metadata and keys |
| new | `(EpisodeId, ParsedEpisode)`, with the ID from the caller's allocator |
| missing | `EpisodeId`s not present in this snapshot; nothing is deleted |
| announced_address | Copied from `ParsedFeed` for the library to record |

### Matching state per refresh

```text
stored episodes ─┬─ tier 1 publisher ID ─┬─ tier 2 enclosure ─┬─ tier 3 title+date ─┬─ matched
                 │  (ambiguous → skip)   │  (ambiguous → skip) │ (ambiguous → skip)  │
new entries ─────┘                       └─────────────────────┴─────────────────────┴─ unmatched entries → new
                                                                                       unmatched stored  → missing
```

Validation rules:

- Every stored episode and every entry appears in exactly one output bucket.
- Reconciliation is deterministic: the same inputs and allocator sequence give
  the same output.
