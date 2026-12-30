//! The storage boundary ([contracts/storage.md]): the only way library data is
//! read or changed. Every implementation must pass the conformance suite in
//! [`crate::conformance`] (the `conformance` feature, for tests only).
//!
//! [contracts/storage.md]: https://github.com/kafkade/kora/blob/main/specs/004-podcast-library/contracts/storage.md

use crate::change::Batch;
use crate::model::{Episode, EpisodeId, FeedAddress, ListeningState, QueueEntry, Show, ShowId};

/// Why a store call failed. Categories only, never text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StoreError {
    /// The store can't be sure of its contents, and every later call fails
    /// this way. It never presents an empty library instead.
    Unavailable,
    /// The batch broke a guarantee (counters, references or unique feeds) and
    /// nothing was applied.
    Rejected,
}

/// A show with its counts of queued and played episodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShowRecord {
    pub show: Show,
    pub queued: usize,
    pub played: usize,
}

/// An episode with its listening state and Up Next entry, if it has one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodeRecord {
    pub episode: Episode,
    pub listening: ListeningState,
    pub queue: Option<QueueEntry>,
}

impl EpisodeRecord {
    pub fn is_queued(&self) -> bool {
        self.queue.as_ref().is_some_and(QueueEntry::is_member)
    }
}

/// What a search found: every matching show, matching episodes up to the
/// limit, and how many episodes matched in total.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchHits {
    pub shows: Vec<ShowRecord>,
    pub episodes: Vec<EpisodeRecord>,
    pub total_episodes: usize,
}

/// Where the library keeps its data. Queries never change anything; `commit`
/// applies a whole batch or nothing.
pub trait LibraryStore: Send + Sync {
    /// Every show, in no particular order.
    fn shows(&self) -> Result<Vec<ShowRecord>, StoreError>;
    fn show(&self, id: ShowId) -> Result<Option<Show>, StoreError>;
    /// The show that has or had an address equivalent to `address`.
    fn show_by_address(&self, address: &FeedAddress) -> Result<Option<Show>, StoreError>;
    /// A show's episodes, in no particular order; empty for an unknown show.
    fn episodes(&self, show: ShowId) -> Result<Vec<EpisodeRecord>, StoreError>;
    fn episode(&self, id: EpisodeId) -> Result<Option<EpisodeRecord>, StoreError>;
    /// Up Next entries whose episode is queued, by index, then episode ID.
    fn queue(&self) -> Result<Vec<QueueEntry>, StoreError>;
    /// Shows and episodes whose folded title contains `folded_text`
    /// ([`crate::search::fold`]). Shows are ordered by folded title, then ID;
    /// episodes by their show's order, then newest first.
    fn search(&self, folded_text: &str, limit: usize) -> Result<SearchHits, StoreError>;
    /// The last committed counter; 0 when nothing has been committed.
    fn counter(&self) -> Result<u64, StoreError>;
    /// Apply the whole batch, or nothing. Its counters must follow the stored
    /// one in order.
    fn commit(&self, batch: Batch) -> Result<(), StoreError>;
}
