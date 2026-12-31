# kora-feed

Provisional pure parsing extracted from the former terminal player. The caller
supplies bytes/strings; this crate does no network, filesystem or audio/UI work.
`ParsedFeed`, `ParsedEpisode` and `SubscriptionEntry` contain source metadata,
not subscription identity, playback state, downloaded paths or a durable
library. `FeedAddress` never prints its full value, because feed addresses can
carry credentials.

`serde` is optional and only derives the existing chapter representation for the
legacy adapter. Default builds do not enable that compatibility feature (feed-rs
itself still uses serde transitively). All packages are non-publishable.

## Known limitations before alpha

- OPML import reads any layout and nesting with a streaming XML parser, decodes
  entities once, honours BOMs and declared encodings, reports duplicates and
  skipped entries, and rejects unreadable or non-OPML files. Export writes OPML
  2.0 that re-imports exactly, and leaves private feeds (addresses carrying a
  credential) out unless the caller passes an explicit choice to include them.
  The detection rules are in
  [spec 001 research R3](../../specs/001-feed-portability/research.md#r3-private-address-detection-decision-d3-option-a).
- Feeds must be RSS 2.0 or Atom; other formats are reported as unsupported.
  Episodes carry the publisher's ID, a UTC publication time and the audio
  enclosure as a `FeedAddress`. A namespace-aware pass reads Podlove chapters
  (RSS and Atom, any prefix), `itunes:duration`, `itunes:new-feed-url` and
  `podcast:guid`. Chapters are sorted, repeated starts and chapters past a known
  duration are dropped, and if the pass can't be paired with the entries,
  chapters are left out rather than guessed. Real-world feed fixtures are still
  limited to synthetic examples.
- Show and episode IDs are opaque values allocated by the caller, never derived
  from source data. `identity::reconcile` matches a refreshed feed to stored
  episodes by publisher ID, then enclosure address, then title plus UTC date,
  refuses ambiguous matches and never deletes
  ([ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md)).
  `identity::match_known` runs the same tiers, through the same code, between
  two devices' stored episodes of one show, to recognize the same episode found
  on both ([spec 007](../../specs/007-cross-device-identity/spec.md),
  [ADR-019](../../docs/adr/019-joining-identities-across-devices.md), Proposed).
  Storing IDs and keys belongs to the library and vault (#78, #82).

This work is tracked by [R-02/R-03](../../docs/release-alpha.md#r-02) and
[spec 001](../../specs/001-feed-portability/spec.md). It is not a claim of
production migration support: the R-02 gate also needs a sanitized real export
fixture and the app journeys. Do not persist the parsed types as the future
vault schema.
