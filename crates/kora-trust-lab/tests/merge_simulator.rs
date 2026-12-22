//! Seeded merge simulator (SC-004, contracts/merge-rules.md "Properties").
//!
//! `KORA_MERGE_SEEDS` sets the number of runs (default 10,000);
//! `KORA_MERGE_SEED` replays one seed. A failure names its seed.

use std::collections::{BTreeMap, BTreeSet};

use kora_trust_lab::SecretKey;
use kora_trust_lab::envelope::{self, Kind};
use kora_trust_lab::merge::{Change, Clock, Op, Replica, SettingField, State, encode_changes};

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
