//! The library's rules for shows, Up Next, played state and progress
//! (contracts/library-rules.md), one case per table row.

mod common;

use kora_library::change::{Change, Op};
use kora_library::listening::is_near_end;
use kora_library::model::{EpisodeId, ShowId, Status};
use kora_library::{IdSource, Library, LibraryError, MemoryStore};

use common::failing_store::FailingStore;
use common::{Counter, Feed, Item, address, rss};

type Lib = Library<FailingStore<MemoryStore>>;

fn library() -> Lib {
    Library::new(FailingStore::new(MemoryStore::new()))
}

const DAY: i64 = 86_400;

/// A feed with `count` dated episodes, one a day, newest first.
fn feed(title: &str, slug: &str, count: usize) -> Vec<u8> {
    let items = (0..count)
        .map(|n| {
            let mut item = Item::new(
                &format!("{slug}-{n}"),
                &format!("{title} episode {n}"),
                &format!("https://cdn.example.com/{slug}/{n}.mp3"),
                Some(1_700_000_000 + (count - n) as i64 * DAY),
            );
            item.duration_secs = Some(3_600);
            item
        })
        .collect();
    rss(&Feed::new(title, items))
}

fn add(library: &Lib, slug: &str, count: usize, ids: &mut Counter) -> ShowId {
    let url = format!("https://feeds.example.com/{slug}.xml");
    library
        .add_show(&address(&url), &feed(slug, slug, count), ids)
        .unwrap()
        .show
}

fn episodes(library: &Lib, show: ShowId) -> Vec<EpisodeId> {
    library
        .episodes(show)
        .unwrap()
        .into_iter()
        .map(|view| view.episode.id)
        .collect()
}

fn up_next(library: &Lib) -> Vec<EpisodeId> {
    library
        .up_next()
        .unwrap()
        .into_iter()
        .map(|view| view.episode.id)
        .collect()
}

fn counter(library: &Lib) -> u64 {
    use kora_library::store::LibraryStore;
    library.store().counter().unwrap()
}

/// Index strings of the queued entries, by episode.
fn indexes(library: &Lib) -> Vec<(EpisodeId, String)> {
    use kora_library::store::LibraryStore;
    library
        .store()
        .queue()
        .unwrap()
        .into_iter()
        .map(|entry| (entry.episode, entry.index().to_string()))
        .collect()
}

/// A library with one show of four episodes, A to D, newest first.
fn four() -> (Lib, [EpisodeId; 4]) {
    let library = library();
    let show = add(&library, "four", 4, &mut Counter::new(0));
    let ids = episodes(&library, show);
    (library, [ids[0], ids[1], ids[2], ids[3]])
}

fn assert_unchanged(library: &Lib, action: impl FnOnce(&Lib) -> Result<(), LibraryError>) {
    let commits = library.store().commits();
    action(library).unwrap();
    assert_eq!(library.store().commits(), commits, "a no-op committed");
}

#[test]
fn ids_come_from_the_caller() {
    let library = library();
    let mut ids = Counter::new(100);
    let show = add(&library, "one", 3, &mut ids);
    let mut seen = vec![*show.as_bytes()];
    let mut episode_ids: Vec<[u8; 16]> = episodes(&library, show)
        .iter()
        .map(|id| *id.as_bytes())
        .collect();
    episode_ids.sort();
    seen.extend(episode_ids);
    assert_eq!(seen, ids.issued, "the show first, then each episode");

    let opml = b"<opml version=\"2.0\"><body>\
        <outline text=\"Two\" xmlUrl=\"https://feeds.example.com/two.xml\"/>\
        </body></opml>";
    let mut more = Counter::new(200);
    let imported = library.import(opml, &mut more).unwrap();
    assert_eq!(
        imported.iter().map(|id| *id.as_bytes()).collect::<Vec<_>>(),
        more.issued
    );

    // No ID to give, an ID already in use, or the same ID twice: nothing
    // changes.
    let commits = library.store().commits();
    let shows = library.shows().unwrap();
    let mut empty = Counter::new(300);
    empty.limit = Some(2);
    let three = address("https://feeds.example.com/three.xml");
    assert_eq!(
        library.add_show(&three, &feed("three", "three", 3), &mut empty),
        Err(LibraryError::IdsUnavailable)
    );
    assert_eq!(
        library.add_show(&three, &feed("three", "three", 1), &mut Counter::new(100)),
        Err(LibraryError::IdInUse)
    );
    let mut same = || Some([7u8; 16]);
    let same: &mut dyn IdSource = &mut same;
    assert_eq!(
        library.add_show(&three, &feed("three", "three", 1), same),
        Err(LibraryError::IdInUse)
    );
    assert_eq!(library.store().commits(), commits);
    assert_eq!(library.shows().unwrap(), shows);
}

#[test]
fn equivalent_and_previous_addresses_are_one_show() {
    let library = library();
    let mut ids = Counter::new(0);
    let added = library
        .add_show(
            &address("http://feeds.example.com/one.xml"),
            &feed("One", "one", 2),
            &mut ids,
        )
        .unwrap();
    assert!(!added.already_present);
    assert_eq!(
        library.show(added.show).unwrap().address.expose_canonical(),
        "https://feeds.example.com/one.xml",
        "the secure address was read, so it is stored"
    );
    let commits = library.store().commits();
    for form in [
        "https://feeds.example.com/one.xml",
        "feed://feeds.example.com/one.xml",
        "https://FEEDS.example.com:443/one.xml/",
    ] {
        let again = library
            .add_show(&address(form), b"never read", &mut ids)
            .unwrap();
        assert_eq!(
            (again.show, again.already_present),
            (added.show, true),
            "{form}"
        );
        assert_eq!(library.find_show(&address(form)).unwrap(), Some(added.show));
    }
    assert_eq!(library.store().commits(), commits);

    // After a move, the old address still finds the show.
    let mut moved = Feed::new("One", Vec::new());
    moved.new_feed_url = Some("https://new.example.org/one.xml".into());
    let request = library.begin_refresh(added.show).unwrap();
    let follow_up = match library
        .complete_refresh(&request, &rss(&moved), &mut ids)
        .unwrap()
    {
        kora_library::refresh::RefreshOutcome::Updated { follow_up, .. } => follow_up.unwrap(),
        other => panic!("{other:?}"),
    };
    library
        .complete_refresh(&follow_up, &rss(&Feed::new("One", Vec::new())), &mut ids)
        .unwrap();
    let old = address("http://feeds.example.com/one.xml");
    let again = library.add_show(&old, b"never read", &mut ids).unwrap();
    assert_eq!((again.show, again.already_present), (added.show, true));
    assert_eq!(library.shows().unwrap().len(), 1);
    assert_eq!(library.find_show(&old).unwrap(), Some(added.show));
    assert_eq!(
        library.find_show(&address("https://other.example.com/one.xml")),
        Ok(None)
    );
}

#[test]
fn shows_and_episodes_are_ordered() {
    let library = library();
    let mut ids = Counter::new(0);
    for (slug, title) in [
        ("z", "zebra"),
        ("e", "Écoute"),
        ("a", "apple"),
        ("b", "  Banana  "),
        ("s1", "Same"),
        ("s2", "same"),
    ] {
        let url = format!("https://feeds.example.com/{slug}.xml");
        library
            .add_show(
                &address(&url),
                &rss(&Feed::new(title, Vec::new())),
                &mut ids,
            )
            .unwrap();
    }
    let titles: Vec<String> = library
        .shows()
        .unwrap()
        .into_iter()
        .map(|record| record.show.title)
        .collect();
    assert_eq!(
        titles,
        ["apple", "Banana", "Écoute", "Same", "same", "zebra"],
        "by folded title, then ID"
    );

    let item = |n: usize, published: Option<i64>| {
        Item::new(
            &format!("g{n}"),
            &format!("E{n}"),
            &format!("https://cdn.example.com/{n}.mp3"),
            published,
        )
    };
    let items = vec![
        item(0, None),
        item(1, Some(1_000 * DAY)),
        item(2, Some(1_002 * DAY)),
        item(3, None),
        item(4, Some(1_000 * DAY)),
        item(5, Some(1_001 * DAY)),
    ];
    let show = library
        .add_show(
            &address("https://feeds.example.com/order.xml"),
            &rss(&Feed::new("Order", items)),
            &mut ids,
        )
        .unwrap()
        .show;
    let titles: Vec<String> = library
        .episodes(show)
        .unwrap()
        .into_iter()
        .map(|view| view.episode.title)
        .collect();
    assert_eq!(
        titles,
        ["E2", "E5", "E1", "E4", "E0", "E3"],
        "newest first, then feed order, undated last"
    );
    assert_eq!(
        library.episodes(ShowId::from_bytes([9; 16])),
        Err(LibraryError::NotFound)
    );

    // Status and time left, in words for the apps (FR-005).
    let (library, [a, b, c, d]) = four();
    library.progress(b, 10_000).unwrap();
    library.progress(c, 10_001).unwrap();
    library.mark_played(d).unwrap();
    library.progress(a, 3_600_000).unwrap();
    let views: Vec<(Status, Option<u64>)> = [a, b, c, d]
        .iter()
        .map(|id| {
            let view = library.episode(*id).unwrap();
            (view.status, view.time_left_ms)
        })
        .collect();
    assert_eq!(
        views,
        [
            (Status::InProgress, None),
            (Status::Unplayed, Some(3_590_000)),
            (Status::InProgress, Some(3_589_999)),
            (Status::Played, Some(3_600_000)),
        ]
    );
}

#[test]
fn removing_a_show_removes_everything() {
    let library = library();
    let mut ids = Counter::new(0);
    let one = add(&library, "one", 3, &mut ids);
    let two = add(&library, "two", 2, &mut ids);
    let ones = episodes(&library, one);
    let twos = episodes(&library, two);
    library.add_to_end(ones[0]).unwrap();
    library.add_to_end(twos[0]).unwrap();
    library.add_to_end(ones[1]).unwrap();
    library.mark_played(ones[2]).unwrap();
    library.progress(ones[1], 60_000).unwrap();
    let before = counter(&library);

    library.remove_show(one).unwrap();
    assert_eq!(counter(&library), before + 1, "one Unsubscribe change");
    let shows: Vec<ShowId> = library
        .shows()
        .unwrap()
        .into_iter()
        .map(|record| record.show.id)
        .collect();
    assert_eq!(shows, [two]);
    assert_eq!(library.show(one), Err(LibraryError::NotFound));
    assert_eq!(library.episodes(one), Err(LibraryError::NotFound));
    for id in &ones {
        assert_eq!(library.episode(*id), Err(LibraryError::NotFound));
        assert_eq!(library.mark_played(*id), Err(LibraryError::NotFound));
    }
    assert_eq!(up_next(&library), [twos[0]]);
    assert_eq!(library.remove_show(one), Err(LibraryError::NotFound));

    // Adding the feed again makes a new show, with nothing carried over.
    let again = add(&library, "one", 3, &mut ids);
    assert_ne!(again, one);
    for view in library.episodes(again).unwrap() {
        assert!(!ones.contains(&view.episode.id));
        assert_eq!(
            (view.status, view.position_ms, view.queued),
            (Status::Unplayed, 0, false)
        );
    }
}

#[test]
fn queue_actions_table() {
    // Play next: first place; moves the episode if already queued.
    let (library, [a, b, c, d]) = four();
    library.play_next(a).unwrap();
    library.play_next(b).unwrap();
    assert_eq!(up_next(&library), [b, a]);
    library.add_to_end(c).unwrap();
    library.play_next(c).unwrap();
    assert_eq!(up_next(&library), [c, b, a]);
    assert_unchanged(&library, |library| library.play_next(c));

    // Add to end: last place; moves the episode if already queued.
    library.add_to_end(d).unwrap();
    library.add_to_end(c).unwrap();
    assert_eq!(up_next(&library), [b, a, d, c]);
    assert_unchanged(&library, |library| library.add_to_end(c));

    // Move before another entry, or to the end: only that entry's index
    // changes.
    let before = indexes(&library);
    library.move_in_up_next(c, Some(a)).unwrap();
    assert_eq!(up_next(&library), [b, c, a, d]);
    library.move_in_up_next(b, None).unwrap();
    assert_eq!(up_next(&library), [c, a, d, b]);
    let after = indexes(&library);
    for (episode, index) in &before {
        if *episode != b && *episode != c {
            assert!(
                after.contains(&(*episode, index.clone())),
                "{episode:?} moved"
            );
        }
    }
    assert_unchanged(&library, |library| library.move_in_up_next(b, None));
    assert_unchanged(&library, |library| library.move_in_up_next(a, Some(d)));
    assert_unchanged(&library, |library| library.move_in_up_next(a, Some(a)));

    // Remove: leaves the queue; played state and position unchanged.
    library.progress(a, 120_000).unwrap();
    library.remove_from_up_next(a).unwrap();
    assert_eq!(up_next(&library), [c, d, b]);
    let view = library.episode(a).unwrap();
    assert_eq!(
        (view.position_ms, view.status, view.queued),
        (120_000, Status::InProgress, false)
    );
    assert_unchanged(&library, |library| library.remove_from_up_next(a));

    // Missing episodes and entries.
    let missing = EpisodeId::from_bytes([9; 16]);
    assert_eq!(library.play_next(missing), Err(LibraryError::NotFound));
    assert_eq!(library.add_to_end(missing), Err(LibraryError::NotFound));
    assert_eq!(
        library.remove_from_up_next(missing),
        Err(LibraryError::NotFound)
    );
    assert_eq!(
        library.move_in_up_next(a, None),
        Err(LibraryError::NotFound)
    );
    assert_eq!(
        library.move_in_up_next(c, Some(a)),
        Err(LibraryError::NotFound)
    );
    assert_eq!(
        library.move_in_up_next(c, Some(missing)),
        Err(LibraryError::NotFound)
    );
    assert_eq!(up_next(&library), [c, d, b]);
}

#[test]
fn played_actions_table() {
    let (library, [a, b, _, _]) = four();
    library.add_to_end(a).unwrap();
    library.add_to_end(b).unwrap();
    library.progress(a, 600_000).unwrap();

    // Mark played: position unchanged, played, removed from Up Next.
    library.mark_played(a).unwrap();
    let view = library.episode(a).unwrap();
    assert_eq!(
        (view.position_ms, view.status, view.queued),
        (600_000, Status::Played, false)
    );
    assert_eq!(up_next(&library), [b]);
    assert_unchanged(&library, |library| library.mark_played(a));

    // Mark unplayed: position 0, not played, Up Next unchanged.
    library.play_next(a).unwrap();
    library.mark_unplayed(a).unwrap();
    let view = library.episode(a).unwrap();
    assert_eq!(
        (view.position_ms, view.status, view.queued),
        (0, Status::Unplayed, true)
    );
    assert_eq!(up_next(&library), [a, b]);
    assert_unchanged(&library, |library| library.mark_unplayed(a));
}

#[test]
fn refresh_and_import_leave_up_next_alone() {
    let library = library();
    let mut ids = Counter::new(0);
    let show = add(&library, "one", 4, &mut ids);
    let all = episodes(&library, show);
    library.add_to_end(all[2]).unwrap();
    library.add_to_end(all[0]).unwrap();
    library.play_next(all[3]).unwrap();
    library.mark_played(all[1]).unwrap();
    let queue = indexes(&library);
    let listening: Vec<_> = all.iter().map(|id| library.episode(*id).unwrap()).collect();

    // A refresh that edits, drops and adds episodes.
    let mut changed: Vec<Item> = (0..4)
        .map(|n| {
            Item::new(
                &format!("one-{n}"),
                &format!("Edited {n}"),
                &format!("https://cdn2.example.com/one/{n}.mp3"),
                Some(1_700_000_000 + (4 - n) as i64 * DAY),
            )
        })
        .collect();
    changed.remove(0);
    changed.push(Item::new(
        "fresh",
        "Fresh",
        "https://cdn.example.com/fresh.mp3",
        None,
    ));
    let request = library.begin_refresh(show).unwrap();
    library
        .complete_refresh(&request, &rss(&Feed::new("one", changed)), &mut ids)
        .unwrap();
    let opml = b"<opml version=\"2.0\"><body>\
        <outline text=\"Two\" xmlUrl=\"https://feeds.example.com/two.xml\"/>\
        <outline text=\"One\" xmlUrl=\"http://feeds.example.com/one.xml\"/>\
        </body></opml>";
    library.import(opml, &mut ids).unwrap();

    assert_eq!(indexes(&library), queue);
    for before in listening {
        let after = library.episode(before.episode.id).unwrap();
        assert_eq!(
            (after.status, after.position_ms, after.queued),
            (before.status, before.position_ms, before.queued)
        );
    }
}

#[test]
fn actions_produce_adr_013_operations() {
    let library = library();
    let mut ids = Counter::new(0);
    let show = add(&library, "one", 3, &mut ids);
    let [a, b, c] = episodes(&library, show)[..] else {
        panic!()
    };
    let other = add(&library, "two", 0, &mut ids);
    let request = library.begin_refresh(show).unwrap();
    let length = Some(3_600_000);

    type Action<'a> = Box<dyn Fn(&Lib) -> Result<(), LibraryError> + 'a>;
    let rows: Vec<(&str, Action, Vec<Op>)> = vec![
        (
            "play next",
            Box::new(|l| l.play_next(a)),
            vec![Op::QueueInsert {
                episode: a,
                index: String::new(),
            }],
        ),
        (
            "play next, queued",
            Box::new(|l| {
                l.add_to_end(b)?;
                l.play_next(b)
            }),
            vec![Op::QueueMove {
                episode: b,
                index: String::new(),
            }],
        ),
        (
            "add to end",
            Box::new(|l| l.add_to_end(c)),
            vec![Op::QueueInsert {
                episode: c,
                index: String::new(),
            }],
        ),
        (
            "add to end, queued",
            Box::new(|l| l.add_to_end(b)),
            vec![Op::QueueMove {
                episode: b,
                index: String::new(),
            }],
        ),
        (
            "reorder",
            Box::new(|l| l.move_in_up_next(b, Some(a))),
            vec![Op::QueueMove {
                episode: b,
                index: String::new(),
            }],
        ),
        (
            "remove from Up Next",
            Box::new(|l| l.remove_from_up_next(c)),
            vec![Op::QueueRemove { episode: c }],
        ),
        (
            "mark played, queued",
            Box::new(|l| l.mark_played(a)),
            vec![
                Op::MarkPlayed { episode: a },
                Op::QueueRemove { episode: a },
            ],
        ),
        (
            "mark unplayed",
            Box::new(|l| {
                l.progress(a, 5_000)?;
                l.mark_unplayed(a)
            }),
            vec![
                Op::MarkUnplayed { episode: a },
                Op::Seek {
                    episode: a,
                    position_ms: 0,
                },
            ],
        ),
        (
            "progress",
            Box::new(|l| l.progress(c, 90_000)),
            vec![Op::Advance {
                episode: c,
                position_ms: 90_000,
            }],
        ),
        (
            "seek",
            Box::new(|l| l.seek(c, 30_000)),
            vec![Op::Seek {
                episode: c,
                position_ms: 30_000,
            }],
        ),
        (
            "stop near the end, queued",
            Box::new(|l| l.stop(b, 3_590_000, length)),
            vec![
                Op::Advance {
                    episode: b,
                    position_ms: 3_590_000,
                },
                Op::MarkPlayed { episode: b },
                Op::QueueRemove { episode: b },
            ],
        ),
        (
            "finish",
            Box::new(|l| {
                l.add_to_end(c)?;
                l.finish(c, 3_600_000)
            }),
            vec![
                Op::Advance {
                    episode: c,
                    position_ms: 3_600_000,
                },
                Op::MarkPlayed { episode: c },
                Op::QueueRemove { episode: c },
            ],
        ),
        (
            "start a played episode",
            Box::new(|l| l.start(c).map(|_| ())),
            vec![
                Op::Seek {
                    episode: c,
                    position_ms: 0,
                },
                Op::MarkUnplayed { episode: c },
            ],
        ),
        (
            "remove a show",
            Box::new(|l| l.remove_show(other)),
            vec![Op::Unsubscribe { show: other }],
        ),
        (
            "refresh",
            Box::new(|l| {
                l.complete_refresh(&request, &feed("one", "one", 4), &mut Counter::new(1_000))?;
                Ok(())
            }),
            vec![],
        ),
    ];
    let first = library.store().committed();
    assert_eq!(
        first[0].changes,
        [Change {
            counter: 1,
            op: Op::Subscribe { show }
        }]
    );
    for (name, action, expected) in rows {
        let start = counter(&library);
        let commits = library.store().committed().len();
        action(&library).unwrap();
        let last = library.store().committed().pop().unwrap();
        let changes: Vec<Change> = library.store().committed()[commits..]
            .iter()
            .flat_map(|batch| batch.changes.clone())
            .collect();
        let changes = changes[changes.len() - expected.len()..].to_vec();
        let ops: Vec<Op> = changes
            .iter()
            .map(|change| match &change.op {
                Op::QueueInsert { episode, .. } => Op::QueueInsert {
                    episode: *episode,
                    index: String::new(),
                },
                Op::QueueMove { episode, .. } => Op::QueueMove {
                    episode: *episode,
                    index: String::new(),
                },
                op => op.clone(),
            })
            .collect();
        assert_eq!(ops, expected, "{name}");
        let counters: Vec<u64> = last.changes.iter().map(|change| change.counter).collect();
        let end = counter(&library);
        assert_eq!(
            counters,
            ((end + 1 - last.changes.len() as u64)..=end).collect::<Vec<_>>(),
            "{name}: counters rise by one per change"
        );
        assert_eq!(end, start + expected_total(&library, commits), "{name}");
    }
}

/// How many changes were committed since `commits` batches.
fn expected_total(library: &Lib, commits: usize) -> u64 {
    library.store().committed()[commits..]
        .iter()
        .map(|batch| batch.changes.len() as u64)
        .sum()
}

#[test]
fn progress_and_seek_table() {
    let (library, [a, _, _, _]) = four();
    let position = |library: &Lib| library.episode(a).unwrap().position_ms;

    // Progress to P: the larger of the current position and P.
    library.progress(a, 100_000).unwrap();
    assert_eq!(position(&library), 100_000);
    assert_unchanged(&library, |library| library.progress(a, 50_000));
    assert_eq!(position(&library), 100_000);

    // Seek to P, in either direction.
    library.seek(a, 20_000).unwrap();
    assert_eq!(position(&library), 20_000);
    library.progress(a, 30_000).unwrap();
    assert_eq!(
        position(&library),
        30_000,
        "furthest progress since the seek"
    );
    library.seek(a, 2_000_000).unwrap();
    assert_eq!(position(&library), 2_000_000);
    assert_unchanged(&library, |library| library.seek(a, 2_000_000));

    // Stop at P, not near the end: as progress; played and Up Next unchanged.
    library.add_to_end(a).unwrap();
    library.stop(a, 2_100_000, Some(3_600_000)).unwrap();
    let view = library.episode(a).unwrap();
    assert_eq!(
        (view.position_ms, view.status, view.queued),
        (2_100_000, Status::InProgress, true)
    );
    library.stop(a, 1_000, Some(3_600_000)).unwrap();
    assert_eq!(position(&library), 2_100_000);

    // Start, when not played: unchanged, and returned to the player.
    assert_unchanged(&library, |library| {
        assert_eq!(library.start(a)?, 2_100_000);
        Ok(())
    });

    let missing = EpisodeId::from_bytes([9; 16]);
    assert_eq!(library.progress(missing, 1), Err(LibraryError::NotFound));
    assert_eq!(library.seek(missing, 1), Err(LibraryError::NotFound));
    assert_eq!(library.stop(missing, 1, None), Err(LibraryError::NotFound));
    assert_eq!(library.finish(missing, 1), Err(LibraryError::NotFound));
    assert_eq!(library.start(missing), Err(LibraryError::NotFound));
}

#[test]
fn finishing_rule_table() {
    let minute = 60_000;
    for (position, length, finished) in [
        // A 60-minute episode finishes from 59:30.
        (59 * minute + 30_000, Some(60 * minute), true),
        (59 * minute + 29_999, Some(60 * minute), false),
        // A 4-minute one from 3:48.
        (3 * minute + 48_000, Some(4 * minute), true),
        (3 * minute + 47_999, Some(4 * minute), false),
        // Past the end still finishes.
        (5 * minute, Some(4 * minute), true),
        // An unknown length is never near the end.
        (u64::MAX, None, false),
        (0, Some(0), false),
    ] {
        assert_eq!(
            is_near_end(position, length),
            finished,
            "{position} of {length:?}"
        );

        let (library, [a, _, _, _]) = four();
        library.add_to_end(a).unwrap();
        library.stop(a, position, length).unwrap();
        let view = library.episode(a).unwrap();
        assert_eq!(
            view.status == Status::Played,
            finished,
            "{position} of {length:?}"
        );
        assert_eq!(view.queued, !finished, "{position} of {length:?}");
        assert_eq!(view.position_ms, position);
    }

    // Reach the end: as progress, played, and out of Up Next.
    let (library, [a, _, _, _]) = four();
    library.add_to_end(a).unwrap();
    library.finish(a, 60 * minute).unwrap();
    let view = library.episode(a).unwrap();
    assert_eq!(
        (view.position_ms, view.status, view.queued),
        (60 * minute, Status::Played, false)
    );
}

#[test]
fn starting_a_played_episode_begins_again() {
    let (library, [a, _, _, _]) = four();
    library.progress(a, 1_800_000).unwrap();
    library.mark_played(a).unwrap();
    library.play_next(a).unwrap();
    assert_eq!(library.start(a), Ok(0));
    let view = library.episode(a).unwrap();
    assert_eq!(
        (view.position_ms, view.status, view.queued),
        (0, Status::Unplayed, true)
    );
    assert_eq!(up_next(&library), [a]);

    // Played at 0: only the mark changes.
    library.mark_played(a).unwrap();
    library.play_next(a).unwrap();
    let before = counter(&library);
    assert_eq!(library.start(a), Ok(0));
    assert_eq!(counter(&library), before + 1);
    assert_eq!(library.episode(a).unwrap().status, Status::Unplayed);
}

#[test]
fn faults_while_planning_change_nothing_and_faults_while_committing_close_the_library() {
    use common::failing_store::Fault;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    let (library, [a, b, _, _]) = four();
    library.add_to_end(a).unwrap();
    let before = up_next(&library);
    library.store().inject(Fault::PanicInRead);
    assert!(catch_unwind(AssertUnwindSafe(|| library.add_to_end(b))).is_err());
    assert_eq!(
        up_next(&library),
        before,
        "a fault while planning changes nothing"
    );
    library.add_to_end(b).unwrap();
    assert_eq!(up_next(&library), [a, b], "and the next call works");

    library.store().inject(Fault::PanicInCommit);
    assert!(catch_unwind(AssertUnwindSafe(|| library.mark_played(a))).is_err());
    assert_eq!(library.shows(), Err(LibraryError::Unavailable));
    assert_eq!(library.up_next(), Err(LibraryError::Unavailable));
    assert_eq!(library.mark_unplayed(a), Err(LibraryError::Unavailable));
    assert_eq!(
        library.search("four").map(|_| ()),
        Err(LibraryError::Unavailable)
    );
}
