//! `MemoryStore`: the Stage 1 store. It keeps everything in memory and
//! nothing after it's dropped.
//!
//! One `RwLock` covers the data. Queries take the read lock; `commit` alone
//! takes the write lock, checks the whole batch, then applies it. A panic
//! while committing poisons the lock, and every later call returns
//! [`StoreError::Unavailable`] (research R2). A panic under a read lock
//! doesn't poison it.

use std::collections::{BTreeSet, HashMap, HashSet};
#[cfg(feature = "fault-injection")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{RwLock, RwLockReadGuard};

use crate::change::{self, Batch, Op};
use crate::model::{
    Episode, EpisodeId, FeedAddress, ListeningState, QueueEntry, Show, ShowId, episode_order,
};
use crate::search::fold;
use crate::store::{EpisodeRecord, LibraryStore, SearchHits, ShowRecord, StoreError};

/// A library store held in memory only.
#[derive(Default)]
pub struct MemoryStore {
    data: RwLock<Data>,
    #[cfg(feature = "fault-injection")]
    fault_next_commit: AtomicBool,
}

#[derive(Default)]
struct Data {
    counter: u64,
    shows: HashMap<ShowId, Show>,
    episodes: HashMap<EpisodeId, Episode>,
    by_show: HashMap<ShowId, BTreeSet<EpisodeId>>,
    listening: HashMap<EpisodeId, ListeningState>,
    queue: HashMap<EpisodeId, QueueEntry>,
    folded_shows: HashMap<ShowId, String>,
    folded_episodes: HashMap<EpisodeId, String>,
}

impl MemoryStore {
    pub fn new() -> Self {
        MemoryStore::default()
    }

    /// Tests only: the next commit panics after applying part of its batch,
    /// while it holds the write lock.
    #[cfg(feature = "fault-injection")]
    pub fn fault_next_commit(&self) {
        self.fault_next_commit.store(true, Ordering::SeqCst);
    }

    fn read(&self) -> Result<RwLockReadGuard<'_, Data>, StoreError> {
        self.data.read().map_err(|_| StoreError::Unavailable)
    }
}

impl LibraryStore for MemoryStore {
    fn shows(&self) -> Result<Vec<ShowRecord>, StoreError> {
        let data = self.read()?;
        Ok(data
            .shows
            .values()
            .map(|show| data.show_record(show))
            .collect())
    }

    fn show(&self, id: ShowId) -> Result<Option<Show>, StoreError> {
        Ok(self.read()?.shows.get(&id).cloned())
    }

    fn show_by_address(&self, address: &FeedAddress) -> Result<Option<Show>, StoreError> {
        Ok(self
            .read()?
            .shows
            .values()
            .find(|show| show.has_or_had(address))
            .cloned())
    }

    fn episodes(&self, show: ShowId) -> Result<Vec<EpisodeRecord>, StoreError> {
        let data = self.read()?;
        Ok(data
            .by_show
            .get(&show)
            .into_iter()
            .flatten()
            .filter_map(|id| data.episode_record(*id))
            .collect())
    }

    fn episode(&self, id: EpisodeId) -> Result<Option<EpisodeRecord>, StoreError> {
        Ok(self.read()?.episode_record(id))
    }

    fn queue(&self) -> Result<Vec<QueueEntry>, StoreError> {
        let data = self.read()?;
        let mut entries: Vec<QueueEntry> = data
            .queue
            .values()
            .filter(|entry| entry.is_member())
            .cloned()
            .collect();
        entries.sort_by(|a, b| a.index().cmp(b.index()).then(a.episode.cmp(&b.episode)));
        Ok(entries)
    }

    fn search(&self, folded_text: &str, limit: usize) -> Result<SearchHits, StoreError> {
        let data = self.read()?;
        let mut hits = SearchHits::default();
        if folded_text.is_empty() {
            return Ok(hits);
        }
        let mut shows: Vec<(&String, &Show)> = data
            .shows
            .values()
            .map(|show| (&data.folded_shows[&show.id], show))
            .collect();
        shows.sort_by(|a, b| a.0.cmp(b.0).then(a.1.id.cmp(&b.1.id)));
        for (folded, show) in shows {
            if folded.contains(folded_text) {
                hits.shows.push(data.show_record(show));
            }
            let mut episodes: Vec<&Episode> = data
                .by_show
                .get(&show.id)
                .into_iter()
                .flatten()
                .filter(|id| data.folded_episodes[id].contains(folded_text))
                .map(|id| &data.episodes[id])
                .collect();
            episodes.sort_by(|a, b| episode_order(a, b));
            for episode in episodes {
                hits.total_episodes += 1;
                if hits.episodes.len() < limit
                    && let Some(record) = data.episode_record(episode.id)
                {
                    hits.episodes.push(record);
                }
            }
        }
        Ok(hits)
    }

    fn counter(&self) -> Result<u64, StoreError> {
        Ok(self.read()?.counter)
    }

    fn commit(&self, batch: Batch) -> Result<(), StoreError> {
        let mut data = self.data.write().map_err(|_| StoreError::Unavailable)?;
        data.check(&batch)?;
        #[cfg(feature = "fault-injection")]
        let fault = self.fault_next_commit.swap(false, Ordering::SeqCst);
        #[cfg(not(feature = "fault-injection"))]
        let fault = false;
        data.apply(batch, fault);
        Ok(())
    }
}

impl Data {
    fn show_record(&self, show: &Show) -> ShowRecord {
        let mut record = ShowRecord {
            show: show.clone(),
            queued: 0,
            played: 0,
        };
        for id in self.by_show.get(&show.id).into_iter().flatten() {
            if self.queue.get(id).is_some_and(QueueEntry::is_member) {
                record.queued += 1;
            }
            if self
                .listening
                .get(id)
                .is_some_and(ListeningState::is_played)
            {
                record.played += 1;
            }
        }
        record
    }

    fn episode_record(&self, id: EpisodeId) -> Option<EpisodeRecord> {
        Some(EpisodeRecord {
            episode: self.episodes.get(&id)?.clone(),
            listening: self.listening.get(&id).cloned().unwrap_or_default(),
            queue: self.queue.get(&id).cloned(),
        })
    }

    /// Refuse a batch that would break a guarantee, before changing anything.
    fn check(&self, batch: &Batch) -> Result<(), StoreError> {
        let reject = Err(StoreError::Rejected);
        for (offset, change) in batch.changes.iter().enumerate() {
            if Some(change.counter) != self.counter.checked_add(offset as u64 + 1) {
                return reject;
            }
        }
        let deleted_shows: HashSet<ShowId> = batch.delete_shows.iter().copied().collect();
        let deleted_episodes: HashSet<EpisodeId> = batch.delete_episodes.iter().copied().collect();
        let written_shows: HashSet<ShowId> = batch.write_shows.iter().map(|s| s.id).collect();
        let written_episodes: HashMap<EpisodeId, ShowId> = batch
            .write_episodes
            .iter()
            .map(|episode| (episode.id, episode.show))
            .collect();
        if deleted_shows.iter().any(|id| !self.shows.contains_key(id))
            || deleted_episodes
                .iter()
                .any(|id| !self.episodes.contains_key(id))
            || written_shows.iter().any(|id| deleted_shows.contains(id))
            || written_episodes
                .keys()
                .any(|id| deleted_episodes.contains(id))
        {
            return reject;
        }
        let show_after = |id: &ShowId| written_shows.contains(id) || self.shows.contains_key(id);
        let episode_after = |id: &EpisodeId| {
            written_episodes.contains_key(id)
                || (self.episodes.contains_key(id) && !deleted_episodes.contains(id))
        };
        for (id, show) in &written_episodes {
            let moved = self
                .episodes
                .get(id)
                .is_some_and(|stored| stored.show != *show);
            if moved || !show_after(show) || deleted_shows.contains(show) {
                return reject;
            }
        }
        for show in &deleted_shows {
            let remaining = self
                .by_show
                .get(show)
                .into_iter()
                .flatten()
                .any(|id| !deleted_episodes.contains(id));
            if remaining {
                return reject;
            }
        }
        for change in &batch.changes {
            let whole = match &change.op {
                Op::Subscribe { show } => show_after(show) && !deleted_shows.contains(show),
                Op::Unsubscribe { .. } => true,
                op => op.episode().is_some_and(|id| episode_after(&id)),
            };
            if !whole {
                return reject;
            }
        }
        if !batch.write_shows.is_empty() {
            let mut owners: HashMap<&str, ShowId> = HashMap::new();
            let written: HashMap<ShowId, &Show> = batch
                .write_shows
                .iter()
                .map(|show| (show.id, show))
                .collect();
            let after = self
                .shows
                .values()
                .filter(|show| !deleted_shows.contains(&show.id) && !written.contains_key(&show.id))
                .chain(written.values().copied());
            for show in after {
                for address in std::iter::once(&show.address).chain(&show.previous_addresses) {
                    let owner = *owners.entry(address.equivalence_key()).or_insert(show.id);
                    if owner != show.id {
                        return reject;
                    }
                }
            }
        }
        Ok(())
    }

    /// Apply a checked batch. With `fault`, panic after the deletions, leaving
    /// the batch half applied (tests only).
    fn apply(&mut self, batch: Batch, fault: bool) {
        for id in batch.delete_episodes {
            if let Some(episode) = self.episodes.remove(&id)
                && let Some(ids) = self.by_show.get_mut(&episode.show)
            {
                ids.remove(&id);
            }
            self.listening.remove(&id);
            self.queue.remove(&id);
            self.folded_episodes.remove(&id);
        }
        for id in batch.delete_shows {
            self.shows.remove(&id);
            self.by_show.remove(&id);
            self.folded_shows.remove(&id);
        }
        // Compiled only with the feature, so no app build holds this code;
        // `scripts/apple.py`'s Release check looks for its message.
        #[cfg(feature = "fault-injection")]
        if fault {
            panic!("injected fault while committing");
        }
        #[cfg(not(feature = "fault-injection"))]
        let _ = fault;
        for show in batch.write_shows {
            self.folded_shows.insert(show.id, fold(&show.title));
            self.by_show.entry(show.id).or_default();
            self.shows.insert(show.id, show);
        }
        for episode in batch.write_episodes {
            self.folded_episodes
                .insert(episode.id, fold(&episode.title));
            self.by_show
                .entry(episode.show)
                .or_default()
                .insert(episode.id);
            self.episodes.insert(episode.id, episode);
        }
        for change in batch.changes {
            if let Some(id) = change.op.episode() {
                let listening = self.listening.entry(id).or_default();
                let entry = self.queue.entry(id).or_insert_with(|| QueueEntry {
                    episode: id,
                    member: None,
                    index: None,
                });
                change::apply(&change, listening, entry);
            }
            self.counter = change.counter;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fault_while_committing_closes_the_store() {
        let store = MemoryStore::new();
        let poisoned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = store.data.write();
            panic!("fault while committing");
        }));
        assert!(poisoned.is_err());
        assert_eq!(store.shows(), Err(StoreError::Unavailable));
        assert_eq!(store.counter(), Err(StoreError::Unavailable));
        assert_eq!(store.queue(), Err(StoreError::Unavailable));
        assert_eq!(store.search("a", 1), Err(StoreError::Unavailable));
        assert_eq!(store.commit(Batch::default()), Err(StoreError::Unavailable));
    }

    #[test]
    fn a_fault_while_reading_leaves_the_store_working() {
        let store = MemoryStore::new();
        let faulted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = store.read();
            panic!("fault while planning");
        }));
        assert!(faulted.is_err());
        assert_eq!(store.counter(), Ok(0));
    }
}
