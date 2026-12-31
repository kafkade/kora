//! `match_known` (spec 007 contracts/joining.md): ADR-009's tiers between two
//! devices' stored episodes, agreeing with `reconcile` on the same keys.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use kora_feed::address::FeedAddress;
use kora_feed::feed::parse_feed_bytes;
use kora_feed::identity::{EpisodeId, EpisodeKeys, KnownEpisode, match_known, reconcile};

const CASES: [&str; 10] = [
    "changed_enclosure",
    "edited_title",
    "reordered",
    "changed_guid",
    "no_guids",
    "no_guids_changed_enclosure_and_title",
    "duplicate_guids",
    "ambiguous_title_date",
    "removed_episode",
    "new_feed_url",
];

fn read(name: &str, file: &str) -> Vec<u8> {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/refresh")
        .join(name)
        .join(file);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn id(n: u128) -> EpisodeId {
    EpisodeId::from_bytes(n.to_be_bytes())
}

/// A feed's episodes as stored episodes, with ids from `start`.
fn known(bytes: &[u8], start: u128) -> Vec<KnownEpisode> {
    let (_, episodes) = parse_feed_bytes(bytes).expect("fixture parses");
    episodes
        .iter()
        .enumerate()
        .map(|(i, episode)| KnownEpisode {
            id: id(start + i as u128),
            keys: EpisodeKeys::from_episode(episode),
        })
        .collect()
}

#[test]
fn agrees_with_reconcile() {
    for case in CASES {
        let before = known(&read(case, "before.xml"), 1_000);
        let after_bytes = read(case, "after.xml");
        let after = known(&after_bytes, 2_000);
        let mut next = 9_000;
        let reconciled = reconcile(
            &before,
            parse_feed_bytes(&after_bytes).expect("fixture parses"),
            &mut || {
                next += 1;
                id(next)
            },
        );
        // reconcile reports matches in snapshot order; `after` holds the same
        // entries in the same order.
        let (_, entries) = parse_feed_bytes(&after_bytes).expect("fixture parses");
        let expected: BTreeSet<(EpisodeId, EpisodeId)> = reconciled
            .matched
            .iter()
            .map(|matched| {
                let index = entries
                    .iter()
                    .position(|entry| *entry == matched.episode)
                    .expect("a matched entry is in the snapshot");
                (matched.id, after[index].id)
            })
            .collect();
        let found: BTreeSet<_> = match_known(&before, &after).into_iter().collect();
        assert_eq!(found, expected, "{case}");
    }
}

#[test]
fn symmetric_and_one_to_one() {
    for case in CASES {
        let left = known(&read(case, "before.xml"), 1_000);
        let right = known(&read(case, "after.xml"), 2_000);
        let forward = match_known(&left, &right);
        let backward: BTreeSet<_> = match_known(&right, &left)
            .into_iter()
            .map(|(a, b)| (b, a))
            .collect();
        assert_eq!(
            forward.iter().copied().collect::<BTreeSet<_>>(),
            backward,
            "{case}"
        );
        let lefts: BTreeSet<_> = forward.iter().map(|(a, _)| *a).collect();
        let rights: BTreeSet<_> = forward.iter().map(|(_, b)| *b).collect();
        assert_eq!(lefts.len(), forward.len(), "{case}: a left id twice");
        assert_eq!(rights.len(), forward.len(), "{case}: a right id twice");
        // In `left`'s order.
        let order: Vec<_> = left
            .iter()
            .filter(|episode| lefts.contains(&episode.id))
            .map(|episode| episode.id)
            .collect();
        assert_eq!(
            forward.iter().map(|(a, _)| *a).collect::<Vec<_>>(),
            order,
            "{case}"
        );
    }
}

fn keys(guid: Option<&str>, audio: &str, title: &str, day: Option<i64>) -> EpisodeKeys {
    EpisodeKeys {
        publisher_id: guid.map(str::to_string),
        enclosure: FeedAddress::parse(audio).expect("address"),
        normalized_title: title.to_string(),
        published_day: day,
    }
}

#[test]
fn ambiguous_keys_match_nothing_at_their_tier() {
    let left = vec![
        KnownEpisode {
            id: id(1),
            keys: keys(None, "https://example.com/a.mp3", "twin", Some(10)),
        },
        KnownEpisode {
            id: id(2),
            keys: keys(None, "https://example.com/a.mp3", "twin", Some(10)),
        },
    ];
    let right = vec![KnownEpisode {
        id: id(3),
        keys: keys(None, "https://example.com/a.mp3", "twin", Some(10)),
    }];
    // Two candidates on the left at every tier: nothing matches.
    assert!(match_known(&left, &right).is_empty());
    assert!(match_known(&right, &left).is_empty());

    // A publisher id reused on one side is skipped; the audio address decides.
    let left = vec![
        KnownEpisode {
            id: id(1),
            keys: keys(Some("g"), "https://example.com/1.mp3", "one", Some(1)),
        },
        KnownEpisode {
            id: id(2),
            keys: keys(Some("g"), "https://example.com/2.mp3", "two", Some(2)),
        },
    ];
    let right = vec![KnownEpisode {
        id: id(3),
        keys: keys(Some("g"), "https://example.com/2.mp3", "two", Some(2)),
    }];
    assert_eq!(match_known(&left, &right), vec![(id(2), id(3))]);
}
