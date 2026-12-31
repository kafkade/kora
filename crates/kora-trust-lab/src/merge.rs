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
//!
//! Joins (spec 007, ADR-019): when two identities are found to be one show or
//! one episode, a `Join` change records it. Joins form a grow-only set; an
//! identity resolves to the lowest identity it is joined with, every change is
//! applied to its identity's survivor, and on a join the absorbed identity's
//! registers merge into the survivor's by the same rules, so the result is the
//! same as if the two had always been one.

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

/// What a `Join` joins (spec 007 data-model.md `Join.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum JoinKind {
    Show,
    Episode,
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
    /// Two identities are one show or one episode (spec 007 data-model.md
    /// `Join.kind`, `Join.a`, `Join.b`); order doesn't matter.
    Join {
        kind: JoinKind,
        a: [u8; 16],
        b: [u8; 16],
    },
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
    /// Combines two identities' progress as if every change had been made to
    /// one: the later explicit seek, and the advances after it.
    fn merge(&mut self, other: Progress) {
        if let Some((clock, position)) = other.seek {
            self.apply(clock, position, true);
        }
        for (clock, position) in other.advances {
            self.apply(clock, position, false);
        }
    }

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

/// Moves `from`'s register to `to`, keeping the later of the two.
fn merge<K: Ord, T>(map: &mut BTreeMap<K, Register<T>>, from: K, to: K) {
    if let Some(register) = map.remove(&from) {
        write(map, to, register.clock, register.value);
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
    /// Every replaced show and its survivor (spec 007 data-model.md
    /// `Resolution.replaced`, `Resolution.survivor`); kept for the life of the
    /// replica and carried in snapshots.
    joined_shows: BTreeMap<ShowId, ShowId>,
    /// The same for episodes.
    joined_episodes: BTreeMap<EpisodeId, EpisodeId>,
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
            joined_shows: BTreeMap::new(),
            joined_episodes: BTreeMap::new(),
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
        match self.resolved(&change.op) {
            Op::Subscribe { show } => write(&mut self.subscriptions, show, clock, true),
            Op::Unsubscribe { show } => write(&mut self.subscriptions, show, clock, false),
            Op::SetShowSetting { show, field, value } => {
                write(&mut self.settings, (show, field), clock, value)
            }
            Op::Advance {
                episode,
                position_ms,
            } => self
                .progress
                .entry(episode)
                .or_default()
                .apply(clock, position_ms, false),
            Op::Seek {
                episode,
                position_ms,
            } => self
                .progress
                .entry(episode)
                .or_default()
                .apply(clock, position_ms, true),
            Op::MarkPlayed { episode } => write(&mut self.played, episode, clock, true),
            Op::MarkUnplayed { episode } => write(&mut self.played, episode, clock, false),
            Op::QueueInsert { episode, index } => {
                write(&mut self.queue_member, episode, clock, true);
                write(&mut self.queue_index, episode, clock, index);
            }
            Op::QueueMove { episode, index } => write(&mut self.queue_index, episode, clock, index),
            Op::QueueRemove { episode } => write(&mut self.queue_member, episode, clock, false),
            Op::CloudDeleted => self.cloud_deleted = true,
            Op::Join { kind, a, b } => self.join(kind, a, b),
        }
        true
    }

    /// `op` with every show and episode replaced by its survivor. A `Join`
    /// resolves its own identities when applied.
    fn resolved(&self, op: &Op) -> Op {
        let show = |id: &ShowId| self.survivor(JoinKind::Show, *id);
        let episode = |id: &EpisodeId| self.survivor(JoinKind::Episode, *id);
        match op {
            Op::Subscribe { show: id } => Op::Subscribe { show: show(id) },
            Op::Unsubscribe { show: id } => Op::Unsubscribe { show: show(id) },
            Op::SetShowSetting {
                show: id,
                field,
                value,
            } => Op::SetShowSetting {
                show: show(id),
                field: *field,
                value: *value,
            },
            Op::Advance {
                episode: id,
                position_ms,
            } => Op::Advance {
                episode: episode(id),
                position_ms: *position_ms,
            },
            Op::Seek {
                episode: id,
                position_ms,
            } => Op::Seek {
                episode: episode(id),
                position_ms: *position_ms,
            },
            Op::MarkPlayed { episode: id } => Op::MarkPlayed {
                episode: episode(id),
            },
            Op::MarkUnplayed { episode: id } => Op::MarkUnplayed {
                episode: episode(id),
            },
            Op::QueueInsert { episode: id, index } => Op::QueueInsert {
                episode: episode(id),
                index: index.clone(),
            },
            Op::QueueMove { episode: id, index } => Op::QueueMove {
                episode: episode(id),
                index: index.clone(),
            },
            Op::QueueRemove { episode: id } => Op::QueueRemove {
                episode: episode(id),
            },
            Op::CloudDeleted | Op::Join { .. } => op.clone(),
        }
    }

    /// The identity `id` resolves to: the lowest identity it is joined with
    /// (spec 007 data-model.md `Resolution.survivor`), or itself.
    pub fn survivor(&self, kind: JoinKind, id: [u8; 16]) -> [u8; 16] {
        let joined = match kind {
            JoinKind::Show => &self.joined_shows,
            JoinKind::Episode => &self.joined_episodes,
        };
        joined.get(&id).copied().unwrap_or(id)
    }

    /// Every replaced identity and its survivor.
    pub fn joins(&self) -> Vec<(JoinKind, [u8; 16], [u8; 16])> {
        let shows = self
            .joined_shows
            .iter()
            .map(|(replaced, survivor)| (JoinKind::Show, *replaced, *survivor));
        let episodes = self
            .joined_episodes
            .iter()
            .map(|(replaced, survivor)| (JoinKind::Episode, *replaced, *survivor));
        shows.chain(episodes).collect()
    }

    /// Joins two identities: the higher of their survivors is replaced by the
    /// lower, and its registers merge into the survivor's.
    fn join(&mut self, kind: JoinKind, a: [u8; 16], b: [u8; 16]) {
        let (a, b) = (self.survivor(kind, a), self.survivor(kind, b));
        if a == b {
            return;
        }
        let (survivor, replaced) = (a.min(b), a.max(b));
        let joined = match kind {
            JoinKind::Show => &mut self.joined_shows,
            JoinKind::Episode => &mut self.joined_episodes,
        };
        // Every lookup stays one step.
        for target in joined.values_mut() {
            if *target == replaced {
                *target = survivor;
            }
        }
        joined.insert(replaced, survivor);
        match kind {
            JoinKind::Show => {
                merge(&mut self.subscriptions, replaced, survivor);
                let fields: Vec<SettingField> = self
                    .settings
                    .range((replaced, SettingField::PlaybackSpeedPercent)..)
                    .take_while(|((show, _), _)| *show == replaced)
                    .map(|((_, field), _)| *field)
                    .collect();
                for field in fields {
                    merge(&mut self.settings, (replaced, field), (survivor, field));
                }
            }
            JoinKind::Episode => {
                if let Some(progress) = self.progress.remove(&replaced) {
                    self.progress.entry(survivor).or_default().merge(progress);
                }
                merge(&mut self.played, replaced, survivor);
                merge(&mut self.queue_member, replaced, survivor);
                merge(&mut self.queue_index, replaced, survivor);
                if self.playing == Some(replaced) {
                    self.playing = Some(survivor);
                }
            }
        }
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
        let episode = self.survivor(JoinKind::Episode, episode);
        self.progress.get(&episode)?.seek.map(|(clock, _)| clock)
    }

    /// Each queued episode's fractional index, for checks that compare queues
    /// whose identities differ.
    pub fn queue_positions(&self) -> BTreeMap<EpisodeId, String> {
        self.queue_member
            .iter()
            .filter(|(_, member)| member.value)
            .filter_map(|(episode, _)| {
                self.queue_index
                    .get(episode)
                    .map(|index| (*episode, index.value.clone()))
            })
            .collect()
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
        // Replaced identities travel with the snapshot (spec 007 research R6).
        let joins = self.joins();
        out.extend_from_slice(&(joins.len() as u32).to_be_bytes());
        for (kind, replaced, survivor) in joins {
            out.push(kind as u8);
            out.extend_from_slice(&replaced);
            out.extend_from_slice(&survivor);
        }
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
            Op::Join { kind, a, b } => {
                out.push(12);
                out.push(*kind as u8);
                out.extend_from_slice(a);
                out.extend_from_slice(b);
            }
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

#[cfg(test)]
mod tests {
    //! Joins (spec 007 contracts/simulator.md P5, P6; FR-005, FR-010).

    use super::*;

    const A: [u8; 16] = [0x30; 16];
    const B: [u8; 16] = [0x10; 16];
    const C: [u8; 16] = [0x20; 16];
    const D: [u8; 16] = [0x40; 16];

    fn join(kind: JoinKind, a: [u8; 16], b: [u8; 16]) -> Op {
        Op::Join { kind, a, b }
    }

    fn permutations(items: &[Op]) -> Vec<Vec<Op>> {
        if items.len() <= 1 {
            return vec![items.to_vec()];
        }
        let mut out = Vec::new();
        for i in 0..items.len() {
            let mut rest = items.to_vec();
            let first = rest.remove(i);
            for mut tail in permutations(&rest) {
                tail.insert(0, first.clone());
                out.push(tail);
            }
        }
        out
    }

    #[test]
    fn survivor_is_the_lowest_in_every_order() {
        let joins = [
            join(JoinKind::Episode, A, C),
            join(JoinKind::Episode, C, B),
            join(JoinKind::Episode, D, A),
        ];
        for order in permutations(&joins) {
            let mut replica = Replica::new([1; 16]);
            for op in order {
                replica.make(op);
            }
            for id in [A, B, C, D] {
                assert_eq!(replica.survivor(JoinKind::Episode, id), B);
            }
            // Shows and episodes are separate.
            assert_eq!(replica.survivor(JoinKind::Show, A), A);
        }
    }

    #[test]
    fn a_join_already_made_changes_nothing() {
        let mut replica = Replica::new([1; 16]);
        replica.make(join(JoinKind::Show, A, B));
        replica.make(Op::Subscribe { show: A });
        let before = (replica.state(), replica.joins());
        replica.make(join(JoinKind::Show, B, A));
        replica.make(join(JoinKind::Show, A, A));
        assert_eq!((replica.state(), replica.joins()), before);
    }

    #[test]
    fn joins_only_grow() {
        let mut replica = Replica::new([1; 16]);
        replica.make(join(JoinKind::Episode, A, B));
        replica.make(Op::Advance {
            episode: A,
            position_ms: 10,
        });
        let through = replica.log().last().unwrap().clock.counter;
        replica.compact(through);
        assert_eq!(replica.survivor(JoinKind::Episode, A), B);
        let mut restored = Replica::new([2; 16]);
        restored.restore(&replica);
        assert_eq!(restored.survivor(JoinKind::Episode, A), B);
        assert_eq!(restored.joins(), replica.joins());
    }

    /// Every combination rule, with changes on both identities before and
    /// after the join, applied in every order: the result is the same as
    /// replaying the changes with every identity already resolved (P5).
    #[test]
    fn merging_on_a_join_equals_replay_under_the_resolution() {
        let mut source = Replica::new([9; 16]);
        let changes: Vec<Change> = [
            Op::Subscribe { show: A },
            Op::Unsubscribe { show: B },
            Op::SetShowSetting {
                show: B,
                field: SettingField::SkipStartSeconds,
                value: 30,
            },
            Op::SetShowSetting {
                show: A,
                field: SettingField::SkipStartSeconds,
                value: 15,
            },
            Op::Advance {
                episode: C,
                position_ms: 50,
            },
            Op::Seek {
                episode: D,
                position_ms: 20,
            },
            Op::Advance {
                episode: D,
                position_ms: 40,
            },
            Op::MarkPlayed { episode: D },
            Op::MarkUnplayed { episode: C },
            Op::QueueInsert {
                episode: C,
                index: "m".into(),
            },
            Op::QueueMove {
                episode: D,
                index: "q".into(),
            },
            join(JoinKind::Show, A, B),
            join(JoinKind::Episode, C, D),
        ]
        .into_iter()
        .map(|op| source.make(op))
        .collect();

        // Resolved: every identity replaced by its survivor, no joins.
        let resolve = |id: [u8; 16]| {
            if id == A {
                B
            } else if id == D {
                C
            } else {
                id
            }
        };
        let mut resolved = Replica::new([8; 16]);
        for change in &changes {
            let op = match &change.op {
                Op::Join { .. } => continue,
                Op::Subscribe { show } => Op::Subscribe {
                    show: resolve(*show),
                },
                Op::Unsubscribe { show } => Op::Unsubscribe {
                    show: resolve(*show),
                },
                Op::SetShowSetting { show, field, value } => Op::SetShowSetting {
                    show: resolve(*show),
                    field: *field,
                    value: *value,
                },
                Op::Advance {
                    episode,
                    position_ms,
                } => Op::Advance {
                    episode: resolve(*episode),
                    position_ms: *position_ms,
                },
                Op::Seek {
                    episode,
                    position_ms,
                } => Op::Seek {
                    episode: resolve(*episode),
                    position_ms: *position_ms,
                },
                Op::MarkPlayed { episode } => Op::MarkPlayed {
                    episode: resolve(*episode),
                },
                Op::MarkUnplayed { episode } => Op::MarkUnplayed {
                    episode: resolve(*episode),
                },
                Op::QueueInsert { episode, index } => Op::QueueInsert {
                    episode: resolve(*episode),
                    index: index.clone(),
                },
                Op::QueueMove { episode, index } => Op::QueueMove {
                    episode: resolve(*episode),
                    index: index.clone(),
                },
                Op::QueueRemove { episode } => Op::QueueRemove {
                    episode: resolve(*episode),
                },
                Op::CloudDeleted => Op::CloudDeleted,
            };
            resolved.apply(&Change {
                id: change.id,
                clock: change.clock,
                op,
            });
        }
        let expected = resolved.state();
        assert_eq!(source.state(), expected);

        // Joins first, last, and in the middle: 13 rotations of the log.
        for start in 0..changes.len() {
            let mut replica = Replica::new([7; 16]);
            for change in changes[start..].iter().chain(&changes[..start]) {
                replica.apply(change);
            }
            assert_eq!(replica.state(), expected, "rotation {start}");
        }
    }
}
