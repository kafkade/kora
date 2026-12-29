//! Played state, progress, seek, stop, finish and start (contracts/library-rules.md
//! § Played state and progress). Positions are milliseconds reported by the
//! caller; nothing here plays audio or reads a clock.

use crate::change::Op;
use crate::model::{EpisodeId, FINISHED_WITHIN_MS};
use crate::store::{EpisodeRecord, LibraryStore};
use crate::{Library, LibraryError, Plan, record};

/// Whether `position_ms` is near the end of an episode `length_ms` long, as
/// reported by the player: the time left is at most the shorter of 30 seconds
/// and 5% of the length. An unknown or zero length is never near the end.
pub fn is_near_end(position_ms: u64, length_ms: Option<u64>) -> bool {
    match length_ms {
        Some(length) if length > 0 => {
            length.saturating_sub(position_ms) <= FINISHED_WITHIN_MS.min(length / 20)
        }
        _ => false,
    }
}

impl<S: LibraryStore> Library<S> {
    /// Mark played, then leave Up Next if queued. Position is unchanged.
    pub fn mark_played(&self, episode: EpisodeId) -> Result<(), LibraryError> {
        self.listen(episode, |record, plan| {
            played(record, plan);
            Ok(())
        })
    }

    /// Mark unplayed, then seek to 0. Up Next is unchanged.
    pub fn mark_unplayed(&self, episode: EpisodeId) -> Result<(), LibraryError> {
        self.listen(episode, |record, plan| {
            unplayed(record, plan);
            Ok(())
        })
    }

    /// Progress reached `position_ms`: the position becomes the larger of the
    /// current one and this.
    pub fn progress(&self, episode: EpisodeId, position_ms: u64) -> Result<(), LibraryError> {
        self.listen(episode, |record, plan| {
            advance(record, plan, position_ms);
            Ok(())
        })
    }

    /// A deliberate seek, in either direction.
    pub fn seek(&self, episode: EpisodeId, position_ms: u64) -> Result<(), LibraryError> {
        self.listen(episode, |record, plan| {
            if record.listening.position_ms() != position_ms {
                plan.op(Op::Seek {
                    episode: record.episode.id,
                    position_ms,
                });
            }
            Ok(())
        })
    }

    /// Playback stopped at `position_ms` of an episode `length_ms` long, as
    /// the player reports it. Near the end, the episode is finished.
    pub fn stop(
        &self,
        episode: EpisodeId,
        position_ms: u64,
        length_ms: Option<u64>,
    ) -> Result<(), LibraryError> {
        self.listen(episode, |record, plan| {
            advance(record, plan, position_ms);
            if is_near_end(position_ms, length_ms) {
                played(record, plan);
            }
            Ok(())
        })
    }

    /// Playback reached the end at `position_ms`: progress, played, and out of
    /// Up Next.
    pub fn finish(&self, episode: EpisodeId, position_ms: u64) -> Result<(), LibraryError> {
        self.listen(episode, |record, plan| {
            advance(record, plan, position_ms);
            played(record, plan);
            Ok(())
        })
    }

    /// Where the player should start. A played episode begins again from 0
    /// and becomes unplayed; any other keeps its position.
    pub fn start(&self, episode: EpisodeId) -> Result<u64, LibraryError> {
        self.listen(episode, |record, plan| {
            if !record.listening.is_played() {
                return Ok(record.listening.position_ms());
            }
            if record.listening.position_ms() != 0 {
                plan.op(Op::Seek {
                    episode: record.episode.id,
                    position_ms: 0,
                });
            }
            plan.op(Op::MarkUnplayed {
                episode: record.episode.id,
            });
            Ok(0)
        })
    }

    fn listen<T>(
        &self,
        episode: EpisodeId,
        plan: impl FnOnce(&EpisodeRecord, &mut Plan) -> Result<T, LibraryError>,
    ) -> Result<T, LibraryError> {
        self.change(|store, planned| plan(&record(store, episode)?, planned))
    }
}

fn advance(record: &EpisodeRecord, plan: &mut Plan, position_ms: u64) {
    if position_ms > record.listening.position_ms() {
        plan.op(Op::Advance {
            episode: record.episode.id,
            position_ms,
        });
    }
}

fn played(record: &EpisodeRecord, plan: &mut Plan) {
    let episode = record.episode.id;
    if !record.listening.is_played() {
        plan.op(Op::MarkPlayed { episode });
    }
    if record.is_queued() {
        plan.op(Op::QueueRemove { episode });
    }
}

fn unplayed(record: &EpisodeRecord, plan: &mut Plan) {
    let episode = record.episode.id;
    if record.listening.is_played() {
        plan.op(Op::MarkUnplayed { episode });
    }
    if record.listening.position_ms() != 0 {
        plan.op(Op::Seek {
            episode,
            position_ms: 0,
        });
    }
}
