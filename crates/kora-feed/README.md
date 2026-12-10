# kora-feed

Provisional pure parsing extracted from the former terminal player. The caller
supplies bytes/strings; this crate does no network, filesystem or audio/UI work.
`ParsedFeed`, `ParsedEpisode` and `OpmlEntry` contain source metadata, not
subscription identity, playback state, downloaded paths or a durable library.

`serde` is optional and only derives the existing chapter representation for the
legacy adapter. Default builds do not enable that compatibility feature (feed-rs
itself still uses serde transitively). All packages are non-publishable.

## Known limitations before alpha

- OPML is line-oriented: minified/single-line outlines can be missed; invalid input
  can look like an empty import. Entity replacement can double-decode text.
- PSC extraction scans raw RSS items and lines, not a namespace-aware XML tree;
  Atom/CDATA/chapter association needs production fixtures and error handling.
- Chapter ends are calculated before sorting. Timestamp validation is provisional.
- No stable show/episode IDs or GUID reconciliation exist; enclosure URLs are not
  durable identities.

These are tracked by [R-02/R-03](../../docs/release-alpha.md#r-02), not claims of
production migration support. Do not persist these types as the future vault schema.
