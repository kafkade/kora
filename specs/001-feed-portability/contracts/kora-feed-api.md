# Contract: `kora-feed` public API

The shared core's interface to its callers: the future Swift/Rust boundary
(#76) and tests. Signatures are the planned shape; names can change during
implementation only through the plan's Revisions section. Every function is
pure: it takes supplied bytes or values and does no network, filesystem,
logging, clock or randomness.

```rust
// address
pub struct FeedAddress { /* private */ }
impl FeedAddress {
    pub fn parse(input: &str) -> Result<FeedAddress, AddressError>;
    pub fn is_private(&self) -> bool;
    pub fn equivalent(&self, other: &FeedAddress) -> bool;
    pub fn expose_canonical(&self) -> &str; // name signals a possibly secret value
}
pub enum AddressError { Empty, Malformed, UnsupportedScheme, MissingHost }

// opml import (Story 1)
pub fn import_opml(bytes: &[u8], existing: &[FeedAddress]) -> Result<ImportReport, OpmlError>;
pub struct ImportReport { pub imported: Vec<SubscriptionEntry>, pub duplicates: Vec<EntryRef>, pub skipped: Vec<Skipped> }
pub struct SubscriptionEntry { pub position: usize, pub title: String, pub address: FeedAddress }
pub struct EntryRef { pub position: usize, pub title: String }
pub struct Skipped { pub entry: EntryRef, pub reason: SkipReason }
pub enum SkipReason { MissingAddress, InvalidAddress(AddressError) }
pub enum OpmlError { NotXml, Truncated, NotOpml, Encoding }

// opml export (Story 2)
pub fn preview_export(entries: &[SubscriptionEntry]) -> ExportPreview; // lists private entries
pub fn export_opml(entries: &[SubscriptionEntry], private: PrivateFeeds) -> String;
#[derive(Default)] pub enum PrivateFeeds { #[default] LeaveOut, Include }

// feed reading (Story 3)
pub fn parse_feed_bytes(bytes: &[u8]) -> Result<(ParsedFeed, Vec<ParsedEpisode>), FeedError>;
pub enum FeedError { Malformed, Unsupported, Encoding }

// identity (Story 4)
pub struct ShowId([u8; 16]);
pub struct EpisodeId([u8; 16]);
pub fn reconcile(
    known: &[KnownEpisode],
    snapshot: (ParsedFeed, Vec<ParsedEpisode>),
    allocate: &mut dyn FnMut() -> EpisodeId,
) -> Reconciliation;
```

## Guarantees

| Guarantee | Requirement |
| --- | --- |
| No function performs I/O or logs | FR-014 |
| No error or report type contains an address or source text; `Debug` of `FeedAddress` shows only host and privacy flag | FR-007, FR-015 |
| `import_opml` returns `Err` and no entries for unreadable, non-OPML or truncated input; `Ok` with empty lists for a valid empty file | FR-003 |
| `export_opml(_, PrivateFeeds::LeaveOut)` output contains no private address | FR-008, SC-004 |
| `import_opml(export_opml(x, Include))` reproduces titles and canonical addresses of `x` | FR-006, SC-003 |
| `reconcile` places each known episode and entry in exactly one bucket and never derives an ID from source data | FR-012, FR-013 |
| No function panics on any input; malformed input is an `Err` | Panic-safe boundary (R-01) |

## Breaking changes

`import_opml`, `export_opml`, `parse_feed_bytes`, `OpmlEntry` and
`ParsedFeed.url` change or disappear. `legacy/cli` is not adapted
([research R8](../research.md#r8-legacy-terminal-player)).
