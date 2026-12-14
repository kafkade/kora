use std::collections::HashMap;
use std::path::{Path, PathBuf};

use kora_feed::feed::parse_feed_bytes;
use kora_feed::identity::{EpisodeId, EpisodeKeys, KnownEpisode, Reconciliation, reconcile};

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

fn case_dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/refresh")
        .join(name)
}

fn read(path: PathBuf) -> Vec<u8> {
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// A counter allocator, so IDs are predictable in tests.
fn counter(start: u128) -> impl FnMut() -> EpisodeId {
    let mut next = start;
    move || {
        next += 1;
        EpisodeId::from_bytes(next.to_be_bytes())
    }
}

struct Run {
    known: Vec<KnownEpisode>,
    titles: HashMap<EpisodeId, String>,
    result: Reconciliation,
}

fn run(name: &str) -> Run {
    let dir = case_dir(name);
    let (_, before) = parse_feed_bytes(&read(dir.join("before.xml"))).unwrap();
    let mut allocate = counter(0);
    let mut titles = HashMap::new();
    let known: Vec<KnownEpisode> = before
        .iter()
        .map(|episode| {
            let id = allocate();
            titles.insert(id, episode.title.clone());
            KnownEpisode {
                id,
                keys: EpisodeKeys::from_episode(episode),
            }
        })
        .collect();
    let snapshot = parse_feed_bytes(&read(dir.join("after.xml"))).unwrap();
    let result = reconcile(&known, snapshot, &mut counter(1_000));
    Run {
        known,
        titles,
        result,
    }
}

fn describe(run: &Run) -> Vec<String> {
    let mut lines = Vec::new();
    for matched in &run.result.matched {
        lines.push(format!(
            "matched {} -> {} ({:?})",
            run.titles[&matched.id], matched.episode.title, matched.tier
        ));
    }
    for new in &run.result.new {
        lines.push(format!("new {}", new.episode.title));
    }
    for id in &run.result.missing {
        lines.push(format!("missing {}", run.titles[id]));
    }
    if let Some(address) = &run.result.announced_address {
        lines.push(format!("announced {}", address.expose_canonical()));
    }
    lines
}

mod identity {
    use super::*;

    #[test]
    fn each_case_matches_its_expected_result() {
        for name in CASES {
            let expected = String::from_utf8(read(case_dir(name).join("expected.txt"))).unwrap();
            let expected: Vec<_> = expected.lines().map(str::to_string).collect();
            assert_eq!(describe(&run(name)), expected, "{name}");
        }
    }

    #[test]
    fn ids_come_only_from_the_allocator() {
        for name in CASES {
            let run = run(name);
            let known: Vec<_> = run.known.iter().map(|k| k.id).collect();
            for matched in &run.result.matched {
                assert!(
                    known.contains(&matched.id),
                    "{name}: matched ID must be a known ID"
                );
            }
            for (offset, new) in run.result.new.iter().enumerate() {
                let expected = EpisodeId::from_bytes((1_001 + offset as u128).to_be_bytes());
                assert_eq!(
                    new.id, expected,
                    "{name}: new IDs come from the allocator in order"
                );
            }
        }
    }
}

mod buckets {
    use super::*;

    #[test]
    fn every_input_lands_in_exactly_one_bucket() {
        for name in CASES {
            let run = run(name);
            let snapshot_len = parse_feed_bytes(&read(case_dir(name).join("after.xml")))
                .unwrap()
                .1
                .len();
            assert_eq!(
                run.result.matched.len() + run.result.new.len(),
                snapshot_len,
                "{name}"
            );
            assert_eq!(
                run.result.matched.len() + run.result.missing.len(),
                run.known.len(),
                "{name}"
            );
            let mut seen: Vec<_> = run.result.matched.iter().map(|m| m.id).collect();
            seen.extend(run.result.missing.iter().copied());
            seen.sort();
            seen.dedup();
            assert_eq!(
                seen.len(),
                run.known.len(),
                "{name}: no known episode twice or dropped"
            );
        }
    }

    #[test]
    fn nothing_is_deleted_and_moves_are_reported() {
        let removed = run("removed_episode");
        assert_eq!(removed.result.missing.len(), 1);
        let moved = run("new_feed_url");
        assert_eq!(
            moved
                .result
                .announced_address
                .as_ref()
                .map(|a| a.expose_canonical()),
            Some("https://new-home.example.org/feed.xml")
        );
    }
}

mod determinism {
    use super::*;

    #[test]
    fn same_inputs_give_the_same_output() {
        for name in CASES {
            assert_eq!(run(name).result, run(name).result, "{name}");
        }
    }
}
