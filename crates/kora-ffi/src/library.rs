//! The `Library` object: kora's one stateful export
//! ([contracts/library-boundary.md], [ADR-017]).
//!
//! It wraps `kora-library` over [`Store`]: the encrypted library on the device
//! (`kora-store`, spec 006), or, only with the tests' `memory-backend` feature,
//! the in-memory store. Every constructor and method returns `Result`. IDs cross as 16 bytes; any other length is `NotFound`. No record
//! holds an audio address, match keys, a publisher ID or a feed address, except
//! `RefreshRequest.url`, which Swift wraps at once in a redacting type.
//!
//! Progress, seek, stop, finish and start are not exported until the player
//! (#79) calls them (research R6).
//!
//! [contracts/library-boundary.md]: https://github.com/kafkade/kora/blob/main/specs/004-podcast-library/contracts/library-boundary.md
//! [ADR-017]: https://github.com/kafkade/kora/blob/main/docs/adr/017-library-core-and-storage-boundary.md

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::path::Path;
use std::sync::Arc;

use kora_feed::address::{AddressError, FeedAddress};
use kora_feed::opml::{self, PrivateFeeds};
use kora_library::EpisodeView;
#[cfg(feature = "memory-backend")]
use kora_library::MemoryStore;
use kora_library::change::Batch;
use kora_library::model::{self, EpisodeId, FailureReason, QueueEntry, Show, ShowId, Status};
use kora_library::refresh::{self, RequestKind};
use kora_library::store::{EpisodeRecord, LibraryStore, SearchHits, ShowRecord, StoreError};
use kora_store::EncryptedStore;

use crate::launch::{OpenFailure, OpenNotices};
use crate::{KoraError, enter};

/// Where new IDs come from. The real source draws 16 random bytes from the
/// system; tests can supply their own.
type IdSource = fn() -> Option<[u8; 16]>;

/// 16 bytes from the system's random source, or `None` if it fails, which
/// changes nothing (research R4).
fn random_id() -> Option<[u8; 16]> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes)
}

/// Where the library keeps its data (contracts/library-boundary.md § The
/// `Library` object's store).
pub enum Store {
    /// The encrypted library on the device.
    Encrypted(EncryptedStore),
    /// In memory only, for `kora-ffi`'s tests (`memory-backend`).
    #[cfg(feature = "memory-backend")]
    Memory(Box<MemoryStore>),
}

impl LibraryStore for Store {
    fn shows(&self) -> Result<Vec<ShowRecord>, StoreError> {
        match self {
            Store::Encrypted(store) => store.shows(),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.shows(),
        }
    }

    fn show(&self, id: ShowId) -> Result<Option<Show>, StoreError> {
        match self {
            Store::Encrypted(store) => store.show(id),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.show(id),
        }
    }

    fn show_by_address(&self, address: &FeedAddress) -> Result<Option<Show>, StoreError> {
        match self {
            Store::Encrypted(store) => store.show_by_address(address),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.show_by_address(address),
        }
    }

    fn episodes(&self, show: ShowId) -> Result<Vec<EpisodeRecord>, StoreError> {
        match self {
            Store::Encrypted(store) => store.episodes(show),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.episodes(show),
        }
    }

    fn episode(&self, id: EpisodeId) -> Result<Option<EpisodeRecord>, StoreError> {
        match self {
            Store::Encrypted(store) => store.episode(id),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.episode(id),
        }
    }

    fn queue(&self) -> Result<Vec<QueueEntry>, StoreError> {
        match self {
            Store::Encrypted(store) => store.queue(),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.queue(),
        }
    }

    fn search(&self, folded_text: &str, limit: usize) -> Result<SearchHits, StoreError> {
        match self {
            Store::Encrypted(store) => store.search(folded_text, limit),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.search(folded_text, limit),
        }
    }

    fn counter(&self) -> Result<u64, StoreError> {
        match self {
            Store::Encrypted(store) => store.counter(),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.counter(),
        }
    }

    fn commit(&self, batch: Batch) -> Result<(), StoreError> {
        match self {
            Store::Encrypted(store) => store.commit(batch),
            #[cfg(feature = "memory-backend")]
            Store::Memory(store) => store.commit(batch),
        }
    }
}

/// The listener's library.
#[derive(uniffi::Object)]
pub struct Library {
    inner: kora_library::Library<Store>,
    ids: IdSource,
}

/// The result of adding a show.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AddedShow {
    pub show: Vec<u8>,
    /// The address was already in the library, so nothing changed.
    pub already_present: bool,
}

/// A show in the library, listed by title.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ShowItem {
    pub id: Vec<u8>,
    pub title: String,
    pub description: String,
    /// The newest episode's publication date, in UTC seconds.
    pub latest_episode_utc_secs: Option<i64>,
    pub last_refresh: LastRefresh,
    /// The stored address still uses `http`: a secure retrieval hasn't worked
    /// yet (spec 004 D7).
    pub was_insecure: bool,
    pub queued_episodes: u64,
    pub played_episodes: u64,
}

/// An episode with its derived listening values.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct EpisodeItem {
    pub id: Vec<u8>,
    pub show: Vec<u8>,
    pub show_title: String,
    pub title: String,
    pub published_utc_secs: Option<i64>,
    pub duration_secs: Option<u64>,
    pub status: EpisodeStatus,
    pub position_ms: u64,
    /// Absent if the duration is unknown or nothing is left.
    pub time_left_ms: Option<u64>,
    pub in_up_next: bool,
    /// `false` shows "No longer in the feed".
    pub in_feed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum EpisodeStatus {
    Unplayed,
    InProgress,
    Played,
}

/// The result of a show's last refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum LastRefresh {
    NeverRead,
    Succeeded,
    Failed { reason: RefreshFailure },
}

/// Why a refresh failed: a category, plus an HTTP status where relevant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RefreshFailure {
    Offline,
    /// The server couldn't be reached, or refused a secure connection.
    Unreachable,
    TimedOut,
    HttpStatus {
        status: u16,
    },
    TooLarge,
    TooManyRedirects,
    Malformed,
    Unsupported,
    Encoding,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum RefreshKind {
    /// The show's current address.
    Current,
    /// A follow-up for the address its feed announced.
    Announced,
}

/// What to retrieve for one show. `url` is always `https` and may carry a
/// credential: Swift wraps it at once in a redacting type and never logs it.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct RefreshRequest {
    pub show: Vec<u8>,
    pub url: String,
    pub is_private: bool,
    pub kind: RefreshKind,
}

/// The largest OPML file kora reads (spec 004 data-model.md Limits).
pub const MAX_OPML_BYTES: usize = 10 * 1024 * 1024;

/// An entry in an OPML file, by its position and title. No address crosses.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ImportEntry {
    /// Its 1-based position among the file's feed entries.
    pub position: u64,
    pub title: String,
}

/// Why an entry can't be imported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum SkipReason {
    MissingAddress,
    AddressEmpty,
    AddressMalformed,
    AddressUnsupportedScheme,
    AddressMissingHost,
}

#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SkippedEntry {
    pub entry: ImportEntry,
    pub reason: SkipReason,
}

/// What importing a file would do (spec 004 data-model.md `Import summary`).
/// Built from the file's bytes, never stored.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ImportSummary {
    /// Shows that would be added, in file order.
    pub new: Vec<ImportEntry>,
    /// Entries already in the library, or repeated in the file.
    pub already_present: Vec<ImportEntry>,
    pub skipped: Vec<SkippedEntry>,
}

/// What handing back a refresh did.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum RefreshOutcome {
    /// The feed was read and the show updated.
    Updated {
        new_episodes: u64,
        /// A follow-up for a newly announced address, at most one per refresh.
        follow_up: Option<RefreshRequest>,
    },
    /// The bytes couldn't be read as a feed. For a current address the reason
    /// was recorded; nothing else changed.
    Failed { reason: RefreshFailure },
    /// The request no longer applies; nothing changed.
    Discarded,
}

#[uniffi::export]
impl Library {
    /// Make the library in `folder`, which holds none of its files, with the
    /// 32-byte `key` (contracts/launch.md create step 4). Every failure is
    /// `CreationFailed`; the next launch decides again from the disk.
    #[uniffi::constructor]
    pub fn create(folder: String, key: Vec<u8>) -> Result<Arc<Self>, OpenFailure> {
        enter();
        let key = kora_store::database_key(key).map_err(OpenFailure::creation_failed)?;
        let store = EncryptedStore::create(Path::new(&folder), &key)?;
        Ok(Library::over(Store::Encrypted(store), random_id))
    }

    /// Open the library in `folder` with the 32-byte `key`: classify it, then
    /// maintain it (contracts/launch.md "Open").
    #[uniffi::constructor]
    pub fn open(folder: String, key: Vec<u8>) -> Result<Arc<Self>, OpenFailure> {
        enter();
        Library::open_with_ids(&folder, key, random_id)
    }

    /// What opening did that the listener is told once; then cleared.
    pub fn notices(&self) -> Result<OpenNotices, KoraError> {
        enter();
        Ok(match self.inner.store() {
            Store::Encrypted(store) => store.notices().into(),
            #[cfg(feature = "memory-backend")]
            Store::Memory(_) => OpenNotices::default(),
        })
    }

    /// The show that has or had an address equivalent to `address`.
    pub fn find_show(&self, address: String) -> Result<Option<Vec<u8>>, KoraError> {
        enter();
        let address = FeedAddress::parse(&address)?;
        Ok(self
            .inner
            .find_show(&address)?
            .map(|show| show.as_bytes().to_vec()))
    }

    /// Add a show from its entered address and the feed bytes retrieved for
    /// its preview, without retrieving again. An equivalent current or earlier
    /// address returns the existing show and changes nothing.
    pub fn add_show(&self, address: String, bytes: Vec<u8>) -> Result<AddedShow, KoraError> {
        enter();
        let address = FeedAddress::parse(&address)?;
        let mut ids = self.ids;
        let added = self.inner.add_show(&address, &bytes, &mut ids)?;
        Ok(AddedShow {
            show: added.show.as_bytes().to_vec(),
            already_present: added.already_present,
        })
    }

    /// Remove a show with its episodes, their listening state and Up Next
    /// entries.
    pub fn remove_show(&self, show: Vec<u8>) -> Result<(), KoraError> {
        enter();
        Ok(self.inner.remove_show(show_id(&show)?)?)
    }

    /// Every show, by title.
    pub fn shows(&self) -> Result<Vec<ShowItem>, KoraError> {
        enter();
        self.inner
            .shows()?
            .into_iter()
            .map(|record| self.show_item(record))
            .collect()
    }

    /// A show's episodes: newest first, undated last.
    pub fn episodes(&self, show: Vec<u8>) -> Result<Vec<EpisodeItem>, KoraError> {
        enter();
        let show = self.inner.show(show_id(&show)?)?;
        Ok(self
            .inner
            .episodes(show.id)?
            .into_iter()
            .map(|view| episode_item(view, &show.title))
            .collect())
    }

    /// What to retrieve to refresh a show from its current address.
    pub fn begin_refresh(&self, show: Vec<u8>) -> Result<RefreshRequest, KoraError> {
        enter();
        Ok(request_item(&self.inner.begin_refresh(show_id(&show)?)?))
    }

    /// Hand back the bytes retrieved for `request`.
    pub fn complete_refresh(
        &self,
        request: RefreshRequest,
        bytes: Vec<u8>,
    ) -> Result<RefreshOutcome, KoraError> {
        enter();
        let request = library_request(&request)?;
        let mut ids = self.ids;
        let outcome = self.inner.complete_refresh(&request, &bytes, &mut ids)?;
        Ok(match outcome {
            refresh::RefreshOutcome::Updated {
                new_episodes,
                follow_up,
            } => RefreshOutcome::Updated {
                new_episodes: u64::try_from(new_episodes).unwrap_or(u64::MAX),
                follow_up: follow_up.as_ref().map(request_item),
            },
            refresh::RefreshOutcome::Failed(reason) => RefreshOutcome::Failed {
                reason: reason.into(),
            },
            refresh::RefreshOutcome::Discarded => RefreshOutcome::Discarded,
        })
    }

    /// What importing `bytes` as OPML would do, changing nothing. A file over
    /// 10 MiB is `OpmlTooLarge`.
    pub fn read_import(&self, bytes: Vec<u8>) -> Result<ImportSummary, KoraError> {
        enter();
        let summary = self.inner.import_summary(opml_bytes(&bytes)?)?;
        Ok(ImportSummary {
            new: summary.new.into_iter().map(import_entry).collect(),
            already_present: summary
                .already_present
                .into_iter()
                .map(import_entry)
                .collect(),
            skipped: summary
                .skipped
                .into_iter()
                .map(|skipped| SkippedEntry {
                    entry: import_entry(skipped.entry),
                    reason: skipped.reason.into(),
                })
                .collect(),
        })
    }

    /// Add a show for each new entry in `bytes`, in file order, titled from
    /// the file and not yet read. Returns the added shows' IDs.
    pub fn import_shows(&self, bytes: Vec<u8>) -> Result<Vec<Vec<u8>>, KoraError> {
        enter();
        let bytes = opml_bytes(&bytes)?;
        let mut ids = self.ids;
        Ok(self
            .inner
            .import(bytes, &mut ids)?
            .into_iter()
            .map(|show| show.as_bytes().to_vec())
            .collect())
    }

    /// Titles of the shows whose addresses carry a credential, by title.
    pub fn private_export_titles(&self) -> Result<Vec<String>, KoraError> {
        enter();
        Ok(self.inner.private_export_titles()?)
    }

    /// Every show as OPML text, with private ones only when `include_private`.
    /// The listener asked for it, so it holds addresses.
    pub fn export_subscriptions(&self, include_private: bool) -> Result<String, KoraError> {
        enter();
        Ok(self.inner.export(if include_private {
            PrivateFeeds::Include
        } else {
            PrivateFeeds::LeaveOut
        })?)
    }

    /// Report that retrieving `request` failed. A current address's failure is
    /// recorded and nothing else changes; a request that no longer applies is
    /// ignored.
    pub fn fail_refresh(
        &self,
        request: RefreshRequest,
        reason: RefreshFailure,
    ) -> Result<(), KoraError> {
        enter();
        let request = library_request(&request)?;
        self.inner.fail_refresh(&request, reason.into())?;
        Ok(())
    }

    /// Up Next, in order. Each is an `EpisodeItem`, the contract's `UpNextItem`.
    pub fn up_next(&self) -> Result<Vec<EpisodeItem>, KoraError> {
        enter();
        let mut titles = ShowTitles::default();
        self.inner
            .up_next()?
            .into_iter()
            .map(|view| self.titled_item(view, &mut titles))
            .collect()
    }

    /// Put the episode first in Up Next, moving it if it's already there.
    pub fn play_next(&self, episode: Vec<u8>) -> Result<(), KoraError> {
        enter();
        Ok(self.inner.play_next(episode_id(&episode)?)?)
    }

    /// Put the episode last in Up Next, moving it if it's already there.
    pub fn add_to_end(&self, episode: Vec<u8>) -> Result<(), KoraError> {
        enter();
        Ok(self.inner.add_to_end(episode_id(&episode)?)?)
    }

    /// Move a queued episode before another queued one, or to the end when
    /// `before` is absent.
    pub fn move_up_next(&self, episode: Vec<u8>, before: Option<Vec<u8>>) -> Result<(), KoraError> {
        enter();
        let before = before.as_deref().map(episode_id).transpose()?;
        Ok(self.inner.move_in_up_next(episode_id(&episode)?, before)?)
    }

    /// Take the episode out of Up Next. Played state and position stay.
    pub fn remove_from_up_next(&self, episode: Vec<u8>) -> Result<(), KoraError> {
        enter();
        Ok(self.inner.remove_from_up_next(episode_id(&episode)?)?)
    }

    /// Mark the episode played; it leaves Up Next. Position is unchanged.
    pub fn mark_played(&self, episode: Vec<u8>) -> Result<(), KoraError> {
        enter();
        Ok(self.inner.mark_played(episode_id(&episode)?)?)
    }

    /// Mark the episode unplayed, from the start. Up Next is unchanged.
    pub fn mark_unplayed(&self, episode: Vec<u8>) -> Result<(), KoraError> {
        enter();
        Ok(self.inner.mark_unplayed(episode_id(&episode)?)?)
    }

    /// Shows and episodes whose titles contain `text`, ignoring capitals and
    /// accents. Text of only spaces or symbols finds nothing.
    pub fn search(&self, text: String) -> Result<SearchResults, KoraError> {
        enter();
        let results = self.inner.search(&text)?;
        let mut titles = ShowTitles::default();
        Ok(SearchResults {
            shows: results
                .shows
                .into_iter()
                .map(|record| self.show_item(record))
                .collect::<Result<_, _>>()?,
            episodes: results
                .episodes
                .into_iter()
                .map(|view| self.titled_item(view, &mut titles))
                .collect::<Result<_, _>>()?,
            total_episodes: u64::try_from(results.total_episodes).unwrap_or(u64::MAX),
        })
    }
}

/// Shows and episodes found by a search (spec 004 data-model.md Limits:
/// at most 200 episodes are listed).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SearchResults {
    /// Every matching show, by title.
    pub shows: Vec<ShowItem>,
    /// At most 200 matching episodes, by show, then newest first.
    pub episodes: Vec<EpisodeItem>,
    /// How many episodes matched in all.
    pub total_episodes: u64,
}

/// Show titles already looked up while listing episodes from several shows.
#[derive(Default)]
struct ShowTitles(HashMap<ShowId, String>);

/// Rust-only helpers, not part of the bindings.
impl Library {
    /// A library in memory whose new IDs come from `ids` (tests, with
    /// `memory-backend`). Never exported.
    #[cfg(feature = "memory-backend")]
    #[doc(hidden)]
    pub fn memory_with_ids(ids: IdSource) -> Arc<Self> {
        Library::over(Store::Memory(Box::new(MemoryStore::new())), ids)
    }

    /// Open the encrypted library in `folder`, as `open` does, with new IDs
    /// from `ids` (tests). Never exported.
    #[doc(hidden)]
    pub fn open_with_ids(
        folder: &str,
        key: Vec<u8>,
        ids: IdSource,
    ) -> Result<Arc<Self>, OpenFailure> {
        let key = kora_store::database_key(key).map_err(OpenFailure::refused)?;
        let store = EncryptedStore::open(Path::new(folder), &key)?;
        Ok(Library::over(Store::Encrypted(store), ids))
    }

    /// The in-memory store underneath, so tests can inject a fault into its
    /// commit; `None` for the encrypted library.
    #[cfg(feature = "memory-backend")]
    #[doc(hidden)]
    pub fn memory_store(&self) -> Option<&MemoryStore> {
        match self.inner.store() {
            Store::Memory(store) => Some(store),
            Store::Encrypted(_) => None,
        }
    }

    fn over(store: Store, ids: IdSource) -> Arc<Self> {
        Arc::new(Library {
            inner: kora_library::Library::new(store),
            ids,
        })
    }

    /// An episode item with its show's title, looked up once per show.
    fn titled_item(
        &self,
        view: EpisodeView,
        titles: &mut ShowTitles,
    ) -> Result<EpisodeItem, KoraError> {
        let show = view.episode.show;
        let title = match titles.0.entry(show) {
            Entry::Occupied(entry) => entry.into_mut(),
            Entry::Vacant(entry) => entry.insert(self.inner.show(show)?.title),
        };
        Ok(episode_item(view, title))
    }

    fn show_item(&self, record: ShowRecord) -> Result<ShowItem, KoraError> {
        let latest_episode_utc_secs = self
            .inner
            .episodes(record.show.id)?
            .iter()
            .filter_map(|view| view.episode.published)
            .max();
        Ok(ShowItem {
            id: record.show.id.as_bytes().to_vec(),
            was_insecure: !record
                .show
                .address
                .expose_canonical()
                .starts_with("https://"),
            title: record.show.title,
            description: record.show.description,
            latest_episode_utc_secs,
            last_refresh: record.show.last_refresh.into(),
            queued_episodes: u64::try_from(record.queued).unwrap_or(u64::MAX),
            played_episodes: u64::try_from(record.played).unwrap_or(u64::MAX),
        })
    }
}

fn opml_bytes(bytes: &[u8]) -> Result<&[u8], KoraError> {
    if bytes.len() > MAX_OPML_BYTES {
        Err(KoraError::OpmlTooLarge)
    } else {
        Ok(bytes)
    }
}

fn import_entry(entry: opml::EntryRef) -> ImportEntry {
    ImportEntry {
        position: u64::try_from(entry.position).unwrap_or(u64::MAX),
        title: entry.title,
    }
}

impl From<opml::SkipReason> for SkipReason {
    fn from(reason: opml::SkipReason) -> Self {
        match reason {
            opml::SkipReason::MissingAddress => SkipReason::MissingAddress,
            opml::SkipReason::InvalidAddress(AddressError::Empty) => SkipReason::AddressEmpty,
            opml::SkipReason::InvalidAddress(AddressError::Malformed) => {
                SkipReason::AddressMalformed
            }
            opml::SkipReason::InvalidAddress(AddressError::UnsupportedScheme) => {
                SkipReason::AddressUnsupportedScheme
            }
            opml::SkipReason::InvalidAddress(AddressError::MissingHost) => {
                SkipReason::AddressMissingHost
            }
        }
    }
}

fn show_id(bytes: &[u8]) -> Result<ShowId, KoraError> {
    let bytes: [u8; 16] = bytes.try_into().map_err(|_| KoraError::NotFound)?;
    Ok(ShowId::from_bytes(bytes))
}

fn episode_id(bytes: &[u8]) -> Result<EpisodeId, KoraError> {
    let bytes: [u8; 16] = bytes.try_into().map_err(|_| KoraError::NotFound)?;
    Ok(EpisodeId::from_bytes(bytes))
}

fn episode_item(view: EpisodeView, show_title: &str) -> EpisodeItem {
    EpisodeItem {
        id: view.episode.id.as_bytes().to_vec(),
        show: view.episode.show.as_bytes().to_vec(),
        show_title: show_title.to_string(),
        title: view.episode.title,
        published_utc_secs: view.episode.published,
        duration_secs: view.episode.duration_secs,
        status: view.status.into(),
        position_ms: view.position_ms,
        time_left_ms: view.time_left_ms,
        in_up_next: view.queued,
        in_feed: view.episode.in_feed,
    }
}

fn request_item(request: &refresh::RefreshRequest) -> RefreshRequest {
    RefreshRequest {
        show: request.show.as_bytes().to_vec(),
        url: request.url.expose_canonical().to_string(),
        is_private: request.url.is_private(),
        kind: match request.kind {
            RequestKind::Current => RefreshKind::Current,
            RequestKind::Announced => RefreshKind::Announced,
        },
    }
}

/// A request handed back from Swift. The library checks that it still applies.
fn library_request(request: &RefreshRequest) -> Result<refresh::RefreshRequest, KoraError> {
    Ok(refresh::RefreshRequest {
        show: show_id(&request.show)?,
        url: FeedAddress::parse(&request.url)?,
        kind: match request.kind {
            RefreshKind::Current => RequestKind::Current,
            RefreshKind::Announced => RequestKind::Announced,
        },
    })
}

impl From<Status> for EpisodeStatus {
    fn from(status: Status) -> Self {
        match status {
            Status::Unplayed => EpisodeStatus::Unplayed,
            Status::InProgress => EpisodeStatus::InProgress,
            Status::Played => EpisodeStatus::Played,
        }
    }
}

impl From<model::LastRefresh> for LastRefresh {
    fn from(last: model::LastRefresh) -> Self {
        match last {
            model::LastRefresh::NeverRead => LastRefresh::NeverRead,
            model::LastRefresh::Succeeded => LastRefresh::Succeeded,
            model::LastRefresh::Failed(reason) => LastRefresh::Failed {
                reason: reason.into(),
            },
        }
    }
}

impl From<FailureReason> for RefreshFailure {
    fn from(reason: FailureReason) -> Self {
        match reason {
            FailureReason::Offline => RefreshFailure::Offline,
            FailureReason::Unreachable => RefreshFailure::Unreachable,
            FailureReason::TimedOut => RefreshFailure::TimedOut,
            FailureReason::HttpStatus(status) => RefreshFailure::HttpStatus { status },
            FailureReason::TooLarge => RefreshFailure::TooLarge,
            FailureReason::TooManyRedirects => RefreshFailure::TooManyRedirects,
            FailureReason::Malformed => RefreshFailure::Malformed,
            FailureReason::Unsupported => RefreshFailure::Unsupported,
            FailureReason::Encoding => RefreshFailure::Encoding,
        }
    }
}

impl From<RefreshFailure> for FailureReason {
    fn from(reason: RefreshFailure) -> Self {
        match reason {
            RefreshFailure::Offline => FailureReason::Offline,
            RefreshFailure::Unreachable => FailureReason::Unreachable,
            RefreshFailure::TimedOut => FailureReason::TimedOut,
            RefreshFailure::HttpStatus { status } => FailureReason::HttpStatus(status),
            RefreshFailure::TooLarge => FailureReason::TooLarge,
            RefreshFailure::TooManyRedirects => FailureReason::TooManyRedirects,
            RefreshFailure::Malformed => FailureReason::Malformed,
            RefreshFailure::Unsupported => FailureReason::Unsupported,
            RefreshFailure::Encoding => FailureReason::Encoding,
        }
    }
}
