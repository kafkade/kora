//! kora's podcast library rules: shows, episodes, refresh, Up Next, played
//! state, resume and search ([spec 004], [ADR-017]).
//!
//! The library reaches its data only through a [`LibraryStore`]. Every action
//! reads and plans first, then commits one [`Batch`]: an error leaves the
//! library unchanged, an action on a show or episode that no longer exists
//! returns [`LibraryError::NotFound`], and an action that would change nothing
//! commits nothing. The library never makes an ID itself: new shows and
//! episodes take IDs from the caller's [`IdSource`]. It does no I/O, reads no
//! clock, plays nothing and logs nothing.
//!
//! [spec 004]: https://github.com/kafkade/kora/blob/main/specs/004-podcast-library/spec.md
//! [ADR-017]: https://github.com/kafkade/kora/blob/main/docs/adr/017-library-core-and-storage-boundary.md

pub mod change;
#[cfg(feature = "conformance")]
pub mod conformance;
pub mod listening;
pub mod memory;
pub mod model;
pub mod queue;
pub mod refresh;
pub mod search;
pub mod store;
pub mod subscriptions;

use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

use kora_feed::feed::{FeedError, ParsedEpisode, parse_feed_bytes};
use kora_feed::opml::OpmlError;

use crate::change::{Batch, Change, Op};
use crate::model::{
    Episode, EpisodeId, EpisodeKeys, FeedAddress, LastRefresh, Show, ShowId, Status, UNTITLED_SHOW,
    episode_order,
};
use crate::search::fold;
use crate::store::{EpisodeRecord, LibraryStore, ShowRecord, StoreError};

pub use crate::memory::MemoryStore;

/// Why an action failed. Categories only, never text; the library is
/// unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryError {
    /// The show or episode isn't in the library.
    NotFound,
    /// The store can't be trusted after a fault.
    Unavailable,
    /// The store refused the planned batch. A library bug, never expected.
    Rejected,
    /// The ID source had no ID to give.
    IdsUnavailable,
    /// The ID source gave an ID that is already in use.
    IdInUse,
    /// The feed couldn't be read.
    Feed(FeedError),
    /// The OPML file couldn't be read.
    Opml(OpmlError),
}

impl From<StoreError> for LibraryError {
    fn from(error: StoreError) -> Self {
        match error {
            StoreError::Unavailable => LibraryError::Unavailable,
            StoreError::Rejected => LibraryError::Rejected,
        }
    }
}

/// Where new show and episode IDs come from: 16 bytes each, never reused.
/// `None` means no ID could be made, and the action changes nothing.
pub trait IdSource {
    fn next_id(&mut self) -> Option<[u8; 16]>;
}

impl<F: FnMut() -> Option<[u8; 16]>> IdSource for F {
    fn next_id(&mut self) -> Option<[u8; 16]> {
        self()
    }
}

/// The result of adding a show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Added {
    pub show: ShowId,
    /// The address was already in the library, so nothing changed.
    pub already_present: bool,
}

/// An episode with its derived listening values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpisodeView {
    pub episode: Episode,
    pub status: Status,
    pub position_ms: u64,
    /// Duration minus position; absent if the duration is unknown or the
    /// result isn't above zero.
    pub time_left_ms: Option<u64>,
    pub queued: bool,
}

impl From<EpisodeRecord> for EpisodeView {
    fn from(record: EpisodeRecord) -> Self {
        let position_ms = record.listening.position_ms();
        let time_left_ms = record
            .episode
            .duration_secs
            .and_then(|seconds| seconds.checked_mul(1_000))
            .and_then(|duration| duration.checked_sub(position_ms))
            .filter(|left| *left > 0);
        EpisodeView {
            status: record.listening.status(),
            queued: record.is_queued(),
            position_ms,
            time_left_ms,
            episode: record.episode,
        }
    }
}

/// The library: rules over a store.
pub struct Library<S> {
    store: S,
    /// Serializes changes and guards no data, so a fault while planning can
    /// clear its poison safely (research R2).
    changes: Mutex<()>,
}

impl<S: LibraryStore> Library<S> {
    pub fn new(store: S) -> Self {
        Library {
            store,
            changes: Mutex::new(()),
        }
    }

    pub fn store(&self) -> &S {
        &self.store
    }

    /// Read and plan, then commit the planned batch if it changes anything.
    fn change<T>(
        &self,
        plan: impl FnOnce(&S, &mut Plan) -> Result<T, LibraryError>,
    ) -> Result<T, LibraryError> {
        let _serial = self.changes.lock().unwrap_or_else(PoisonError::into_inner);
        let mut planned = Plan::new(self.store.counter()?);
        let value = plan(&self.store, &mut planned)?;
        if !planned.batch.is_empty() {
            self.store.commit(planned.batch)?;
        }
        Ok(value)
    }

    /// Every show, by folded title, then ID.
    pub fn shows(&self) -> Result<Vec<ShowRecord>, LibraryError> {
        let mut shows: Vec<(String, ShowRecord)> = self
            .store
            .shows()?
            .into_iter()
            .map(|record| (fold(&record.show.title), record))
            .collect();
        shows.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.show.id.cmp(&b.1.show.id)));
        Ok(shows.into_iter().map(|(_, record)| record).collect())
    }

    pub fn show(&self, id: ShowId) -> Result<Show, LibraryError> {
        self.store.show(id)?.ok_or(LibraryError::NotFound)
    }

    /// The show that has or had an address equivalent to `address`.
    pub fn find_show(&self, address: &FeedAddress) -> Result<Option<ShowId>, LibraryError> {
        Ok(self.store.show_by_address(address)?.map(|show| show.id))
    }

    /// A show's episodes: newest first, undated last, then feed order, then ID.
    pub fn episodes(&self, show: ShowId) -> Result<Vec<EpisodeView>, LibraryError> {
        if self.store.show(show)?.is_none() {
            return Err(LibraryError::NotFound);
        }
        let mut records = self.store.episodes(show)?;
        records.sort_by(|a, b| episode_order(&a.episode, &b.episode));
        Ok(records.into_iter().map(EpisodeView::from).collect())
    }

    pub fn episode(&self, id: EpisodeId) -> Result<EpisodeView, LibraryError> {
        Ok(record(&self.store, id)?.into())
    }

    /// Add a show from its address and the feed bytes read from
    /// `address.secured()`. If any show has or had an equivalent address,
    /// returns that show and changes nothing. Otherwise adds the show with
    /// every audio episode, unplayed, as a `Subscribe` change.
    pub fn add_show(
        &self,
        address: &FeedAddress,
        feed: &[u8],
        ids: &mut dyn IdSource,
    ) -> Result<Added, LibraryError> {
        self.change(|store, plan| {
            if let Some(show) = store.show_by_address(address)? {
                return Ok(Added {
                    show: show.id,
                    already_present: true,
                });
            }
            let (feed, entries) = parse_feed_bytes(feed).map_err(LibraryError::Feed)?;
            let mut ids = Ids::new(ids);
            let id = ids.show(store)?;
            for (order, entry) in entries.into_iter().enumerate() {
                let episode = new_episode(ids.episode(store)?, id, entry, order);
                plan.batch.write_episodes.push(episode);
            }
            plan.batch.write_shows.push(Show {
                id,
                title: show_title(&feed.title),
                description: feed.description,
                address: address.secured(),
                previous_addresses: Vec::new(),
                podcast_guid: feed.podcast_guid,
                last_refresh: LastRefresh::Succeeded,
            });
            plan.op(Op::Subscribe { show: id });
            Ok(Added {
                show: id,
                already_present: false,
            })
        })
    }

    /// Remove a show with its episodes, their listening state and their Up
    /// Next entries, after an `Unsubscribe` change, in one commit.
    pub fn remove_show(&self, id: ShowId) -> Result<(), LibraryError> {
        self.change(|store, plan| {
            if store.show(id)?.is_none() {
                return Err(LibraryError::NotFound);
            }
            plan.op(Op::Unsubscribe { show: id });
            plan.batch.delete_episodes = store
                .episodes(id)?
                .into_iter()
                .map(|record| record.episode.id)
                .collect();
            plan.batch.delete_shows.push(id);
            Ok(())
        })
    }
}

/// One action's batch being planned, with counters following the stored one.
pub(crate) struct Plan {
    counter: u64,
    batch: Batch,
}

impl Plan {
    fn new(counter: u64) -> Self {
        Plan {
            counter,
            batch: Batch::default(),
        }
    }

    fn op(&mut self, op: Op) {
        self.counter += 1;
        self.batch.changes.push(Change {
            counter: self.counter,
            op,
        });
    }
}

/// IDs drawn from the caller's source for one action, refused if already in
/// use.
pub(crate) struct Ids<'a> {
    source: &'a mut dyn IdSource,
    issued: HashSet<[u8; 16]>,
}

impl<'a> Ids<'a> {
    fn new(source: &'a mut dyn IdSource) -> Self {
        Ids {
            source,
            issued: HashSet::new(),
        }
    }

    fn next(&mut self) -> Result<[u8; 16], LibraryError> {
        let bytes = self.source.next_id().ok_or(LibraryError::IdsUnavailable)?;
        if self.issued.insert(bytes) {
            Ok(bytes)
        } else {
            Err(LibraryError::IdInUse)
        }
    }

    fn show(&mut self, store: &impl LibraryStore) -> Result<ShowId, LibraryError> {
        let id = ShowId::from_bytes(self.next()?);
        match store.show(id)? {
            Some(_) => Err(LibraryError::IdInUse),
            None => Ok(id),
        }
    }

    fn episode(&mut self, store: &impl LibraryStore) -> Result<EpisodeId, LibraryError> {
        let id = EpisodeId::from_bytes(self.next()?);
        match store.episode(id)? {
            Some(_) => Err(LibraryError::IdInUse),
            None => Ok(id),
        }
    }
}

fn record(store: &impl LibraryStore, id: EpisodeId) -> Result<EpisodeRecord, LibraryError> {
    store.episode(id)?.ok_or(LibraryError::NotFound)
}

fn show_title(title: &str) -> String {
    if title.trim().is_empty() {
        UNTITLED_SHOW.to_string()
    } else {
        title.to_string()
    }
}

fn new_episode(id: EpisodeId, show: ShowId, entry: ParsedEpisode, order: usize) -> Episode {
    Episode {
        id,
        show,
        keys: EpisodeKeys::from_episode(&entry),
        title: entry.title,
        published: entry.published,
        duration_secs: entry.duration_secs,
        chapters: entry.chapters,
        audio: entry.enclosure,
        in_feed: true,
        feed_order: u32::try_from(order).unwrap_or(u32::MAX),
    }
}
