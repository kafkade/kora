//! Shows, episodes, listening state and Up Next entries (data-model.md).
//!
//! Published data comes from feeds and OPML files and changes only by adding,
//! importing and refreshing. Listening state and Up Next entries change only
//! through listener operations ([`crate::change::Op`]), and are kept apart
//! from published data (FR-004).

use kora_feed::chapters::Chapter;

pub use kora_feed::address::FeedAddress;
pub use kora_feed::identity::{EpisodeId, EpisodeKeys, ShowId};

/// The title given to a show whose feed or OPML entry has none.
pub const UNTITLED_SHOW: &str = "Untitled show";

/// Above this position an unplayed episode is in progress.
pub const IN_PROGRESS_FROM_MS: u64 = 10_000;

/// The longest time left at which stopping finishes an episode.
pub const FINISHED_WITHIN_MS: u64 = 30_000;

/// The most episodes a search lists; the total is reported as well.
pub const SEARCH_EPISODE_LIMIT: usize = 200;

/// Why a show's last refresh failed: a category, plus an HTTP status where
/// relevant. Never text from the network, a feed or an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FailureReason {
    /// No network connection.
    Offline,
    /// The server couldn't be reached, or refused a secure connection.
    Unreachable,
    TimedOut,
    /// The server answered with this unsuccessful HTTP status.
    HttpStatus(u16),
    TooLarge,
    TooManyRedirects,
    /// The response couldn't be read as a feed.
    Malformed,
    /// A readable feed in a format kora doesn't support.
    Unsupported,
    /// The feed's text encoding couldn't be read.
    Encoding,
}

/// The result of a show's last refresh. A failure changes nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LastRefresh {
    NeverRead,
    Succeeded,
    Failed(FailureReason),
}

/// A show, as published by its feed. Its address can be a credential, so
/// `Debug` never prints it in full.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Show {
    pub id: ShowId,
    pub title: String,
    pub description: String,
    /// Unique by equivalence across every show's current and previous
    /// addresses.
    pub address: FeedAddress,
    /// Addresses the show had before, kept while it exists.
    pub previous_addresses: Vec<FeedAddress>,
    /// Recorded for #105; never used for matching.
    pub podcast_guid: Option<String>,
    pub last_refresh: LastRefresh,
}

impl Show {
    /// Whether `address` is equivalent to this show's current or a previous
    /// address.
    pub fn has_or_had(&self, address: &FeedAddress) -> bool {
        self.address.equivalent(address)
            || self
                .previous_addresses
                .iter()
                .any(|previous| previous.equivalent(address))
    }
}

/// An episode, as published by its show's feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Episode {
    pub id: EpisodeId,
    /// Fixed when the episode is first seen.
    pub show: ShowId,
    pub title: String,
    /// UTC seconds.
    pub published: Option<i64>,
    pub duration_secs: Option<u64>,
    pub chapters: Vec<Chapter>,
    pub audio: FeedAddress,
    /// The match keys from the same snapshot (ADR-009).
    pub keys: EpisodeKeys,
    /// Whether the last readable feed listed it.
    pub in_feed: bool,
    /// Position in that feed; breaks ties between equal dates.
    pub feed_order: u32,
}

/// A value with the counter of the operation that set it (ADR-013).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Stamped<T> {
    pub counter: u64,
    pub value: T,
}

/// What the listener did with one episode. Positions are milliseconds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct ListeningState {
    /// The latest seek.
    pub seek: Option<Stamped<u64>>,
    /// The furthest progress since that seek.
    pub furthest: Option<Stamped<u64>>,
    /// The latest played (`true`) or unplayed (`false`) mark.
    pub played: Option<Stamped<bool>>,
}

impl ListeningState {
    /// The larger of the latest seek and the furthest progress since, or 0.
    pub fn position_ms(&self) -> u64 {
        let seek = self.seek.as_ref().map_or(0, |seek| seek.value);
        let furthest = self.furthest.as_ref().map_or(0, |furthest| furthest.value);
        seek.max(furthest)
    }

    pub fn is_played(&self) -> bool {
        self.played.as_ref().is_some_and(|played| played.value)
    }

    pub fn status(&self) -> Status {
        if self.is_played() {
            Status::Played
        } else if self.position_ms() > IN_PROGRESS_FROM_MS {
            Status::InProgress
        } else {
            Status::Unplayed
        }
    }
}

/// An episode's status, derived from its listening state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    Unplayed,
    InProgress,
    Played,
}

/// One episode's Up Next registers. Membership and position are separate,
/// as ADR-013 merges them separately.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QueueEntry {
    pub episode: EpisodeId,
    /// The latest insert (`true`) or remove (`false`).
    pub member: Option<Stamped<bool>>,
    /// The fractional index from the latest insert or move.
    pub index: Option<Stamped<String>>,
}

impl QueueEntry {
    pub fn is_member(&self) -> bool {
        self.member.as_ref().is_some_and(|member| member.value)
    }

    pub fn index(&self) -> &str {
        self.index.as_ref().map_or("", |index| index.value.as_str())
    }
}

/// Episode order: publication date, newest first, undated last; then position
/// in the feed; then ID.
pub fn episode_order(a: &Episode, b: &Episode) -> std::cmp::Ordering {
    let date = match (a.published, b.published) {
        (Some(a), Some(b)) => b.cmp(&a),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    };
    date.then(a.feed_order.cmp(&b.feed_order))
        .then(a.id.cmp(&b.id))
}
