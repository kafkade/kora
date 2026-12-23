//! Deterministic merge rules (D2 A, research R5, contracts/merge-rules.md).
//!
//! Every change carries a Lamport clock `(counter, device_id)`, ordered by
//! counter, then device ID bytewise. Wall time is never used (FR-018). Each
//! value is a register updated by the rule table, so applying the same set of
//! changes in any order, any number of times, gives the same state.
//!
//! Deletions are tombstones: an unsubscribe or queue removal register. Once
//! every authorized device has applied a clock (the horizon), or 90 days have
//! passed, [`Replica::compact`] drops tombstones and changes at or below it;
//! a device that hasn't caught up to that point must restore a snapshot
//! (D3 A, research R6).

use std::collections::{BTreeMap, BTreeSet};

pub type DeviceId = [u8; 16];
pub type ShowId = [u8; 16];
pub type EpisodeId = [u8; 16];
pub type ChangeId = [u8; 16];

/// A Lamport clock. The derived order compares `counter`, then `device`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Clock {
    pub counter: u64,
    pub device: DeviceId,
}

/// The enumerated per-show settings (data-model.md `Change.op`
/// `SetShowSetting.field`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, uniffi::Enum)]
pub enum SettingField {
    PlaybackSpeedPercent,
    SkipStartSeconds,
    AutoDownload,
}

/// One edit (data-model.md "Change").
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Op {
    Subscribe {
        show: ShowId,
    },
    Unsubscribe {
        show: ShowId,
    },
    SetShowSetting {
        show: ShowId,
        field: SettingField,
        value: i64,
    },
    Advance {
        episode: EpisodeId,
        position_ms: u64,
    },
    /// An explicit seek, including backward.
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
    /// The listener deleted the cloud data; devices that see this don't
    /// upload their state again without an explicit choice.
    CloudDeleted,
}

/// data-model.md `Change.id`, `Change.clock`, `Change.op`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Change {
    pub id: ChangeId,
    pub clock: Clock,
    pub op: Op,
}

/// The visible merged state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct State {
    pub subscriptions: BTreeSet<ShowId>,
    pub settings: BTreeMap<(ShowId, SettingField), i64>,
    pub progress: BTreeMap<EpisodeId, u64>,
    pub played: BTreeMap<EpisodeId, bool>,
    pub queue: Vec<EpisodeId>,
    pub cloud_deleted: bool,
}

#[derive(Debug, Clone, Default)]
struct Progress {
    seek: Option<(Clock, u64)>,
    /// Advances later than `seek`; older ones can never matter again.
    advances: BTreeMap<Clock, u64>,
}

impl Progress {
    fn apply(&mut self, clock: Clock, position: u64, is_seek: bool) {
        if is_seek {
            if self.seek.is_none_or(|(current, _)| clock > current) {
                self.seek = Some((clock, position));
                self.advances.retain(|advance, _| *advance > clock);
            }
        } else if self.seek.is_none_or(|(seek, _)| clock > seek) {
            self.advances.insert(clock, position);
        }
    }

    fn value(&self) -> u64 {
        let base = self.seek.map_or(0, |(_, position)| position);
        self.advances.values().copied().fold(base, u64::max)
    }
}

/// A last-writer-wins register by Lamport clock.
#[derive(Debug, Clone)]
struct Register<T> {
    clock: Clock,
    value: T,
}

fn write<K: Ord, T>(map: &mut BTreeMap<K, Register<T>>, key: K, clock: Clock, value: T) {
    match map.get(&key) {
        Some(existing) if existing.clock >= clock => {}
        _ => {
            map.insert(key, Register { clock, value });
        }
    }
}

/// The outcome of restoring a snapshot (R6): local changes older than the
/// horizon are dropped, with a visible notice; newer ones are replayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RestoreNotice {
    pub dropped: usize,
    pub replayed: usize,
}

/// One device's copy of the synced library.
#[derive(Debug, Clone)]
pub struct Replica {
    device: DeviceId,
    counter: u64,
    applied: BTreeSet<ChangeId>,
    log: Vec<Change>,
    compacted_through: u64,
    last_full_fetch: u64,
    subscriptions: BTreeMap<ShowId, Register<bool>>,
    settings: BTreeMap<(ShowId, SettingField), Register<i64>>,
    progress: BTreeMap<EpisodeId, Progress>,
    played: BTreeMap<EpisodeId, Register<bool>>,
    queue_member: BTreeMap<EpisodeId, Register<bool>>,
    queue_index: BTreeMap<EpisodeId, Register<String>>,
    cloud_deleted: bool,
    playing: Option<EpisodeId>,
    wall_clock_offset_ms: i64,
}

impl Replica {
    pub fn new(device: DeviceId) -> Self {
        Replica {
            device,
            counter: 0,
            applied: BTreeSet::new(),
            log: Vec::new(),
            compacted_through: 0,
            last_full_fetch: 0,
            subscriptions: BTreeMap::new(),
            settings: BTreeMap::new(),
            progress: BTreeMap::new(),
            played: BTreeMap::new(),
            queue_member: BTreeMap::new(),
            queue_index: BTreeMap::new(),
            cloud_deleted: false,
            playing: None,
            wall_clock_offset_ms: 0,
        }
    }

    pub fn device(&self) -> DeviceId {
        self.device
    }

    /// Makes a local change, ordered after everything this device has seen.
    pub fn make(&mut self, op: Op) -> Change {
        self.counter += 1;
        let change = Change {
            id: crate::random_id().expect("OS random source"),
            clock: Clock {
                counter: self.counter,
                device: self.device,
            },
            op,
        };
        self.apply(&change);
        change
    }

    /// Applies a change. Returns `false` if it was already applied, or is at
    /// or below the compaction point (a stale change from beyond the horizon).
    pub fn apply(&mut self, change: &Change) -> bool {
        if change.clock.counter <= self.compacted_through || !self.applied.insert(change.id) {
            return false;
        }
        self.counter = self.counter.max(change.clock.counter);
        self.log.push(change.clone());
        let clock = change.clock;
        match &change.op {
            Op::Subscribe { show } => write(&mut self.subscriptions, *show, clock, true),
            Op::Unsubscribe { show } => write(&mut self.subscriptions, *show, clock, false),
            Op::SetShowSetting { show, field, value } => {
                write(&mut self.settings, (*show, *field), clock, *value)
            }
            Op::Advance {
                episode,
                position_ms,
            } => self
                .progress
                .entry(*episode)
                .or_default()
                .apply(clock, *position_ms, false),
            Op::Seek {
                episode,
                position_ms,
            } => self
                .progress
                .entry(*episode)
                .or_default()
                .apply(clock, *position_ms, true),
            Op::MarkPlayed { episode } => write(&mut self.played, *episode, clock, true),
            Op::MarkUnplayed { episode } => write(&mut self.played, *episode, clock, false),
            Op::QueueInsert { episode, index } => {
                write(&mut self.queue_member, *episode, clock, true);
                write(&mut self.queue_index, *episode, clock, index.clone());
            }
            Op::QueueMove { episode, index } => {
                write(&mut self.queue_index, *episode, clock, index.clone())
            }
            Op::QueueRemove { episode } => write(&mut self.queue_member, *episode, clock, false),
            Op::CloudDeleted => self.cloud_deleted = true,
        }
        true
    }

    /// Applies a complete fetch of the zone and records how far it reached
    /// (data-model.md `Device.last_applied_clock`).
    pub fn apply_fetch(&mut self, changes: &[Change]) {
        for change in changes {
            self.apply(change);
        }
        let reached = changes.iter().map(|c| c.clock.counter).max().unwrap_or(0);
        self.last_full_fetch = self
            .last_full_fetch
            .max(reached)
            .max(self.compacted_through);
    }

    pub fn last_full_fetch(&self) -> u64 {
        self.last_full_fetch
    }

    /// The changes this replica holds, for delivery to others.
    pub fn log(&self) -> Vec<Change> {
        self.log.clone()
    }

    pub fn clock_of(&self, change: &Change) -> Clock {
        change.clock
    }

    pub fn latest_seek_clock(&self, episode: EpisodeId) -> Option<Clock> {
        self.progress.get(&episode)?.seek.map(|(clock, _)| clock)
    }

    pub fn state(&self) -> State {
        let mut queue: Vec<(&String, EpisodeId)> = self
            .queue_member
            .iter()
            .filter(|(_, member)| member.value)
            .filter_map(|(episode, _)| {
                self.queue_index
                    .get(episode)
                    .map(|index| (&index.value, *episode))
            })
            .collect();
        queue.sort();
        State {
            subscriptions: self
                .subscriptions
                .iter()
                .filter(|(_, r)| r.value)
                .map(|(show, _)| *show)
                .collect(),
            settings: self
                .settings
                .iter()
                .map(|(key, r)| (*key, r.value))
                .collect(),
            progress: self
                .progress
                .iter()
                .map(|(episode, p)| (*episode, p.value()))
                .collect(),
            played: self
                .played
                .iter()
                .map(|(episode, r)| (*episode, r.value))
                .collect(),
            queue: queue.into_iter().map(|(_, episode)| episode).collect(),
            cloud_deleted: self.cloud_deleted,
        }
    }

    /// Starts playback locally. Only the listener does this; no synced change
    /// ever calls it (FR-017).
    pub fn play(&mut self, episode: EpisodeId) {
        self.playing = Some(episode);
    }

    pub fn is_playing(&self) -> bool {
        self.playing.is_some()
    }

    /// The device's wall clock is skewed by this much. Merging never reads it.
    pub fn set_wall_clock_offset_ms(&mut self, offset: i64) {
        self.wall_clock_offset_ms = offset;
    }

    pub fn wall_clock_offset_ms(&self) -> i64 {
        self.wall_clock_offset_ms
    }

    /// Whether this device may upload its state; false after a cloud deletion
    /// until the listener explicitly chooses to (deletion matrix).
    pub fn may_upload(&self, explicit_choice: bool) -> bool {
        !self.cloud_deleted || explicit_choice
    }

    /// Drops tombstones and changes at or below `through` (R6).
    pub fn compact(&mut self, through: u64) {
        if through <= self.compacted_through {
            return;
        }
        let keep = |register: &Register<bool>| register.value || register.clock.counter > through;
        self.subscriptions.retain(|_, r| keep(r));
        self.queue_member.retain(|_, r| keep(r));
        let members = &self.queue_member;
        self.queue_index
            .retain(|episode, _| members.contains_key(episode));
        let dropped: BTreeSet<ChangeId> = self
            .log
            .iter()
            .filter(|c| c.clock.counter <= through)
            .map(|c| c.id)
            .collect();
        self.log.retain(|c| c.clock.counter > through);
        self.applied.retain(|id| !dropped.contains(id));
        self.compacted_through = through;
        self.last_full_fetch = self.last_full_fetch.max(through);
    }

    pub fn compacted_through(&self) -> u64 {
        self.compacted_through
    }

    /// Whether this device missed changes that others have compacted away.
    pub fn needs_snapshot(&self, compacted_through: u64) -> bool {
        self.last_full_fetch < compacted_through
    }

    /// Replaces this replica with `snapshot` (another device's compacted
    /// replica), then replays this device's own changes newer than the
    /// snapshot's horizon.
    pub fn restore(&mut self, snapshot: &Replica) -> RestoreNotice {
        let pending: Vec<Change> = self
            .log
            .iter()
            .filter(|c| c.clock.device == self.device && !snapshot.applied.contains(&c.id))
            .cloned()
            .collect();
        let device = self.device;
        let counter = self.counter;
        let playing = self.playing;
        let offset = self.wall_clock_offset_ms;
        *self = snapshot.clone();
        self.device = device;
        self.counter = self.counter.max(counter);
        self.playing = playing;
        self.wall_clock_offset_ms = offset;
        let mut notice = RestoreNotice {
            dropped: 0,
            replayed: 0,
        };
        for change in pending {
            if self.apply(&change) {
                notice.replayed += 1;
            } else {
                notice.dropped += 1;
            }
        }
        notice
    }

    /// The snapshot record's content (kind 2): the visible state and horizon.
    pub fn encode_snapshot(&self) -> Vec<u8> {
        let state = self.state();
        let mut out = Vec::new();
        out.extend_from_slice(&self.compacted_through.to_be_bytes());
        out.extend_from_slice(&(state.subscriptions.len() as u32).to_be_bytes());
        for show in &state.subscriptions {
            out.extend_from_slice(show);
        }
        out.extend_from_slice(&(state.settings.len() as u32).to_be_bytes());
        for ((show, field), value) in &state.settings {
            out.extend_from_slice(show);
            out.push(*field as u8);
            out.extend_from_slice(&value.to_be_bytes());
        }
        out.extend_from_slice(&(state.progress.len() as u32).to_be_bytes());
        for (episode, position) in &state.progress {
            out.extend_from_slice(episode);
            out.extend_from_slice(&position.to_be_bytes());
            out.push(u8::from(
                state.played.get(episode).copied().unwrap_or(false),
            ));
        }
        out.extend_from_slice(&(state.queue.len() as u32).to_be_bytes());
        for episode in &state.queue {
            out.extend_from_slice(episode);
            encode_text(&mut out, &self.queue_index[episode].value);
        }
        out.push(u8::from(state.cloud_deleted));
        out
    }
}

/// A change batch or tombstone batch record's content (kinds 1 and 5).
pub fn encode_changes(changes: &[Change]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&(changes.len() as u32).to_be_bytes());
    for change in changes {
        out.extend_from_slice(&change.id);
        out.extend_from_slice(&change.clock.counter.to_be_bytes());
        out.extend_from_slice(&change.clock.device);
        match &change.op {
            Op::Subscribe { show } => tagged(&mut out, 1, show),
            Op::Unsubscribe { show } => tagged(&mut out, 2, show),
            Op::SetShowSetting { show, field, value } => {
                tagged(&mut out, 3, show);
                out.push(*field as u8);
                out.extend_from_slice(&value.to_be_bytes());
            }
            Op::Advance {
                episode,
                position_ms,
            } => {
                tagged(&mut out, 4, episode);
                out.extend_from_slice(&position_ms.to_be_bytes());
            }
            Op::Seek {
                episode,
                position_ms,
            } => {
                tagged(&mut out, 5, episode);
                out.extend_from_slice(&position_ms.to_be_bytes());
            }
            Op::MarkPlayed { episode } => tagged(&mut out, 6, episode),
            Op::MarkUnplayed { episode } => tagged(&mut out, 7, episode),
            Op::QueueInsert { episode, index } => {
                tagged(&mut out, 8, episode);
                encode_text(&mut out, index);
            }
            Op::QueueMove { episode, index } => {
                tagged(&mut out, 9, episode);
                encode_text(&mut out, index);
            }
            Op::QueueRemove { episode } => tagged(&mut out, 10, episode),
            Op::CloudDeleted => out.push(11),
        }
    }
    out
}

fn tagged(out: &mut Vec<u8>, tag: u8, id: &[u8; 16]) {
    out.push(tag);
    out.extend_from_slice(id);
}

fn encode_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u16).to_be_bytes());
    out.extend_from_slice(text.as_bytes());
}

/// A fractional index strictly between `low` and `high` (either may be open),
/// over the letters `a` to `z`. Indexes never end in `a`, so there is always
/// room below any of them.
///
/// # Panics
///
/// If `low >= high`, or either ends in `a`; callers only pass indexes this
/// function produced, in order.
pub fn between(low: Option<&str>, high: Option<&str>) -> String {
    let digit = |text: &[u8], i: usize| text.get(i).map_or(0, |c| u32::from(c - b'a') + 1);
    let low = low.unwrap_or("").as_bytes();
    let mut high_open = high.is_none();
    let high = high.unwrap_or("").as_bytes();
    let mut low_open = false;
    let mut out = String::new();
    let letter = |d: u32| char::from(b'a' + (d - 1) as u8);
    for i in 0.. {
        let l = if low_open { 0 } else { digit(low, i) };
        let h = if high_open { 27 } else { digit(high, i) };
        if h > l + 1 {
            let mid = (l + h) / 2;
            out.push(letter(mid));
            if mid > 1 {
                return out;
            }
            // Ending in `a` would leave no room below; anything after `a` here
            // is already between the bounds.
            low_open = true;
            high_open = true;
            continue;
        }
        // No room at this position: follow the low bound, or the high one
        // when the low bound has ended and the high digit is `a`.
        let d = if l > 0 { l } else { h };
        assert!(d > 0, "no fractional index fits between these bounds");
        out.push(letter(d));
        low_open |= d > l;
        high_open |= h > d;
    }
    unreachable!("the loop returns")
}
