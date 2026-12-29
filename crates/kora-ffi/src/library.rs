//! The `Library` object: kora's one stateful export
//! ([contracts/library-boundary.md], [ADR-017]).
//!
//! It wraps `kora-library` over the in-memory store, so the library is
//! forgotten when the app closes. Every constructor and method returns
//! `Result`. IDs cross as 16 bytes; any other length is `NotFound`. No record
//! holds an audio address, match keys, a publisher ID or a feed address, except
//! `RefreshRequest.url`, which Swift wraps at once in a redacting type.
//!
//! Progress, seek, stop, finish and start are not exported until the player
//! (#79) calls them (research R6).
//!
//! [contracts/library-boundary.md]: https://github.com/kafkade/kora/blob/main/specs/004-podcast-library/contracts/library-boundary.md
//! [ADR-017]: https://github.com/kafkade/kora/blob/main/docs/adr/017-library-core-and-storage-boundary.md

use std::sync::Arc;

use kora_feed::address::FeedAddress;
use kora_library::model::{self, FailureReason, ShowId, Status};
use kora_library::refresh::{self, RequestKind};
use kora_library::store::ShowRecord;
use kora_library::{EpisodeView, MemoryStore};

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

/// The listener's library. In memory only: nothing is saved.
#[derive(uniffi::Object)]
pub struct Library {
    inner: kora_library::Library<MemoryStore>,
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
    /// An empty library, kept in memory only.
    #[uniffi::constructor]
    pub fn in_memory() -> Result<Arc<Self>, KoraError> {
        enter();
        Ok(Library::with_id_source(random_id))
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
}

/// Rust-only helpers, not part of the bindings.
impl Library {
    /// A library whose new IDs come from `ids` (tests).
    #[doc(hidden)]
    pub fn with_id_source(ids: IdSource) -> Arc<Self> {
        Arc::new(Library {
            inner: kora_library::Library::new(MemoryStore::new()),
            ids,
        })
    }

    /// The store underneath, so tests can inject a fault into its commit.
    #[doc(hidden)]
    pub fn memory_store(&self) -> &MemoryStore {
        self.inner.store()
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

fn show_id(bytes: &[u8]) -> Result<ShowId, KoraError> {
    let bytes: [u8; 16] = bytes.try_into().map_err(|_| KoraError::NotFound)?;
    Ok(ShowId::from_bytes(bytes))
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
