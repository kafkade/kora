//! Seeded merge simulator (SC-004, contracts/merge-rules.md "Properties").
//!
//! `KORA_MERGE_SEEDS` sets the number of runs (default 10,000);
//! `KORA_MERGE_SEED` replays one seed. A failure names its seed.

use std::collections::{BTreeMap, BTreeSet};

use kora_feed::address::FeedAddress;
use kora_feed::identity::{EpisodeId as FeedEpisodeId, EpisodeKeys, KnownEpisode, match_known};
use kora_trust_lab::SecretKey;
use kora_trust_lab::envelope::{self, Kind};
use kora_trust_lab::merge::{
    Change, Clock, JoinKind, Op, Replica, SettingField, State, encode_changes,
};

/// SplitMix64: small, deterministic and dependency-free.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }

    fn chance(&mut self, percent: u64) -> bool {
        self.below(100) < percent
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            items.swap(i, self.below(i as u64 + 1) as usize);
        }
    }
}

const SHOWS: [[u8; 16]; 2] = [[0x10; 16], [0x11; 16]];
const EPISODES: [[u8; 16]; 3] = [[0x20; 16], [0x21; 16], [0x22; 16]];

fn index(rng: &mut Rng) -> String {
    // Letters b to z, so no index ends in `a` (merge::between's rule).
    (0..=rng.below(2))
        .map(|_| char::from(b'b' + rng.below(25) as u8))
        .collect()
}

fn random_op(rng: &mut Rng) -> Op {
    let show = SHOWS[rng.below(2) as usize];
    let episode = EPISODES[rng.below(3) as usize];
    let position_ms = rng.below(3_600) * 1_000;
    match rng.below(10) {
        0 => Op::Subscribe { show },
        1 => Op::Unsubscribe { show },
        2 => Op::SetShowSetting {
            show,
            field: [
                SettingField::PlaybackSpeedPercent,
                SettingField::SkipStartSeconds,
            ][rng.below(2) as usize],
            value: rng.below(200) as i64,
        },
        3 => Op::Advance {
            episode,
            position_ms,
        },
        4 => Op::Seek {
            episode,
            position_ms,
        },
        5 => {
            if rng.chance(50) {
                Op::MarkPlayed { episode }
            } else {
                Op::MarkUnplayed { episode }
            }
        }
        6 => Op::QueueInsert {
            episode,
            index: index(rng),
        },
        7 => Op::QueueMove {
            episode,
            index: index(rng),
        },
        8 => Op::QueueRemove { episode },
        _ => Op::Advance {
            episode,
            position_ms,
        },
    }
}

/// The rule table applied directly to a full change set, in clock order. It
/// shares no code with `Replica`.
fn reference(changes: &[Change]) -> State {
    let mut unique: BTreeMap<Clock, &Change> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for change in changes {
        if seen.insert(change.id) {
            unique.insert(change.clock, change);
        }
    }
    let mut state = State::default();
    let mut subscribed = BTreeMap::new();
    let mut seeks: BTreeMap<[u8; 16], (Clock, u64)> = BTreeMap::new();
    let mut advances: BTreeMap<[u8; 16], Vec<(Clock, u64)>> = BTreeMap::new();
    let mut member = BTreeMap::new();
    let mut position: BTreeMap<[u8; 16], String> = BTreeMap::new();
    for (clock, change) in unique {
        match &change.op {
            Op::Subscribe { show } => {
                subscribed.insert(*show, true);
            }
            Op::Unsubscribe { show } => {
                subscribed.insert(*show, false);
            }
            Op::SetShowSetting { show, field, value } => {
                state.settings.insert((*show, *field), *value);
            }
            Op::Advance {
                episode,
                position_ms,
            } => advances
                .entry(*episode)
                .or_default()
                .push((clock, *position_ms)),
            Op::Seek {
                episode,
                position_ms,
            } => {
                seeks.insert(*episode, (clock, *position_ms));
            }
            Op::MarkPlayed { episode } => {
                state.played.insert(*episode, true);
            }
            Op::MarkUnplayed { episode } => {
                state.played.insert(*episode, false);
            }
            Op::QueueInsert { episode, index } => {
                member.insert(*episode, true);
                position.insert(*episode, index.clone());
            }
            Op::QueueMove { episode, index } => {
                position.insert(*episode, index.clone());
            }
            Op::QueueRemove { episode } => {
                member.insert(*episode, false);
            }
            Op::CloudDeleted => state.cloud_deleted = true,
            // Identities are resolved before changes reach this table.
            Op::Join { .. } => {}
        }
    }
    state.subscriptions = subscribed
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(show, _)| show)
        .collect();
    let episodes: BTreeSet<_> = seeks.keys().chain(advances.keys()).copied().collect();
    for episode in episodes {
        let seek = seeks.get(&episode);
        let later = advances
            .get(&episode)
            .into_iter()
            .flatten()
            .filter(|(clock, _)| seek.is_none_or(|(s, _)| clock > s));
        let value = later
            .map(|(_, p)| *p)
            .fold(seek.map_or(0, |(_, p)| *p), u64::max);
        state.progress.insert(episode, value);
    }
    let mut queue: Vec<(String, [u8; 16])> = member
        .into_iter()
        .filter(|(_, on)| *on)
        .map(|(episode, _)| (position[&episode].clone(), episode))
        .collect();
    queue.sort();
    state.queue = queue.into_iter().map(|(_, episode)| episode).collect();
    state
}

/// One seeded history: devices editing with partial, offline syncs, then a
/// final exchange in shuffled order with duplicates.
fn run(seed: u64) {
    let mut rng = Rng(seed);
    let count = 2 + rng.below(2) as usize;
    let mut replicas: Vec<Replica> = (0..count)
        .map(|i| Replica::new([i as u8 + 1; 16]))
        .collect();
    for _ in 0..(10 + rng.below(30)) {
        let device = rng.below(count as u64) as usize;
        if rng.chance(65) {
            replicas[device].make(random_op(&mut rng));
        } else {
            // A partial sync from one other device: a random subset of its
            // changes, as an offline device would get.
            let from = rng.below(count as u64) as usize;
            let mut changes = replicas[from].log();
            rng.shuffle(&mut changes);
            changes.truncate(rng.below(changes.len() as u64 + 1) as usize);
            for change in &changes {
                replicas[device].apply(change);
            }
        }
    }
    let all: Vec<Change> = {
        let mut ids = BTreeSet::new();
        replicas
            .iter()
            .flat_map(Replica::log)
            .filter(|c| ids.insert(c.id))
            .collect()
    };
    for replica in &mut replicas {
        let mut delivery = all.clone();
        let duplicates: Vec<Change> = delivery
            .iter()
            .filter(|_| rng.chance(20))
            .cloned()
            .collect();
        delivery.extend(duplicates);
        rng.shuffle(&mut delivery);
        for change in &delivery {
            replica.apply(change);
        }
    }
    let expected = reference(&all);
    for (i, replica) in replicas.iter().enumerate() {
        assert_eq!(
            replica.state(),
            expected,
            "seed {seed}: device {i} differs from the rule table"
        );
    }
    // Order independence: fresh replicas applying other permutations.
    for _ in 0..2 {
        let mut order = all.clone();
        rng.shuffle(&mut order);
        let mut fresh = Replica::new([0xEE; 16]);
        for change in &order {
            fresh.apply(change);
        }
        assert_eq!(
            fresh.state(),
            expected,
            "seed {seed}: delivery order changed the result"
        );
    }
    // Idempotence: everything again changes nothing.
    let before = replicas[0].state();
    for change in &all {
        assert!(
            !replicas[0].apply(change),
            "seed {seed}: a duplicate was applied"
        );
    }
    assert_eq!(
        replicas[0].state(),
        before,
        "seed {seed}: duplicates changed the state"
    );
}

#[test]
fn merge_simulator() {
    if let Ok(seed) = std::env::var("KORA_MERGE_SEED") {
        run(seed.parse().expect("KORA_MERGE_SEED is a number"));
        return;
    }
    let runs: u64 = std::env::var("KORA_MERGE_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    assert!(
        runs >= 10_000 || std::env::var("KORA_MERGE_SEEDS").is_ok(),
        "SC-004 needs at least 10,000 runs"
    );
    for seed in 0..runs {
        run(seed);
    }
    println!("merge_simulator: {runs} seeded runs, 0 failures");
}

#[test]
fn merge_horizon_snapshot() {
    let show = SHOWS[0];
    let episode = EPISODES[0];
    let (mut a, mut b, mut c) = (
        Replica::new([1; 16]),
        Replica::new([2; 16]),
        Replica::new([3; 16]),
    );
    a.make(Op::Subscribe { show });
    a.make(Op::QueueInsert {
        episode,
        index: "m".into(),
    });
    let early = a.log();
    b.apply_fetch(&early);
    c.apply_fetch(&early);
    // Within the horizon: every device applied the unsubscribe and removal,
    // so all compact through the horizon and an old Subscribe can't revive.
    let old_subscribe = early[0].clone();
    a.make(Op::Unsubscribe { show });
    a.make(Op::QueueRemove { episode });
    let all = a.log();
    // Every device acknowledges after a full fetch of the zone, its own
    // changes included.
    for replica in [&mut a, &mut b, &mut c] {
        replica.apply_fetch(&all);
    }
    let horizon = [&a, &b, &c]
        .iter()
        .map(|r| r.last_full_fetch())
        .min()
        .unwrap();
    assert!(horizon >= 4);
    for replica in [&mut a, &mut b, &mut c] {
        replica.compact(horizon);
        assert!(
            !replica.apply(&old_subscribe),
            "a compacted change was applied again"
        );
        assert!(replica.state().subscriptions.is_empty());
        assert!(replica.state().queue.is_empty());
    }
    b.make(Op::Advance {
        episode,
        position_ms: 5_000,
    });
    for change in b.log() {
        a.apply(&change);
        c.apply(&change);
    }
    assert_eq!(a.state(), c.state());

    // Beyond the horizon: C goes offline and edits; A and B carry on and,
    // after 90 days, compact past what C has fetched.
    let early_offline = c.make(Op::MarkPlayed { episode });
    for _ in 0..5 {
        a.make(Op::Advance {
            episode,
            position_ms: 9_000,
        });
    }
    a.make(Op::Subscribe { show: SHOWS[1] });
    a.make(Op::Unsubscribe { show: SHOWS[1] });
    for change in a.log() {
        b.apply(&change);
    }
    let forced = a
        .log()
        .iter()
        .map(|change| change.clock.counter)
        .max()
        .unwrap();
    a.compact(forced);
    b.compact(forced);
    assert!(
        c.needs_snapshot(a.compacted_through()),
        "fetch {} compacted {}",
        c.last_full_fetch(),
        a.compacted_through()
    );
    // C's later offline edits have counters above the horizon.
    while c.log().last().unwrap().clock.counter <= forced {
        c.make(Op::Seek {
            episode,
            position_ms: 1_000,
        });
    }
    let notice = c.restore(&a);
    assert!(notice.dropped >= 1, "{notice:?}");
    assert!(notice.replayed >= 1, "{notice:?}");
    assert!(!c.apply(&early_offline));
    for change in c.log() {
        a.apply(&change);
        b.apply(&change);
    }
    assert_eq!(a.state(), c.state());
    assert_eq!(b.state(), c.state());
    assert_eq!(c.state().progress[&episode], 1_000);
}

#[test]
fn merge_record_sizes() {
    // A synthetic library: 200 shows and 5,000 episodes (R6).
    let mut replica = Replica::new([9; 16]);
    let id = |prefix: u8, n: u32| {
        let mut bytes = [prefix; 16];
        bytes[12..].copy_from_slice(&n.to_be_bytes());
        bytes
    };
    for show in 0..200 {
        replica.make(Op::Subscribe { show: id(1, show) });
    }
    for episode in 0..5_000 {
        replica.make(Op::Advance {
            episode: id(2, episode),
            position_ms: 60_000,
        });
        if episode % 3 == 0 {
            replica.make(Op::MarkPlayed {
                episode: id(2, episode),
            });
        }
    }
    for episode in 0..50 {
        replica.make(Op::QueueInsert {
            episode: id(2, episode),
            index: format!("m{episode:03}"),
        });
    }
    let tombstones: Vec<Change> = (0..100)
        .map(|show| replica.make(Op::Unsubscribe { show: id(1, show) }))
        .collect();
    let key = SecretKey::from_bytes([3; 32]);
    let record = "6F9619FF-8B86-D011-B42D-00C04FC964FF";
    let bucket = |content: &[u8], kind| {
        let payload = envelope::seal(&key, 1, record, kind, content).unwrap();
        (content.len(), payload.len())
    };
    let one_change = bucket(&encode_changes(&tombstones[..1]), Kind::TombstoneBatch);
    let hundred = bucket(&encode_changes(&tombstones), Kind::TombstoneBatch);
    let snapshot = bucket(&replica.encode_snapshot(), Kind::Snapshot);
    println!(
        "merge_record_sizes: 1 tombstone {} bytes -> payload {} bytes",
        one_change.0, one_change.1
    );
    println!(
        "merge_record_sizes: 100 tombstones {} bytes -> payload {} bytes",
        hundred.0, hundred.1
    );
    println!(
        "merge_record_sizes: snapshot (200 shows, 5,000 episodes) {} bytes -> payload {} bytes",
        snapshot.0, snapshot.1
    );
    assert!(snapshot.1 <= envelope::HEADER_LEN + envelope::MAX_BUCKET + envelope::TAG_LEN);
}

// Joins across devices (spec 007, ADR-019; contracts/simulator.md).
//
// Each history has a hidden catalogue of shows and episodes. Devices find shows
// on their own, allocating fresh random identities; a refresh finds every
// episode published so far and allocates for the ones this device hasn't found
// itself (spec 004's one-device guarantee). Records of what each device found
// travel with sync. After each find and each delivery, a device recognizes
// matches (contracts/joining.md) and records them as `Join` changes. The oracle
// knows which catalogue entry every identity stands for.

type Id = [u8; 16];

/// A catalogue show: the addresses it can be found through, and its
/// published identifier.
#[derive(Clone)]
struct CatalogueShow {
    addresses: Vec<String>,
    guid: Option<String>,
    episodes: Vec<CatalogueEpisode>,
}

#[derive(Clone)]
struct CatalogueEpisode {
    keys: EpisodeKeys,
    /// The step it appears in the feed.
    published: u32,
}

/// What a device found (data-model.md § Shared records).
#[derive(Clone)]
enum Record {
    /// `Show.identity`, one of `Show.addresses` (as found, with its
    /// equivalence key) and `Show.podcast_guid`.
    Show {
        id: Id,
        equivalence: String,
        guid: Option<String>,
    },
    /// `Episode.identity`, `Episode.show` and `Episode.keys`.
    Episode { id: Id, show: Id, keys: EpisodeKeys },
}

/// What an identity stands for: oracle only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Entry {
    Show(usize),
    Episode(usize, usize),
}

impl Entry {
    /// A stand-in identity for the oracle's replay.
    fn true_id(self) -> Id {
        let mut id = [0; 16];
        match self {
            Entry::Show(show) => {
                id[0] = 0xA0;
                id[1] = show as u8;
            }
            Entry::Episode(show, episode) => {
                id[0] = 0xB0;
                id[1] = show as u8;
                id[2] = episode as u8;
            }
        }
        id
    }
}

struct Device {
    replica: Replica,
    /// Every record this device knows, by the device that found it.
    records: BTreeMap<usize, Vec<Record>>,
    /// Catalogue show and episode → the identity this device allocated.
    own_shows: BTreeMap<usize, Id>,
    own_episodes: BTreeMap<(usize, usize), Id>,
}

struct World {
    catalogue: Vec<CatalogueShow>,
    devices: Vec<Device>,
    truth: BTreeMap<Id, Entry>,
    rng: Rng,
    step: u32,
}

fn equivalence(address: &str) -> String {
    FeedAddress::parse(address)
        .expect("catalogue address")
        .equivalence_key()
        .to_string()
}

fn episode_keys(guid: Option<&str>, audio: &str, title: &str, day: Option<i64>) -> EpisodeKeys {
    EpisodeKeys {
        publisher_id: guid.map(str::to_string),
        enclosure: FeedAddress::parse(audio).expect("catalogue address"),
        normalized_title: title.to_string(),
        published_day: day,
    }
}

impl World {
    fn new(catalogue: Vec<CatalogueShow>, devices: usize, seed: u64) -> World {
        World {
            catalogue,
            devices: (0..devices)
                .map(|i| Device {
                    replica: Replica::new([i as u8 + 1; 16]),
                    records: BTreeMap::new(),
                    own_shows: BTreeMap::new(),
                    own_episodes: BTreeMap::new(),
                })
                .collect(),
            truth: BTreeMap::new(),
            rng: Rng(seed ^ 0x005E_ED0F_5EED),
            step: 0,
        }
    }

    fn new_id(&mut self, entry: Entry) -> Id {
        loop {
            let mut id = [0; 16];
            for chunk in id.chunks_mut(8) {
                chunk.copy_from_slice(&self.rng.next().to_be_bytes());
            }
            if let std::collections::btree_map::Entry::Vacant(slot) = self.truth.entry(id) {
                slot.insert(entry);
                return id;
            }
        }
    }

    fn all_records(&self, device: usize) -> impl Iterator<Item = (usize, &Record)> {
        self.devices[device]
            .records
            .iter()
            .flat_map(|(origin, records)| records.iter().map(move |r| (*origin, r)))
    }

    /// The device adds a show through one of its addresses, or refreshes it:
    /// a show it already knows through an equivalent address or the same
    /// `podcast:guid` resolves to its survivor and allocates nothing (a
    /// re-find, spec 007 Revision 1 item 3). Then every episode published so
    /// far that this device hasn't found gets a new identity.
    fn find(&mut self, device: usize, show: usize, address: usize) {
        self.step += 1;
        let catalogue = self.catalogue[show].clone();
        let found_equivalence = equivalence(&catalogue.addresses[address]);
        let known = self
            .all_records(device)
            .find_map(|(_, record)| match record {
                Record::Show {
                    id,
                    equivalence,
                    guid,
                } if *equivalence == found_equivalence
                    || (guid.is_some() && *guid == catalogue.guid) =>
                {
                    Some(*id)
                }
                _ => None,
            });
        let show_id = match known {
            Some(id) => self.devices[device].replica.survivor(JoinKind::Show, id),
            None => {
                let id = self.new_id(Entry::Show(show));
                self.devices[device]
                    .records
                    .entry(device)
                    .or_default()
                    .push(Record::Show {
                        id,
                        equivalence: found_equivalence,
                        guid: catalogue.guid.clone(),
                    });
                id
            }
        };
        self.devices[device]
            .own_shows
            .entry(show)
            .or_insert(show_id);
        self.devices[device]
            .replica
            .make(Op::Subscribe { show: show_id });
        for (index, episode) in catalogue.episodes.iter().enumerate() {
            if episode.published > self.step
                || self.devices[device]
                    .own_episodes
                    .contains_key(&(show, index))
            {
                continue;
            }
            let id = self.new_id(Entry::Episode(show, index));
            let own_show = self.devices[device].own_shows[&show];
            let target = &mut self.devices[device];
            target.own_episodes.insert((show, index), id);
            target
                .records
                .entry(device)
                .or_default()
                .push(Record::Episode {
                    id,
                    show: own_show,
                    keys: episode.keys.clone(),
                });
        }
        self.recognize(device);
    }

    /// A listening change on any identity this device knows, replaced or not.
    fn act(&mut self, device: usize) {
        self.step += 1;
        let (shows, episodes): (Vec<Id>, Vec<Id>) = {
            let mut shows = Vec::new();
            let mut episodes = Vec::new();
            for (_, record) in self.all_records(device) {
                match record {
                    Record::Show { id, .. } => shows.push(*id),
                    Record::Episode { id, .. } => episodes.push(*id),
                }
            }
            (shows, episodes)
        };
        let rng = &mut self.rng;
        let op = match rng.below(9) {
            0 if !shows.is_empty() => Op::Unsubscribe {
                show: shows[rng.below(shows.len() as u64) as usize],
            },
            1 if !shows.is_empty() => Op::SetShowSetting {
                show: shows[rng.below(shows.len() as u64) as usize],
                field: SettingField::SkipStartSeconds,
                value: rng.below(60) as i64,
            },
            _ if episodes.is_empty() => return,
            n => {
                let episode = episodes[rng.below(episodes.len() as u64) as usize];
                let position_ms = rng.below(3_600) * 1_000;
                match n {
                    2 => Op::Seek {
                        episode,
                        position_ms,
                    },
                    3 => Op::MarkPlayed { episode },
                    4 => Op::MarkUnplayed { episode },
                    5 => Op::QueueInsert {
                        episode,
                        index: index(rng),
                    },
                    6 => Op::QueueMove {
                        episode,
                        index: index(rng),
                    },
                    7 => Op::QueueRemove { episode },
                    _ => Op::Advance {
                        episode,
                        position_ms,
                    },
                }
            }
        };
        self.devices[device].replica.make(op);
    }

    /// `to` receives `changes` and every record `from` knows, then recognizes.
    fn deliver(&mut self, from: usize, to: usize, changes: &[Change]) {
        let records = self.devices[from].records.clone();
        for change in changes {
            self.devices[to].replica.apply(change);
        }
        for (origin, list) in records {
            let known = self.devices[to].records.entry(origin).or_default();
            for record in list {
                let id = match &record {
                    Record::Show { id, .. } | Record::Episode { id, .. } => *id,
                };
                if !known.iter().any(|r| match r {
                    Record::Show { id: other, .. } | Record::Episode { id: other, .. } => {
                        *other == id
                    }
                }) {
                    known.push(record);
                }
            }
        }
        self.recognize(to);
    }

    /// contracts/joining.md § Recognizing, on one device.
    fn recognize(&mut self, device: usize) {
        let records: Vec<(usize, Record)> = self
            .all_records(device)
            .map(|(origin, record)| (origin, record.clone()))
            .collect();
        // Step 1: shows found by different devices through equivalent
        // addresses or the same podcast:guid.
        let shows: Vec<(usize, Id, &String, &Option<String>)> = records
            .iter()
            .filter_map(|(origin, record)| match record {
                Record::Show {
                    id,
                    equivalence,
                    guid,
                } => Some((*origin, *id, equivalence, guid)),
                Record::Episode { .. } => None,
            })
            .collect();
        for (i, (origin_a, a, address_a, guid_a)) in shows.iter().enumerate() {
            for (origin_b, b, address_b, guid_b) in &shows[i + 1..] {
                let same = address_a == address_b || (guid_a.is_some() && guid_a == guid_b);
                let replica = &mut self.devices[device].replica;
                if origin_a != origin_b
                    && same
                    && replica.survivor(JoinKind::Show, *a) != replica.survivor(JoinKind::Show, *b)
                {
                    replica.make(Op::Join {
                        kind: JoinKind::Show,
                        a: *a,
                        b: *b,
                    });
                }
            }
        }
        // Steps 2–4: within each show, each pair of devices' episodes, by
        // survivor, through match_known.
        let replica = &self.devices[device].replica;
        let mut by_show: BTreeMap<Id, BTreeMap<usize, Vec<KnownEpisode>>> = BTreeMap::new();
        for (origin, record) in &records {
            if let Record::Episode { id, show, keys } = record {
                let show = replica.survivor(JoinKind::Show, *show);
                let survivor = replica.survivor(JoinKind::Episode, *id);
                let list = by_show.entry(show).or_default().entry(*origin).or_default();
                if !list.iter().any(|known| *known.id.as_bytes() == survivor) {
                    list.push(KnownEpisode {
                        id: FeedEpisodeId::from_bytes(survivor),
                        keys: keys.clone(),
                    });
                }
            }
        }
        let mut joins = Vec::new();
        for origins in by_show.values() {
            let lists: Vec<&Vec<KnownEpisode>> = origins.values().collect();
            for (i, left) in lists.iter().enumerate() {
                for right in &lists[i + 1..] {
                    for (a, b) in match_known(left, right) {
                        joins.push((*a.as_bytes(), *b.as_bytes()));
                    }
                }
            }
        }
        let replica = &mut self.devices[device].replica;
        for (a, b) in joins {
            if replica.survivor(JoinKind::Episode, a) != replica.survivor(JoinKind::Episode, b) {
                replica.make(Op::Join {
                    kind: JoinKind::Episode,
                    a,
                    b,
                });
            }
        }
    }

    /// Every device receives everything, in a shuffled order with duplicates,
    /// until no device makes a new change (joins recognized on delivery are
    /// themselves delivered).
    fn finish(&mut self) -> Vec<Change> {
        for _round in 0..8 {
            let before: usize = self.devices.iter().map(|d| d.replica.log().len()).sum();
            let count = self.devices.len();
            for to in 0..count {
                let mut order: Vec<usize> = (0..count).filter(|from| *from != to).collect();
                self.rng.shuffle(&mut order);
                for from in order {
                    let mut changes = self.devices[from].replica.log();
                    let duplicates: Vec<Change> = changes
                        .iter()
                        .filter(|_| self.rng.chance(20))
                        .cloned()
                        .collect();
                    changes.extend(duplicates);
                    self.rng.shuffle(&mut changes);
                    self.deliver(from, to, &changes);
                }
            }
            let after: usize = self.devices.iter().map(|d| d.replica.log().len()).sum();
            let complete = self.devices.iter().all(|d| {
                let ids: BTreeSet<_> = d.replica.log().iter().map(|c| c.id).collect();
                self.devices
                    .iter()
                    .all(|other| other.replica.log().iter().all(|c| ids.contains(&c.id)))
            });
            if before == after && complete {
                let mut ids = BTreeSet::new();
                return self
                    .devices
                    .iter()
                    .flat_map(|d| d.replica.log())
                    .filter(|c| ids.insert(c.id))
                    .collect();
            }
        }
        panic!("delivery didn't settle in 8 rounds");
    }

    /// Every change any device holds, once.
    fn finish_log(&self) -> Vec<Change> {
        let mut ids = BTreeSet::new();
        self.devices
            .iter()
            .flat_map(|d| d.replica.log())
            .filter(|c| ids.insert(c.id))
            .collect()
    }

    /// Show records of one catalogue show are connected through equivalent
    /// addresses or the same podcast:guid (spec 007 Revision 1 item 2).
    fn show_matchable(&self, show: usize) -> bool {
        let records: Vec<(String, Option<String>)> = self
            .devices
            .iter()
            .enumerate()
            .flat_map(|(origin, d)| d.records.get(&origin).into_iter().flatten())
            .filter_map(|record| match record {
                Record::Show {
                    id,
                    equivalence,
                    guid,
                } if self.truth[id] == Entry::Show(show) => {
                    Some((equivalence.clone(), guid.clone()))
                }
                _ => None,
            })
            .collect();
        let mut reached = vec![false; records.len()];
        let mut stack = vec![0];
        if records.is_empty() {
            return true;
        }
        reached[0] = true;
        while let Some(i) = stack.pop() {
            for j in 0..records.len() {
                let linked = records[i].0 == records[j].0
                    || (records[i].1.is_some() && records[i].1 == records[j].1);
                if !reached[j] && linked {
                    reached[j] = true;
                    stack.push(j);
                }
            }
        }
        reached.into_iter().all(|r| r)
    }

    /// An episode is matchable when its show is, and its matching details are
    /// unique among its show's catalogue episodes at some tier.
    fn episode_matchable(&self, show: usize, episode: usize) -> bool {
        let episodes = &self.catalogue[show].episodes;
        let keys = &episodes[episode].keys;
        let unique = |same: &dyn Fn(&EpisodeKeys) -> bool| {
            episodes.iter().filter(|e| same(&e.keys)).count() == 1
        };
        self.show_matchable(show)
            && (keys.publisher_id.is_some() && unique(&|k| k.publisher_id == keys.publisher_id)
                || unique(&|k| k.enclosure.equivalence_key() == keys.enclosure.equivalence_key())
                || keys.published_day.is_some()
                    && unique(&|k| {
                        k.normalized_title == keys.normalized_title
                            && k.published_day == keys.published_day
                    }))
    }

    /// The identities of each catalogue entry, and their survivors on device 0.
    fn components(&self) -> BTreeMap<Entry, BTreeSet<Id>> {
        let replica = &self.devices[0].replica;
        let mut out: BTreeMap<Entry, BTreeSet<Id>> = BTreeMap::new();
        for (id, entry) in &self.truth {
            let kind = match entry {
                Entry::Show(_) => JoinKind::Show,
                Entry::Episode(..) => JoinKind::Episode,
            };
            out.entry(*entry)
                .or_default()
                .insert(replica.survivor(kind, *id));
        }
        out
    }

    /// P1 to P6 (contracts/simulator.md § Properties). Returns the entries
    /// that ended as one identity.
    fn check(&mut self, all: &[Change], context: &str) -> BTreeSet<Entry> {
        self.check_with(all, context, true)
    }

    /// As `check`; without P2 when a fixture changed a feed's details between
    /// finds, which the catalogue's matchability doesn't model.
    fn check_with(&mut self, all: &[Change], context: &str, p2: bool) -> BTreeSet<Entry> {
        let first = self.devices[0].replica.state();
        let first_joins = self.devices[0].replica.joins();
        // P1: every device the same.
        for (i, device) in self.devices.iter().enumerate() {
            assert_eq!(
                device.replica.state(),
                first,
                "{context}: device {i} differs (P1)"
            );
            assert_eq!(
                device.replica.joins(),
                first_joins,
                "{context}: device {i} has other survivors (P1)"
            );
        }
        // P3: no survivor stands for two catalogue entries.
        let replica = &self.devices[0].replica;
        let mut entry_of: BTreeMap<(JoinKind, Id), Entry> = BTreeMap::new();
        for (id, entry) in &self.truth {
            let kind = match entry {
                Entry::Show(_) => JoinKind::Show,
                Entry::Episode(..) => JoinKind::Episode,
            };
            let survivor = replica.survivor(kind, *id);
            if let Some(other) = entry_of.insert((kind, survivor), *entry) {
                assert_eq!(other, *entry, "{context}: a false join (P3)");
            }
        }
        // P2: every matchable entry is one identity.
        let components = self.components();
        let whole: BTreeSet<Entry> = components
            .iter()
            .filter(|(_, survivors)| survivors.len() == 1)
            .map(|(entry, _)| *entry)
            .collect();
        for entry in components.keys().filter(|_| p2) {
            let matchable = match entry {
                Entry::Show(show) => self.show_matchable(*show),
                Entry::Episode(show, episode) => self.episode_matchable(*show, *episode),
            };
            if matchable {
                assert!(
                    whole.contains(entry),
                    "{context}: {entry:?} wasn't joined (P2)"
                );
            }
        }
        // P4: the state equals the rules replayed under the true identities,
        // for every entry that ended as one identity.
        let map = |id: Id, episode: bool| -> Option<Id> {
            let entry = self.truth.get(&id)?;
            (matches!(entry, Entry::Episode(..)) == episode && whole.contains(entry))
                .then(|| entry.true_id())
        };
        let mapped: Vec<Change> = all
            .iter()
            .filter_map(|change| {
                let op = match &change.op {
                    Op::Join { .. } => return None,
                    Op::Subscribe { show } => Op::Subscribe {
                        show: map(*show, false)?,
                    },
                    Op::Unsubscribe { show } => Op::Unsubscribe {
                        show: map(*show, false)?,
                    },
                    Op::SetShowSetting { show, field, value } => Op::SetShowSetting {
                        show: map(*show, false)?,
                        field: *field,
                        value: *value,
                    },
                    Op::Advance {
                        episode,
                        position_ms,
                    } => Op::Advance {
                        episode: map(*episode, true)?,
                        position_ms: *position_ms,
                    },
                    Op::Seek {
                        episode,
                        position_ms,
                    } => Op::Seek {
                        episode: map(*episode, true)?,
                        position_ms: *position_ms,
                    },
                    Op::MarkPlayed { episode } => Op::MarkPlayed {
                        episode: map(*episode, true)?,
                    },
                    Op::MarkUnplayed { episode } => Op::MarkUnplayed {
                        episode: map(*episode, true)?,
                    },
                    Op::QueueInsert { episode, index } => Op::QueueInsert {
                        episode: map(*episode, true)?,
                        index: index.clone(),
                    },
                    Op::QueueMove { episode, index } => Op::QueueMove {
                        episode: map(*episode, true)?,
                        index: index.clone(),
                    },
                    Op::QueueRemove { episode } => Op::QueueRemove {
                        episode: map(*episode, true)?,
                    },
                    Op::CloudDeleted => Op::CloudDeleted,
                };
                Some(Change {
                    id: change.id,
                    clock: change.clock,
                    op,
                })
            })
            .collect();
        let expected = reference(&mapped);
        let to_true = |id: &Id| -> Option<Id> {
            let entry = self.truth.get(id)?;
            whole.contains(entry).then(|| entry.true_id())
        };
        let mut actual = State {
            subscriptions: first.subscriptions.iter().filter_map(to_true).collect(),
            settings: first
                .settings
                .iter()
                .filter_map(|((show, field), value)| Some(((to_true(show)?, *field), *value)))
                .collect(),
            progress: first
                .progress
                .iter()
                .filter_map(|(episode, value)| Some((to_true(episode)?, *value)))
                .collect(),
            played: first
                .played
                .iter()
                .filter_map(|(episode, value)| Some((to_true(episode)?, *value)))
                .collect(),
            queue: Vec::new(),
            cloud_deleted: first.cloud_deleted,
        };
        let mut queue: Vec<(String, Id)> = replica
            .queue_positions()
            .into_iter()
            .filter_map(|(episode, index)| Some((index, to_true(&episode)?)))
            .collect();
        queue.sort();
        actual.queue = queue.into_iter().map(|(_, episode)| episode).collect();
        assert_eq!(actual, expected, "{context}: differs from the oracle (P4)");
        // P5: a fresh device applying everything in another order agrees.
        let mut order = all.to_vec();
        self.rng.shuffle(&mut order);
        let mut fresh = Replica::new([0xEE; 16]);
        for change in &order {
            fresh.apply(change);
        }
        assert_eq!(
            fresh.state(),
            first,
            "{context}: delivery order changed the result (P5)"
        );
        assert_eq!(
            fresh.joins(),
            first_joins,
            "{context}: other survivors (P5)"
        );
        // P6: everything again changes nothing.
        let replica = &mut self.devices[0].replica;
        for change in all {
            assert!(
                !replica.apply(change),
                "{context}: a duplicate was applied (P6)"
            );
        }
        assert_eq!(
            replica.state(),
            first,
            "{context}: duplicates changed the state (P6)"
        );
        whole
    }
}

/// A random catalogue: two shows, each with three to five episodes, with a
/// private address, a podcast:guid, and ambiguous episodes by chance.
fn catalogue(rng: &mut Rng) -> Vec<CatalogueShow> {
    (0..2)
        .map(|show| {
            let base = format!("https://kora-sim.invalid/show{show}.xml");
            let mut addresses = vec![base.clone()];
            if rng.chance(40) {
                addresses.push(format!("{base}?token=private{}", rng.below(1_000)));
            }
            let guid = rng.chance(50).then(|| format!("kora-sim-guid-{show}"));
            let count = 3 + rng.below(3) as usize;
            let mut episodes: Vec<CatalogueEpisode> = Vec::new();
            for episode in 0..count {
                let mut guid = rng.chance(60).then(|| format!("kora-sim-{show}-{episode}"));
                let mut audio = format!("https://kora-sim.invalid/{show}/{episode}.mp3");
                let mut title = format!("episode {episode}");
                let mut day = Some(20_000 + episode as i64);
                if let Some(sibling) = episodes.last().filter(|_| rng.chance(25)) {
                    // An ambiguous sibling: a reused guid, a shared title and
                    // day, or every detail the same.
                    match rng.below(3) {
                        0 => guid = sibling.keys.publisher_id.clone(),
                        1 => {
                            title = sibling.keys.normalized_title.clone();
                            day = sibling.keys.published_day;
                        }
                        _ => {
                            guid = sibling.keys.publisher_id.clone();
                            audio = sibling.keys.enclosure.expose_canonical().to_string();
                            title = sibling.keys.normalized_title.clone();
                            day = sibling.keys.published_day;
                        }
                    }
                }
                episodes.push(CatalogueEpisode {
                    keys: episode_keys(guid.as_deref(), &audio, &title, day),
                    published: rng.below(30) as u32,
                });
            }
            CatalogueShow {
                addresses,
                guid,
                episodes,
            }
        })
        .collect()
}

/// What a history exercised, so the run can show it wasn't vacuous.
#[derive(Default)]
struct Exercised {
    show_joins: usize,
    episode_joins: usize,
    matchable_found_twice: usize,
    unmatchable_found_twice: usize,
}

/// One seeded history with joins (spec 007 contracts/simulator.md).
fn run_joins(seed: u64) -> Exercised {
    let mut rng = Rng(seed);
    let shows = catalogue(&mut rng);
    let devices = 2 + rng.below(2) as usize;
    let mut world = World::new(shows, devices, seed);
    for _ in 0..(15 + rng.below(25)) {
        let device = rng.below(devices as u64) as usize;
        match rng.below(10) {
            0..=2 => {
                let show = rng.below(world.catalogue.len() as u64) as usize;
                let address = rng.below(world.catalogue[show].addresses.len() as u64) as usize;
                world.find(device, show, address);
            }
            3..=6 => world.act(device),
            _ => {
                // A partial sync from another device, as an offline device
                // would get.
                let from = rng.below(devices as u64) as usize;
                if from != device {
                    let mut changes = world.devices[from].replica.log();
                    rng.shuffle(&mut changes);
                    changes.truncate(rng.below(changes.len() as u64 + 1) as usize);
                    world.deliver(from, device, &changes);
                }
            }
        }
    }
    let all = world.finish();
    world.check(&all, &format!("seed {seed}"));
    let mut exercised = Exercised::default();
    for (kind, _, _) in world.devices[0].replica.joins() {
        match kind {
            JoinKind::Show => exercised.show_joins += 1,
            JoinKind::Episode => exercised.episode_joins += 1,
        }
    }
    let mut ids_per_entry: BTreeMap<Entry, usize> = BTreeMap::new();
    for entry in world.truth.values() {
        *ids_per_entry.entry(*entry).or_default() += 1;
    }
    for (entry, ids) in ids_per_entry {
        if ids < 2 {
            continue;
        }
        let matchable = match entry {
            Entry::Show(show) => world.show_matchable(show),
            Entry::Episode(show, episode) => world.episode_matchable(show, episode),
        };
        if matchable {
            exercised.matchable_found_twice += 1;
        } else {
            exercised.unmatchable_found_twice += 1;
        }
    }
    exercised
}

#[test]
fn merge_simulator_joins() {
    if let Ok(seed) = std::env::var("KORA_MERGE_SEED") {
        run_joins(seed.parse().expect("KORA_MERGE_SEED is a number"));
        return;
    }
    let runs: u64 = std::env::var("KORA_MERGE_SEEDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    let mut total = Exercised::default();
    for seed in 0..runs {
        let exercised = run_joins(seed);
        total.show_joins += exercised.show_joins;
        total.episode_joins += exercised.episode_joins;
        total.matchable_found_twice += exercised.matchable_found_twice;
        total.unmatchable_found_twice += exercised.unmatchable_found_twice;
    }
    println!(
        "merge_simulator_joins: {runs} seeded runs, 0 failures; {} show joins, {} episode joins; \
         {} matchable and {} unmatchable entries found more than once",
        total.show_joins,
        total.episode_joins,
        total.matchable_found_twice,
        total.unmatchable_found_twice
    );
    if runs >= 1_000 {
        // Not vacuous: the histories join shows and episodes, and keep some apart.
        assert!(total.show_joins > runs as usize / 4, "too few show joins");
        assert!(total.episode_joins > runs as usize, "too few episode joins");
        assert!(
            total.unmatchable_found_twice > 0,
            "no ambiguous case was found twice"
        );
    }
}

// Fixtures (contracts/simulator.md § Fixtures), each in 24 delivery orders.

const ORDERS: u64 = 24;

fn show(addresses: &[&str], guid: Option<&str>, episodes: Vec<EpisodeKeys>) -> CatalogueShow {
    CatalogueShow {
        addresses: addresses.iter().map(|a| a.to_string()).collect(),
        guid: guid.map(str::to_string),
        episodes: episodes
            .into_iter()
            .map(|keys| CatalogueEpisode { keys, published: 0 })
            .collect(),
    }
}

const FEED: &str = "https://kora-sim.invalid/show.xml";

/// Runs `script` and the final exchange in every order, checks P1 to P6, and
/// hands the world and the entries that ended as one identity to `expect`.
fn fixture(
    name: &str,
    catalogue: Vec<CatalogueShow>,
    devices: usize,
    p2: bool,
    script: impl Fn(&mut World),
    expect: impl Fn(&World, &BTreeSet<Entry>, &str),
) {
    for order in 0..ORDERS {
        let mut world = World::new(catalogue.clone(), devices, order);
        script(&mut world);
        let all = world.finish();
        let context = format!("{name}, order {order}");
        let whole = world.check_with(&all, &context, p2);
        expect(&world, &whole, &context);
    }
}

fn own_episode(world: &World, device: usize, show: usize, episode: usize) -> Id {
    world.devices[device].own_episodes[&(show, episode)]
}

fn survivor_state(world: &World, episode: Id) -> (Option<u64>, Option<bool>, bool) {
    let replica = &world.devices[0].replica;
    let survivor = replica.survivor(JoinKind::Episode, episode);
    let state = replica.state();
    (
        state.progress.get(&survivor).copied(),
        state.played.get(&survivor).copied(),
        state.queue.contains(&survivor),
    )
}

/// Story 1: two devices find one episode; progress, Up Next and a played
/// choice made on either identity end on the one episode.
fn one_episode_found_twice(name: &str, first: EpisodeKeys, second: Option<EpisodeKeys>) {
    let catalogue = vec![show(&[FEED], None, vec![first])];
    fixture(
        name,
        catalogue,
        2,
        second.is_none(),
        |world| {
            world.find(0, 0, 0);
            if let Some(keys) = &second {
                // The feed changed the episode's details before device 1 read it.
                world.catalogue[0].episodes[0].keys = keys.clone();
            }
            world.find(1, 0, 0);
            let (on_0, on_1) = (own_episode(world, 0, 0, 0), own_episode(world, 1, 0, 0));
            world.devices[0].replica.make(Op::Advance {
                episode: on_0,
                position_ms: 1_200_000,
            });
            world.devices[1].replica.make(Op::QueueInsert {
                episode: on_1,
                index: "m".into(),
            });
            world.devices[0]
                .replica
                .make(Op::MarkPlayed { episode: on_0 });
            let log = world.devices[0].replica.log();
            world.deliver(0, 1, &log);
            world.devices[1]
                .replica
                .make(Op::MarkUnplayed { episode: on_1 });
        },
        |world, whole, context| {
            assert!(whole.contains(&Entry::Show(0)), "{context}");
            assert!(whole.contains(&Entry::Episode(0, 0)), "{context}");
            assert_eq!(
                survivor_state(world, own_episode(world, 1, 0, 0)),
                (Some(1_200_000), Some(false), true),
                "{context}"
            );
        },
    );
}

#[test]
fn join_episode_same_publisher_id() {
    let keys = episode_keys(
        Some("guid-1"),
        "https://kora-sim.invalid/1.mp3",
        "one",
        Some(1),
    );
    let moved = episode_keys(
        Some("guid-1"),
        "https://cdn.kora-sim.invalid/1.mp3",
        "one, edited",
        None,
    );
    one_episode_found_twice("join_episode_same_publisher_id", keys, Some(moved));
}

#[test]
fn join_episode_same_audio() {
    let keys = episode_keys(None, "https://kora-sim.invalid/1.mp3", "one", Some(1));
    let edited = episode_keys(
        None,
        "https://kora-sim.invalid/1.mp3",
        "one, edited",
        Some(2),
    );
    one_episode_found_twice("join_episode_same_audio", keys, Some(edited));
}

#[test]
fn join_episode_title_and_day() {
    let keys = episode_keys(None, "https://kora-sim.invalid/1.mp3", "one", Some(1));
    let moved = episode_keys(None, "https://cdn.kora-sim.invalid/1.mp3", "one", Some(1));
    one_episode_found_twice("join_episode_title_and_day", keys, Some(moved));
}

#[test]
fn join_episode_unchanged_feed() {
    let keys = episode_keys(
        Some("guid-1"),
        "https://kora-sim.invalid/1.mp3",
        "one",
        Some(1),
    );
    one_episode_found_twice("join_episode_unchanged_feed", keys, None);
}

fn one_episode() -> Vec<EpisodeKeys> {
    vec![episode_keys(
        Some("guid-1"),
        "https://kora-sim.invalid/1.mp3",
        "one",
        Some(1),
    )]
}

#[test]
fn join_show_equivalent_address() {
    let catalogue = vec![show(
        &[FEED, "http://kora-sim.invalid/show.xml/"],
        None,
        one_episode(),
    )];
    fixture(
        "join_show_equivalent_address",
        catalogue,
        2,
        true,
        |world| {
            world.find(0, 0, 0);
            world.find(1, 0, 1);
        },
        |world, whole, context| {
            assert!(whole.contains(&Entry::Show(0)), "{context}");
            assert!(whole.contains(&Entry::Episode(0, 0)), "{context}");
            assert_eq!(
                world.devices[0].replica.state().subscriptions.len(),
                1,
                "{context}"
            );
        },
    );
}

#[test]
fn join_show_same_guid_different_private_addresses() {
    let catalogue = vec![show(
        &[
            "https://kora-sim.invalid/show.xml?token=first",
            "https://kora-sim.invalid/show.xml?token=second",
        ],
        Some("kora-sim-guid"),
        one_episode(),
    )];
    fixture(
        "join_show_same_guid_different_private_addresses",
        catalogue,
        2,
        true,
        |world| {
            world.find(0, 0, 0);
            world.find(1, 0, 1);
        },
        |_, whole, context| {
            assert!(whole.contains(&Entry::Show(0)), "{context}");
            assert!(whole.contains(&Entry::Episode(0, 0)), "{context}");
        },
    );
}

#[test]
fn join_show_removed_then_added() {
    for added_later in [true, false] {
        let catalogue = vec![
            show(&[FEED], None, one_episode()),
            show(&["https://kora-sim.invalid/other.xml"], None, Vec::new()),
        ];
        fixture(
            "join_show_removed_then_added",
            catalogue,
            2,
            true,
            |world| {
                world.find(0, 0, 0);
                let removed = world.devices[0].own_shows[&0];
                world.devices[0]
                    .replica
                    .make(Op::Unsubscribe { show: removed });
                if added_later {
                    // Device 1 has made more changes, so its add is later.
                    world.find(1, 1, 0);
                    world.find(1, 1, 0);
                    world.find(1, 1, 0);
                } else {
                    world.find(0, 1, 0);
                    world.find(0, 1, 0);
                    let again = world.devices[0].own_shows[&0];
                    world.devices[0].replica.make(Op::Subscribe { show: again });
                    world.devices[0]
                        .replica
                        .make(Op::Unsubscribe { show: again });
                }
                world.find(1, 0, 0);
            },
            |world, whole, context| {
                assert!(whole.contains(&Entry::Show(0)), "{context}");
                let survivor = world.devices[0]
                    .replica
                    .survivor(JoinKind::Show, world.devices[1].own_shows[&0]);
                let subscribed = world.devices[0]
                    .replica
                    .state()
                    .subscriptions
                    .contains(&survivor);
                assert_eq!(subscribed, added_later, "{context}");
            },
        );
    }
}

#[test]
fn join_show_then_refind_through_absorbed_address() {
    let catalogue = vec![show(
        &[FEED, "https://kora-sim.invalid/show.xml?token=private"],
        Some("kora-sim-guid"),
        one_episode(),
    )];
    fixture(
        "join_show_then_refind_through_absorbed_address",
        catalogue,
        2,
        true,
        |world| {
            world.find(0, 0, 0);
            world.find(1, 0, 1);
            world.finish();
            let identities = world.truth.len();
            // Device 0 finds the show again through the address only device 1
            // used: it resolves to the survivor and allocates nothing (FR-009).
            world.find(0, 0, 1);
            assert_eq!(
                world.truth.len(),
                identities,
                "a re-find allocated an identity"
            );
        },
        |_, whole, context| {
            assert!(whole.contains(&Entry::Show(0)), "{context}");
        },
    );
}

#[test]
fn join_chain_three_devices() {
    let catalogue = vec![show(&[FEED], Some("kora-sim-guid"), one_episode())];
    fixture(
        "join_chain_three_devices",
        catalogue,
        3,
        true,
        |world| {
            for device in 0..3 {
                world.find(device, 0, 0);
            }
            // Device 1 joins X and Y; device 2 then joins its own Z.
            let log = world.devices[0].replica.log();
            world.deliver(0, 1, &log);
            let log = world.devices[1].replica.log();
            world.deliver(1, 2, &log);
        },
        |world, whole, context| {
            assert!(whole.contains(&Entry::Episode(0, 0)), "{context}");
            let ids: Vec<Id> = (0..3).map(|d| own_episode(world, d, 0, 0)).collect();
            let lowest = *ids.iter().min().unwrap();
            for id in ids {
                assert_eq!(
                    world.devices[2].replica.survivor(JoinKind::Episode, id),
                    lowest,
                    "{context}"
                );
            }
        },
    );
}

#[test]
fn join_late_change_under_replaced_identity() {
    let catalogue = vec![show(&[FEED], None, one_episode())];
    fixture(
        "join_late_change_under_replaced_identity",
        catalogue,
        2,
        true,
        |world| {
            world.find(0, 0, 0);
            world.find(1, 0, 0);
            let log = world.devices[1].replica.log();
            world.deliver(1, 0, &log);
            // Device 1, offline, keeps using its own identity.
            let own = own_episode(world, 1, 0, 0);
            for position_ms in [600_000, 900_000] {
                world.devices[1].replica.make(Op::Advance {
                    episode: own,
                    position_ms,
                });
            }
        },
        |world, _, context| {
            assert_eq!(
                survivor_state(world, own_episode(world, 0, 0, 0)).0,
                Some(900_000),
                "{context}"
            );
        },
    );
}

#[test]
fn join_same_match_on_two_devices() {
    let catalogue = vec![show(&[FEED], None, one_episode())];
    fixture(
        "join_same_match_on_two_devices",
        catalogue,
        2,
        true,
        |world| {
            world.find(0, 0, 0);
            world.find(1, 0, 0);
            // Each learns of the other's before either join travels.
            let (log_0, log_1) = (
                world.devices[0].replica.log(),
                world.devices[1].replica.log(),
            );
            world.deliver(0, 1, &log_0);
            world.deliver(1, 0, &log_1);
        },
        |world, whole, context| {
            assert!(whole.contains(&Entry::Episode(0, 0)), "{context}");
            let recorded = world
                .finish_log()
                .iter()
                .filter(|c| {
                    matches!(
                        c.op,
                        Op::Join {
                            kind: JoinKind::Episode,
                            ..
                        }
                    )
                })
                .count();
            assert_eq!(recorded, 2, "{context}: both devices recorded the join");
            let episode_joins = world.devices[0]
                .replica
                .joins()
                .iter()
                .filter(|(kind, ..)| *kind == JoinKind::Episode)
                .count();
            assert_eq!(episode_joins, 1, "{context}");
        },
    );
}

#[test]
fn join_restore_snapshot_after_join() {
    let catalogue = vec![show(&[FEED], None, one_episode())];
    let mut world = World::new(catalogue, 3, 0);
    world.find(0, 0, 0);
    world.find(1, 0, 0);
    let log = world.devices[1].replica.log();
    world.deliver(1, 0, &log);
    let (x, y) = (own_episode(&world, 0, 0, 0), own_episode(&world, 1, 0, 0));
    let survivor = world.devices[0].replica.survivor(JoinKind::Episode, y);
    assert_eq!(survivor, x.min(y));
    // Device 0 compacts past everything; device 2, offline past the horizon,
    // restores its snapshot, then a change made under Y arrives.
    let through = world.devices[0]
        .replica
        .log()
        .iter()
        .map(|c| c.clock.counter)
        .max()
        .unwrap();
    world.devices[0].replica.compact(through);
    let snapshot = world.devices[0].replica.clone();
    world.devices[2].replica.restore(&snapshot);
    assert_eq!(
        world.devices[2].replica.survivor(JoinKind::Episode, y),
        survivor
    );
    // Device 1's change is above the horizon, as a change made after it is;
    // older ones are dropped by the horizon rule (spec 003).
    while world.devices[1].replica.log().last().unwrap().clock.counter <= through {
        world.devices[1].replica.make(Op::Advance {
            episode: y,
            position_ms: 1_000,
        });
    }
    let late = world.devices[1].replica.make(Op::Seek {
        episode: y,
        position_ms: 42_000,
    });
    world.devices[2].replica.apply(&late);
    assert_eq!(
        world.devices[2].replica.state().progress.get(&survivor),
        Some(&42_000)
    );
    assert!(
        !world.devices[2]
            .replica
            .state()
            .progress
            .contains_key(&y.max(x))
    );
}

#[test]
fn join_ambiguous_shared_title_and_day() {
    // Two episodes share a title and day, and the feed moved their audio
    // between the two devices' reads: no tier can tell them apart.
    let catalogue = vec![show(
        &[FEED],
        None,
        vec![
            episode_keys(None, "https://kora-sim.invalid/a.mp3", "twin", Some(5)),
            episode_keys(None, "https://kora-sim.invalid/b.mp3", "twin", Some(5)),
        ],
    )];
    fixture(
        "join_ambiguous_shared_title_and_day",
        catalogue,
        2,
        false,
        |world| {
            world.find(0, 0, 0);
            for (episode, audio) in ["c", "d"].iter().enumerate() {
                world.catalogue[0].episodes[episode].keys.enclosure =
                    FeedAddress::parse(&format!("https://cdn.kora-sim.invalid/{audio}.mp3"))
                        .unwrap();
            }
            world.find(1, 0, 0);
        },
        |_, whole, context| {
            assert!(whole.contains(&Entry::Show(0)), "{context}");
            assert!(!whole.contains(&Entry::Episode(0, 0)), "{context}");
            assert!(!whole.contains(&Entry::Episode(0, 1)), "{context}");
        },
    );
}

#[test]
fn join_ambiguous_reused_publisher_id() {
    // A publisher id reused by two episodes is skipped; the title and day
    // still tell them apart, so each joins its own.
    let catalogue = vec![show(
        &[FEED],
        None,
        vec![
            episode_keys(
                Some("reused"),
                "https://kora-sim.invalid/a.mp3",
                "first",
                Some(5),
            ),
            episode_keys(
                Some("reused"),
                "https://kora-sim.invalid/b.mp3",
                "second",
                Some(6),
            ),
        ],
    )];
    fixture(
        "join_ambiguous_reused_publisher_id",
        catalogue,
        2,
        false,
        |world| {
            world.find(0, 0, 0);
            for (episode, audio) in ["c", "d"].iter().enumerate() {
                world.catalogue[0].episodes[episode].keys.enclosure =
                    FeedAddress::parse(&format!("https://cdn.kora-sim.invalid/{audio}.mp3"))
                        .unwrap();
            }
            world.find(1, 0, 0);
        },
        |_, whole, context| {
            assert!(whole.contains(&Entry::Episode(0, 0)), "{context}");
            assert!(whole.contains(&Entry::Episode(0, 1)), "{context}");
        },
    );
}

#[test]
fn join_ambiguous_private_addresses_without_guid() {
    let catalogue = vec![show(
        &[
            "https://kora-sim.invalid/show.xml?token=first",
            "https://kora-sim.invalid/show.xml?token=second",
        ],
        None,
        one_episode(),
    )];
    fixture(
        "join_ambiguous_private_addresses_without_guid",
        catalogue,
        2,
        true,
        |world| {
            world.find(0, 0, 0);
            world.find(1, 0, 1);
        },
        |_, whole, context| {
            assert!(!whole.contains(&Entry::Show(0)), "{context}");
            // The same episode details, but in shows that aren't joined.
            assert!(!whole.contains(&Entry::Episode(0, 0)), "{context}");
        },
    );
}

#[test]
fn join_ambiguous_alike_episodes_in_unjoined_shows() {
    // Two different shows whose episodes have identical details: each show
    // joins its own, and no episode crosses shows (P3 checks every pair).
    let alike = || one_episode();
    let catalogue = vec![
        show(&[FEED], None, alike()),
        show(&["https://kora-sim.invalid/other.xml"], None, alike()),
    ];
    fixture(
        "join_ambiguous_alike_episodes_in_unjoined_shows",
        catalogue,
        2,
        true,
        |world| {
            for device in 0..2 {
                world.find(device, 0, 0);
                world.find(device, 1, 0);
            }
        },
        |_, whole, context| {
            for entry in [
                Entry::Show(0),
                Entry::Show(1),
                Entry::Episode(0, 0),
                Entry::Episode(1, 0),
            ] {
                assert!(whole.contains(&entry), "{context}: {entry:?}");
            }
        },
    );
}
