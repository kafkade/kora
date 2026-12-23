//! Merge rules, one case per Story 4 scenario (FR-016 to FR-018,
//! contracts/merge-rules.md "Rules").

use kora_trust_lab::merge::{Op, Replica, SettingField, between};

const SHOW: [u8; 16] = [0x10; 16];
const EP1: [u8; 16] = [0x21; 16];
const EP2: [u8; 16] = [0x22; 16];
const EP3: [u8; 16] = [0x23; 16];

fn devices() -> (Replica, Replica) {
    (Replica::new([0xA0; 16]), Replica::new([0xB0; 16]))
}

/// Delivers every change each replica has to the other, in both orders.
fn sync(a: &mut Replica, b: &mut Replica) {
    for change in a.log() {
        b.apply(&change);
    }
    for change in b.log() {
        a.apply(&change);
    }
    assert_eq!(a.state(), b.state(), "replicas diverged");
}

#[test]
fn merge_rules_progress() {
    // Offline to different positions: the furthest wins.
    let (mut a, mut b) = devices();
    a.make(Op::Advance {
        episode: EP1,
        position_ms: 600_000,
    });
    b.make(Op::Advance {
        episode: EP1,
        position_ms: 900_000,
    });
    sync(&mut a, &mut b);
    assert_eq!(a.state().progress[&EP1], 900_000);
    // A later explicit backward seek wins...
    a.make(Op::Seek {
        episode: EP1,
        position_ms: 120_000,
    });
    sync(&mut a, &mut b);
    assert_eq!(b.state().progress[&EP1], 120_000);
    // ...and advances after it count again.
    b.make(Op::Advance {
        episode: EP1,
        position_ms: 180_000,
    });
    sync(&mut a, &mut b);
    assert_eq!(a.state().progress[&EP1], 180_000);
    // A concurrent older advance doesn't undo the seek.
    let (mut c, mut d) = devices();
    let stale = d.make(Op::Advance {
        episode: EP2,
        position_ms: 999_000,
    });
    c.make(Op::Advance {
        episode: EP2,
        position_ms: 500_000,
    });
    c.make(Op::Seek {
        episode: EP2,
        position_ms: 100_000,
    });
    c.make(Op::Seek {
        episode: EP2,
        position_ms: 90_000,
    });
    c.apply(&stale);
    sync(&mut c, &mut d);
    assert!(c.clock_of(&stale) < c.latest_seek_clock(EP2).unwrap());
    assert_eq!(c.state().progress[&EP2], 90_000);
}

#[test]
fn merge_rules_played() {
    let (mut a, mut b) = devices();
    a.make(Op::MarkPlayed { episode: EP1 });
    sync(&mut a, &mut b);
    b.make(Op::MarkUnplayed { episode: EP1 });
    sync(&mut a, &mut b);
    assert_eq!(a.state().played.get(&EP1), Some(&false));
}

#[test]
fn merge_rules_queue() {
    let (mut a, mut b) = devices();
    a.make(Op::QueueInsert {
        episode: EP1,
        index: "m".into(),
    });
    sync(&mut a, &mut b);
    // A adds two; B concurrently moves EP1 and removes it.
    a.make(Op::QueueInsert {
        episode: EP2,
        index: "c".into(),
    });
    a.make(Op::QueueInsert {
        episode: EP3,
        index: "x".into(),
    });
    let old_move = b.make(Op::QueueMove {
        episode: EP1,
        index: "z".into(),
    });
    b.make(Op::QueueRemove { episode: EP1 });
    sync(&mut a, &mut b);
    assert_eq!(a.state().queue, vec![EP2, EP3]);
    // An older move arriving again doesn't revive the removal.
    a.apply(&old_move);
    assert_eq!(a.state().queue, vec![EP2, EP3]);
    // Moves reorder; no episode appears twice; ties break by episode ID.
    b.make(Op::QueueMove {
        episode: EP3,
        index: "a".into(),
    });
    b.make(Op::QueueInsert {
        episode: EP2,
        index: "a".into(),
    });
    sync(&mut a, &mut b);
    assert_eq!(a.state().queue, vec![EP2, EP3]);
    // Fractional indexes fit between neighbours.
    let cases = [
        (None, None),
        (Some("b"), Some("c")),
        (Some("az"), None),
        (None, Some("b")),
        (None, Some("ab")),
        (Some("m"), Some("mb")),
        (Some("mz"), Some("n")),
    ];
    for (low, high) in cases {
        let middle = between(low, high);
        assert!(!middle.ends_with('a'), "{middle}");
        assert!(low.is_none_or(|l| l < middle.as_str()), "{low:?} {middle}");
        assert!(
            high.is_none_or(|h| middle.as_str() < h),
            "{high:?} {middle}"
        );
    }
    // Repeated insertion at the front and between neighbours stays ordered.
    let mut indexes = vec![between(None, None)];
    for step in 0..200 {
        let next = if step % 2 == 0 {
            between(None, Some(&indexes[0]))
        } else {
            between(Some(&indexes[0]), Some(&indexes[1]))
        };
        indexes.push(next);
        indexes.sort();
        assert!(indexes.windows(2).all(|w| w[0] < w[1]));
    }
}

#[test]
fn merge_rules_subscription() {
    let (mut a, mut b) = devices();
    a.make(Op::Subscribe { show: SHOW });
    sync(&mut a, &mut b);
    // Removed on A while its settings change on B: removal holds, settings
    // are kept, and re-subscribing creates no duplicate.
    a.make(Op::Unsubscribe { show: SHOW });
    b.make(Op::SetShowSetting {
        show: SHOW,
        field: SettingField::PlaybackSpeedPercent,
        value: 150,
    });
    sync(&mut a, &mut b);
    assert!(a.state().subscriptions.is_empty());
    a.make(Op::Subscribe { show: SHOW });
    b.make(Op::Subscribe { show: SHOW });
    sync(&mut a, &mut b);
    assert_eq!(a.state().subscriptions.len(), 1);
    assert_eq!(
        a.state().settings[&(SHOW, SettingField::PlaybackSpeedPercent)],
        150
    );
}

#[test]
fn merge_rules_settings() {
    let (mut a, mut b) = devices();
    a.make(Op::SetShowSetting {
        show: SHOW,
        field: SettingField::PlaybackSpeedPercent,
        value: 120,
    });
    b.make(Op::SetShowSetting {
        show: SHOW,
        field: SettingField::SkipStartSeconds,
        value: 30,
    });
    sync(&mut a, &mut b);
    b.make(Op::SetShowSetting {
        show: SHOW,
        field: SettingField::PlaybackSpeedPercent,
        value: 100,
    });
    sync(&mut a, &mut b);
    let settings = a.state().settings;
    assert_eq!(settings[&(SHOW, SettingField::PlaybackSpeedPercent)], 100);
    assert_eq!(settings[&(SHOW, SettingField::SkipStartSeconds)], 30);
}

#[test]
fn merge_rules_duplicates() {
    let (mut a, mut b) = devices();
    let change = a.make(Op::Advance {
        episode: EP1,
        position_ms: 1_000,
    });
    let insert = a.make(Op::QueueInsert {
        episode: EP1,
        index: "m".into(),
    });
    sync(&mut a, &mut b);
    let before = b.state();
    for _ in 0..3 {
        assert!(!b.apply(&change));
        assert!(!b.apply(&insert));
    }
    assert_eq!(b.state(), before);
}

#[test]
fn merge_rules_no_autoplay() {
    let (mut a, mut b) = devices();
    a.play(EP1);
    a.make(Op::Advance {
        episode: EP1,
        position_ms: 42_000,
    });
    sync(&mut a, &mut b);
    assert!(a.is_playing());
    assert!(!b.is_playing(), "synced progress started playback");
    assert_eq!(b.state().progress[&EP1], 42_000);
}

#[test]
fn merge_rules_ignore_wall_time() {
    // B's wall clock is days behind and A's days ahead. Wall-clock "latest
    // write" would let A's earlier edit win; the Lamport order follows what
    // each device had seen, so B's later edit wins on both.
    for skew_days in [-3_i64, 0, 3] {
        let (mut a, mut b) = devices();
        a.set_wall_clock_offset_ms(skew_days * 86_400_000);
        b.set_wall_clock_offset_ms(-skew_days * 86_400_000);
        a.make(Op::MarkPlayed { episode: EP1 });
        a.make(Op::Seek {
            episode: EP1,
            position_ms: 300_000,
        });
        sync(&mut a, &mut b);
        b.make(Op::MarkUnplayed { episode: EP1 });
        b.make(Op::Seek {
            episode: EP1,
            position_ms: 60_000,
        });
        sync(&mut a, &mut b);
        assert_eq!(a.state().played.get(&EP1), Some(&false), "{skew_days}");
        assert_eq!(a.state().progress[&EP1], 60_000, "{skew_days}");
    }
}
