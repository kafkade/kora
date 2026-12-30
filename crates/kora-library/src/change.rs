//! ADR-013 operations, numbered changes and the batches a store commits.

use crate::model::{Episode, EpisodeId, ListeningState, QueueEntry, Show, ShowId, Stamped};

/// A listener operation (ADR-013). Only the subscription, progress, played
/// and queue operations Stage 1 needs; settings and cloud deletion come with
/// the features that use them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Op {
    Subscribe {
        show: ShowId,
    },
    Unsubscribe {
        show: ShowId,
    },
    /// Progress reached this position, in milliseconds.
    Advance {
        episode: EpisodeId,
        position_ms: u64,
    },
    /// A deliberate seek to this position, in milliseconds.
    Seek {
        episode: EpisodeId,
        position_ms: u64,
    },
    MarkPlayed {
        episode: EpisodeId,
    },
    MarkUnplayed {
        episode: EpisodeId,
    },
    QueueInsert {
        episode: EpisodeId,
        index: String,
    },
    QueueMove {
        episode: EpisodeId,
        index: String,
    },
    QueueRemove {
        episode: EpisodeId,
    },
}

impl Op {
    /// The episode the operation is about, if any.
    pub fn episode(&self) -> Option<EpisodeId> {
        match self {
            Op::Subscribe { .. } | Op::Unsubscribe { .. } => None,
            Op::Advance { episode, .. }
            | Op::Seek { episode, .. }
            | Op::MarkPlayed { episode }
            | Op::MarkUnplayed { episode }
            | Op::QueueInsert { episode, .. }
            | Op::QueueMove { episode, .. }
            | Op::QueueRemove { episode } => Some(*episode),
        }
    }
}

/// An operation with its local counter. Counters rise by one per change.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Change {
    pub counter: u64,
    pub op: Op,
}

/// Everything one action changes, committed completely or not at all.
///
/// A store applies published rows first (deleting an episode deletes its
/// listening state and Up Next entry), then the changes in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Batch {
    pub changes: Vec<Change>,
    pub write_shows: Vec<Show>,
    pub delete_shows: Vec<ShowId>,
    pub write_episodes: Vec<Episode>,
    pub delete_episodes: Vec<EpisodeId>,
}

impl Batch {
    pub fn is_empty(&self) -> bool {
        self.changes.is_empty()
            && self.write_shows.is_empty()
            && self.delete_shows.is_empty()
            && self.write_episodes.is_empty()
            && self.delete_episodes.is_empty()
    }
}

/// Apply one change to an episode's listening state and Up Next entry, by
/// ADR-013's rules: furthest progress unless a later seek; the latest played
/// mark; queue membership by the latest insert or remove, and position by the
/// latest insert or move. Every store applies changes with this function.
pub fn apply(change: &Change, listening: &mut ListeningState, entry: &mut QueueEntry) {
    let counter = change.counter;
    match &change.op {
        Op::Subscribe { .. } | Op::Unsubscribe { .. } => {}
        Op::Advance { position_ms, .. } => {
            if listening
                .seek
                .as_ref()
                .is_some_and(|seek| seek.counter > counter)
            {
                return;
            }
            let furthest = listening
                .furthest
                .as_ref()
                .map_or(*position_ms, |furthest| furthest.value.max(*position_ms));
            listening.furthest = Some(Stamped {
                counter,
                value: furthest,
            });
        }
        Op::Seek { position_ms, .. } => {
            if newer(&listening.seek, counter) {
                listening.seek = Some(Stamped {
                    counter,
                    value: *position_ms,
                });
                if listening
                    .furthest
                    .as_ref()
                    .is_some_and(|furthest| furthest.counter < counter)
                {
                    listening.furthest = None;
                }
            }
        }
        Op::MarkPlayed { .. } | Op::MarkUnplayed { .. } => {
            if newer(&listening.played, counter) {
                listening.played = Some(Stamped {
                    counter,
                    value: matches!(change.op, Op::MarkPlayed { .. }),
                });
            }
        }
        Op::QueueInsert { index, .. } => {
            if newer(&entry.member, counter) {
                entry.member = Some(Stamped {
                    counter,
                    value: true,
                });
            }
            if newer(&entry.index, counter) {
                entry.index = Some(Stamped {
                    counter,
                    value: index.clone(),
                });
            }
        }
        Op::QueueMove { index, .. } => {
            if newer(&entry.index, counter) {
                entry.index = Some(Stamped {
                    counter,
                    value: index.clone(),
                });
            }
        }
        Op::QueueRemove { .. } => {
            if newer(&entry.member, counter) {
                entry.member = Some(Stamped {
                    counter,
                    value: false,
                });
            }
        }
    }
}

fn newer<T>(current: &Option<Stamped<T>>, counter: u64) -> bool {
    current
        .as_ref()
        .is_none_or(|current| current.counter < counter)
}
