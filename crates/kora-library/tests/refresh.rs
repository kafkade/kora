//! Refresh (contracts/library-rules.md § Refresh): identity is kept, listening
//! state is never touched, failures change only the reason, and announced
//! addresses move a show at most once per refresh.

mod common;

use std::collections::HashMap;

use kora_library::model::{EpisodeId, FailureReason, LastRefresh, ShowId, Status};
use kora_library::refresh::{RefreshOutcome, RefreshRequest, RequestKind};
use kora_library::store::{EpisodeRecord, LibraryStore};
use kora_library::{Library, MemoryStore};

use common::failing_store::FailingStore;
use common::{Counter, Feed, Item, address, fixture, fixtures, rss};

type Lib = Library<FailingStore<MemoryStore>>;

fn library() -> Lib {
    Library::new(FailingStore::new(MemoryStore::new()))
}

fn item(n: usize) -> Item {
    let mut item = Item::new(
        &format!("g{n}"),
        &format!("Episode {n}"),
        &format!("https://cdn.example.com/{n}.mp3"),
        Some(1_700_000_000 + n as i64 * 86_400),
    );
    item.duration_secs = Some(1_800);
    item
}

fn show_feed(items: Vec<Item>) -> Feed {
    let mut feed = Feed::new("Show", items);
    feed.description = "About the show".into();
    feed
}

fn add(library: &Lib, url: &str, feed: &Feed, ids: &mut Counter) -> ShowId {
    library
        .add_show(&address(url), &rss(feed), ids)
        .unwrap()
        .show
}

fn refresh(library: &Lib, show: ShowId, feed: &[u8], ids: &mut Counter) -> RefreshOutcome {
    let request = library.begin_refresh(show).unwrap();
    library.complete_refresh(&request, feed, ids).unwrap()
}

/// Every episode's listening state and Up Next entry, as the store holds it.
fn listening(library: &Lib, show: ShowId) -> HashMap<EpisodeId, EpisodeRecord> {
    library
        .store()
        .episodes(show)
        .unwrap()
        .into_iter()
        .map(|record| (record.episode.id, record))
        .collect()
}

/// Give each episode different listening state: progress, played and queued.
fn listen_to_everything(library: &Lib, show: ShowId) {
    for (n, view) in library.episodes(show).unwrap().into_iter().enumerate() {
        let id = view.episode.id;
        library.progress(id, (n as u64 + 1) * 20_000).unwrap();
        if n % 2 == 0 {
            library.add_to_end(id).unwrap();
        }
        if n % 3 == 0 {
            library.mark_played(id).unwrap();
        }
        if n % 4 == 1 {
            library.seek(id, 5_000).unwrap();
        }
    }
}

fn same_listening(before: &EpisodeRecord, after: &EpisodeRecord) -> bool {
    before.listening == after.listening && before.queue == after.queue
}

#[test]
fn refresh_never_touches_listening_state() {
    let library = library();
    let mut ids = Counter::new(0);
    let show = add(
        &library,
        "https://feeds.example.com/show.xml",
        &show_feed((0..6).map(item).collect()),
        &mut ids,
    );
    listen_to_everything(&library, show);
    let before = listening(&library, show);
    let queue = library.store().queue().unwrap();
    let counter = library.store().counter().unwrap();

    let mut items: Vec<Item> = (1..8).map(item).collect();
    items[0].title.push_str(" (edited)");
    items[1].audio = "https://cdn2.example.com/moved.mp3".into();
    items[2].guid = None;
    items[3].duration_secs = Some(10);
    items.reverse();
    refresh(&library, show, &rss(&show_feed(items)), &mut ids);

    let after = listening(&library, show);
    for (id, record) in &before {
        assert!(same_listening(record, &after[id]), "{id:?}");
    }
    assert_eq!(library.store().queue().unwrap(), queue);
    assert_eq!(
        library.store().counter().unwrap(),
        counter,
        "no listener operations"
    );
    for (id, record) in &after {
        if !before.contains_key(id) {
            assert_eq!(record.listening, Default::default());
            assert!(!record.is_queued());
        }
    }
}

/// kora-feed's expected result for one refresh fixture.
#[derive(Default)]
struct Expected {
    matched: Vec<(String, String)>,
    new: Vec<String>,
    missing: Vec<String>,
    announced: Option<String>,
}

fn expected(name: &str) -> Expected {
    let text = String::from_utf8(fixture(&format!("refresh/{name}/expected.txt"))).unwrap();
    let mut expected = Expected::default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("matched ") {
            let (before, after) = rest.split_once(" -> ").unwrap();
            let after = after.rsplit_once(" (").unwrap().0;
            expected
                .matched
                .push((before.to_string(), after.to_string()));
        } else if let Some(title) = line.strip_prefix("new ") {
            expected.new.push(title.to_string());
        } else if let Some(title) = line.strip_prefix("missing ") {
            expected.missing.push(title.to_string());
        } else if let Some(url) = line.strip_prefix("announced ") {
            expected.announced = Some(url.to_string());
        }
    }
    expected
}

#[test]
fn refresh_fixtures_keep_identity_and_state() {
    let mut names: Vec<String> = std::fs::read_dir(fixtures().join("refresh"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names.len(), 10, "every pair in kora-feed's fixtures");
    for name in names {
        let library = library();
        let mut ids = Counter::new(0);
        let url = address("https://feeds.example.com/refresh.xml");
        let before_bytes = fixture(&format!("refresh/{name}/before.xml"));
        let show = library
            .add_show(&url, &before_bytes, &mut ids)
            .unwrap()
            .show;
        listen_to_everything(&library, show);
        let before = listening(&library, show);
        let titles: HashMap<EpisodeId, String> = before
            .iter()
            .map(|(id, record)| (*id, record.episode.title.clone()))
            .collect();

        let after_bytes = fixture(&format!("refresh/{name}/after.xml"));
        let outcome = refresh(&library, show, &after_bytes, &mut ids);
        let expected = expected(&name);
        let after = listening(&library, show);

        let RefreshOutcome::Updated {
            new_episodes,
            follow_up,
        } = outcome
        else {
            panic!("{name}: {outcome:?}");
        };
        assert_eq!(new_episodes, expected.new.len(), "{name}");
        assert_eq!(
            follow_up.map(|request| request.url.expose_canonical().to_string()),
            expected.announced,
            "{name}"
        );
        // Every stored episode keeps its ID and listening state.
        for (id, record) in &before {
            assert!(same_listening(record, &after[id]), "{name}: {id:?}");
        }
        for (old, new) in &expected.matched {
            let kept = before
                .keys()
                .filter(|id| &titles[*id] == old)
                .any(|id| after[id].episode.title == *new && after[id].episode.in_feed);
            assert!(kept, "{name}: {old} should be matched to {new}");
        }
        let mut missing: Vec<String> = after
            .values()
            .filter(|record| !record.episode.in_feed)
            .map(|record| titles[&record.episode.id].clone())
            .collect();
        missing.sort();
        let mut want = expected.missing.clone();
        want.sort();
        assert_eq!(missing, want, "{name}: missing episodes stay");
        let mut new: Vec<String> = after
            .values()
            .filter(|record| !before.contains_key(&record.episode.id))
            .inspect(|record| {
                assert_eq!(record.listening, Default::default(), "{name}");
                assert!(!record.is_queued(), "{name}");
            })
            .map(|record| record.episode.title.clone())
            .collect();
        new.sort();
        let mut want = expected.new.clone();
        want.sort();
        assert_eq!(new, want, "{name}: new episodes are unplayed");
    }
}

#[test]
fn unchanged_feed_writes_nothing() {
    let library = library();
    let mut ids = Counter::new(0);
    let feed = show_feed((0..5).map(item).collect());
    let show = add(
        &library,
        "https://feeds.example.com/show.xml",
        &feed,
        &mut ids,
    );
    listen_to_everything(&library, show);
    let commits = library.store().commits();
    let outcome = refresh(&library, show, &rss(&feed), &mut ids);
    assert_eq!(
        outcome,
        RefreshOutcome::Updated {
            new_episodes: 0,
            follow_up: None
        }
    );
    assert_eq!(
        library.store().commits(),
        commits,
        "the same feed writes nothing"
    );

    let mut changed = feed.clone();
    changed.items[2].title.push('!');
    refresh(&library, show, &rss(&changed), &mut ids);
    let batch = library.store().committed().pop().unwrap();
    assert_eq!(batch.write_episodes.len(), 1, "only rows that differ");
    assert!(batch.write_shows.is_empty() && batch.changes.is_empty());
    let commits = library.store().commits();
    refresh(&library, show, &rss(&changed), &mut ids);
    assert_eq!(library.store().commits(), commits);
}

#[test]
fn missing_episodes_stay_and_return() {
    let library = library();
    let mut ids = Counter::new(0);
    let feed = show_feed((0..3).map(item).collect());
    let show = add(
        &library,
        "https://feeds.example.com/show.xml",
        &feed,
        &mut ids,
    );
    listen_to_everything(&library, show);
    let before = listening(&library, show);

    let mut fewer = feed.clone();
    let gone = fewer.items.remove(1);
    refresh(&library, show, &rss(&fewer), &mut ids);
    let views = library.episodes(show).unwrap();
    assert_eq!(views.len(), 3, "a missing episode stays");
    let missing = views
        .iter()
        .find(|view| view.episode.title == gone.title)
        .unwrap();
    assert!(!missing.episode.in_feed);
    assert!(same_listening(
        &before[&missing.episode.id],
        &listening(&library, show)[&missing.episode.id]
    ));

    refresh(&library, show, &rss(&feed), &mut ids);
    let after = listening(&library, show);
    assert_eq!(after.len(), 3, "it returns as the same episode");
    assert!(after.values().all(|record| record.episode.in_feed));
    for (id, record) in &before {
        assert!(same_listening(record, &after[id]));
    }
}

#[test]
fn failed_refresh_changes_only_the_reason() {
    let library = library();
    let mut ids = Counter::new(0);
    let show = add(
        &library,
        "https://feeds.example.com/show.xml",
        &show_feed((0..3).map(item).collect()),
        &mut ids,
    );
    listen_to_everything(&library, show);
    let show_before = library.show(show).unwrap();
    let before = listening(&library, show);
    let counter = library.store().counter().unwrap();

    let request = library.begin_refresh(show).unwrap();
    for (bytes, reason) in [
        (None, FailureReason::HttpStatus(503)),
        (Some(&b"<html>gateway</html>"[..]), FailureReason::Malformed),
        (None, FailureReason::Offline),
    ] {
        let outcome = match bytes {
            Some(bytes) => library.complete_refresh(&request, bytes, &mut ids),
            None => library.fail_refresh(&request, reason),
        };
        assert_eq!(outcome, Ok(RefreshOutcome::Failed(reason)));
        let show_after = library.show(show).unwrap();
        assert_eq!(show_after.last_refresh, LastRefresh::Failed(reason));
        assert_eq!(
            kora_library::model::Show {
                last_refresh: show_before.last_refresh,
                ..show_after
            },
            show_before,
            "nothing but the reason changes"
        );
        assert_eq!(listening(&library, show), before);
        assert_eq!(library.store().counter().unwrap(), counter);
    }
    let commits = library.store().commits();
    library
        .fail_refresh(&request, FailureReason::Offline)
        .unwrap();
    assert_eq!(library.store().commits(), commits, "the same reason again");
    assert_eq!(
        std::mem::size_of::<FailureReason>(),
        4,
        "a category and a status"
    );
}

#[test]
fn late_refresh_cannot_restore_a_show() {
    let library = library();
    let mut ids = Counter::new(0);
    let feed = show_feed((0..2).map(item).collect());
    let show = add(
        &library,
        "https://feeds.example.com/show.xml",
        &feed,
        &mut ids,
    );
    let request = library.begin_refresh(show).unwrap();
    library.remove_show(show).unwrap();
    let commits = library.store().commits();
    assert_eq!(
        library.complete_refresh(&request, &rss(&feed), &mut ids),
        Ok(RefreshOutcome::Discarded)
    );
    assert_eq!(
        library.fail_refresh(&request, FailureReason::TimedOut),
        Ok(RefreshOutcome::Discarded)
    );
    assert!(library.shows().unwrap().is_empty());
    assert_eq!(library.store().commits(), commits);

    // Adding the feed again doesn't revive it through the old request.
    let again = add(
        &library,
        "https://feeds.example.com/show.xml",
        &feed,
        &mut ids,
    );
    assert_ne!(again, show);
    assert_eq!(
        library.complete_refresh(&request, &rss(&feed), &mut ids),
        Ok(RefreshOutcome::Discarded)
    );
    assert_eq!(library.shows().unwrap().len(), 1);
}

/// Two shows: A at `a.example.com`, B at `b.example.com`, each with two
/// episodes, the first queued and half heard.
struct Two {
    library: Lib,
    ids: Counter,
    a: ShowId,
    b: ShowId,
    feed: Feed,
}

fn two() -> Two {
    let library = library();
    let mut ids = Counter::new(0);
    let feed = show_feed((0..2).map(item).collect());
    let a = add(&library, "http://a.example.com/feed.xml", &feed, &mut ids);
    let b = add(
        &library,
        "https://b.example.com/feed.xml",
        &show_feed(vec![item(9)]),
        &mut ids,
    );
    let first = library.episodes(a).unwrap()[0].episode.id;
    library.add_to_end(first).unwrap();
    library.progress(first, 900_000).unwrap();
    Two {
        library,
        ids,
        a,
        b,
        feed,
    }
}

fn announcing(feed: &Feed, url: &str) -> Vec<u8> {
    let mut feed = feed.clone();
    feed.new_feed_url = Some(url.to_string());
    rss(&feed)
}

fn follow_up(outcome: RefreshOutcome) -> Option<RefreshRequest> {
    match outcome {
        RefreshOutcome::Updated { follow_up, .. } => follow_up,
        other => panic!("{other:?}"),
    }
}

fn canonical(library: &Lib, show: ShowId) -> (String, Vec<String>) {
    let show = library.show(show).unwrap();
    (
        show.address.expose_canonical().to_string(),
        show.previous_addresses
            .iter()
            .map(|a| a.expose_canonical().to_string())
            .collect(),
    )
}

/// One case per row of contracts/library-rules.md § Refresh.
#[test]
fn announced_address_table() {
    type Case = fn(&mut Two);
    let rows: [(&str, Case); 13] = [
        ("request for a removed show", |t| {
            let request = t.library.begin_refresh(t.a).unwrap();
            t.library.remove_show(t.a).unwrap();
            let outcome = t
                .library
                .complete_refresh(&request, &rss(&t.feed), &mut t.ids);
            assert_eq!(outcome, Ok(RefreshOutcome::Discarded));
        }),
        ("request for an address no longer current", |t| {
            let request = t.library.begin_refresh(t.a).unwrap();
            let moving = announcing(&t.feed, "https://new.example.org/a.xml");
            let next = follow_up(
                t.library
                    .complete_refresh(&request, &moving, &mut t.ids)
                    .unwrap(),
            );
            t.library
                .complete_refresh(&next.unwrap(), &rss(&t.feed), &mut t.ids)
                .unwrap();
            let before = canonical(&t.library, t.a);
            let outcome = t
                .library
                .complete_refresh(&request, &rss(&t.feed), &mut t.ids);
            assert_eq!(outcome, Ok(RefreshOutcome::Discarded));
            assert_eq!(canonical(&t.library, t.a), before);
        }),
        ("unreadable feed, or a retrieval failure", |t| {
            let request = t.library.begin_refresh(t.a).unwrap();
            let before = t.library.episodes(t.a).unwrap();
            let outcome = t
                .library
                .complete_refresh(&request, b"{}", &mut t.ids)
                .unwrap();
            assert_eq!(outcome, RefreshOutcome::Failed(FailureReason::Malformed));
            let outcome = t
                .library
                .fail_refresh(&request, FailureReason::Unreachable)
                .unwrap();
            assert_eq!(outcome, RefreshOutcome::Failed(FailureReason::Unreachable));
            let show = t.library.show(t.a).unwrap();
            assert_eq!(
                show.last_refresh,
                LastRefresh::Failed(FailureReason::Unreachable)
            );
            assert_eq!(t.library.episodes(t.a).unwrap(), before);
            assert_eq!(
                show.address.expose_canonical(),
                "https://a.example.com/feed.xml",
                "the secure address was read when the show was added"
            );
        }),
        ("readable feed, matched episode", |t| {
            let before = t.library.episodes(t.a).unwrap();
            let mut feed = t.feed.clone();
            feed.items[1].title = "Renamed".into();
            feed.items[1].audio = "https://cdn2.example.com/new.mp3".into();
            feed.items[1].duration_secs = Some(99);
            refresh(&t.library, t.a, &rss(&feed), &mut t.ids);
            let after = t.library.episodes(t.a).unwrap();
            let renamed = after.iter().find(|v| v.episode.title == "Renamed").unwrap();
            let original = before
                .iter()
                .find(|v| v.episode.id == renamed.episode.id)
                .unwrap();
            assert_eq!(
                renamed.episode.audio.expose_canonical(),
                "https://cdn2.example.com/new.mp3"
            );
            assert_eq!(renamed.episode.keys.enclosure, renamed.episode.audio);
            assert_eq!(renamed.episode.duration_secs, Some(99));
            assert_eq!(
                (renamed.position_ms, renamed.queued, renamed.status),
                (original.position_ms, original.queued, original.status)
            );
        }),
        ("readable feed, unmatched entry", |t| {
            let mut feed = t.feed.clone();
            feed.items.push(item(5));
            let outcome = refresh(&t.library, t.a, &rss(&feed), &mut t.ids);
            assert_eq!(
                outcome,
                RefreshOutcome::Updated {
                    new_episodes: 1,
                    follow_up: None
                }
            );
            let new = t.library.episodes(t.a).unwrap()[0].clone();
            assert_eq!(new.episode.title, "Episode 5");
            assert_eq!(
                (new.status, new.position_ms, new.queued),
                (Status::Unplayed, 0, false)
            );
        }),
        ("readable feed, stored episode not listed", |t| {
            let mut feed = t.feed.clone();
            feed.items.remove(0);
            refresh(&t.library, t.a, &rss(&feed), &mut t.ids);
            let gone = t.library.episodes(t.a).unwrap();
            assert_eq!(gone.iter().filter(|v| !v.episode.in_feed).count(), 1);
        }),
        ("same feed again", |t| {
            refresh(&t.library, t.a, &rss(&t.feed), &mut t.ids);
            let commits = t.library.store().commits();
            refresh(&t.library, t.a, &rss(&t.feed), &mut t.ids);
            assert_eq!(t.library.store().commits(), commits);
        }),
        ("new address announced, unused by another show", |t| {
            let outcome = refresh(
                &t.library,
                t.a,
                &announcing(&t.feed, "http://new.example.org/a.xml"),
                &mut t.ids,
            );
            let request = follow_up(outcome).unwrap();
            assert_eq!(request.kind, RequestKind::Announced);
            assert_eq!(
                request.url.expose_canonical(),
                "https://new.example.org/a.xml"
            );
            assert_eq!(
                canonical(&t.library, t.a).0,
                "https://a.example.com/feed.xml",
                "not moved yet"
            );
        }),
        (
            "new address announced, used by another show or equal to the current one",
            |t| {
                for url in [
                    "https://b.example.com/feed.xml",
                    "http://a.example.com/feed.xml/",
                ] {
                    let outcome = refresh(&t.library, t.a, &announcing(&t.feed, url), &mut t.ids);
                    assert_eq!(follow_up(outcome), None, "{url}");
                }
                // Another show taking the address before the follow-up completes.
                let request = follow_up(refresh(
                    &t.library,
                    t.b,
                    &announcing(&t.feed, "https://new.example.org/a.xml"),
                    &mut t.ids,
                ))
                .unwrap();
                let opml = b"<opml version=\"2.0\"><body>\
                <outline text=\"New\" xmlUrl=\"https://new.example.org/a.xml\"/></body></opml>";
                t.library.import(opml, &mut t.ids).unwrap();
                let outcome = t
                    .library
                    .complete_refresh(&request, &rss(&t.feed), &mut t.ids);
                assert_eq!(outcome, Ok(RefreshOutcome::Discarded));
                assert_eq!(
                    canonical(&t.library, t.b).0,
                    "https://b.example.com/feed.xml"
                );
            },
        ),
        ("readable feed from the announced address", |t| {
            let before = t.library.episodes(t.a).unwrap();
            let request = follow_up(refresh(
                &t.library,
                t.a,
                &announcing(&t.feed, "https://new.example.org/a.xml"),
                &mut t.ids,
            ))
            .unwrap();
            let mut moved = t.feed.clone();
            moved.title = "Show, moved".into();
            let outcome = t
                .library
                .complete_refresh(&request, &rss(&moved), &mut t.ids);
            assert_eq!(
                outcome,
                Ok(RefreshOutcome::Updated {
                    new_episodes: 0,
                    follow_up: None
                })
            );
            assert_eq!(
                canonical(&t.library, t.a),
                (
                    "https://new.example.org/a.xml".to_string(),
                    vec!["https://a.example.com/feed.xml".to_string()]
                )
            );
            let after = t.library.episodes(t.a).unwrap();
            assert_eq!(after, before, "episodes matched, state kept");
            assert_eq!(t.library.show(t.a).unwrap().title, "Show, moved");
            assert_eq!(t.library.begin_refresh(t.a).unwrap().url, request.url);
        }),
        (
            "readable feed from the announced address that announces another",
            |t| {
                let request = follow_up(refresh(
                    &t.library,
                    t.a,
                    &announcing(&t.feed, "https://new.example.org/a.xml"),
                    &mut t.ids,
                ))
                .unwrap();
                let onward = announcing(&t.feed, "https://third.example.net/a.xml");
                let outcome = t
                    .library
                    .complete_refresh(&request, &onward, &mut t.ids)
                    .unwrap();
                assert_eq!(follow_up(outcome), None, "one move per refresh");
                assert_eq!(
                    canonical(&t.library, t.a).0,
                    "https://new.example.org/a.xml"
                );
                let next = follow_up(refresh(&t.library, t.a, &onward, &mut t.ids)).unwrap();
                assert_eq!(
                    next.url.expose_canonical(),
                    "https://third.example.net/a.xml"
                );
            },
        ),
        ("unreadable feed at the announced address", |t| {
            let request = follow_up(refresh(
                &t.library,
                t.a,
                &announcing(&t.feed, "https://new.example.org/a.xml"),
                &mut t.ids,
            ))
            .unwrap();
            let show = t.library.show(t.a).unwrap();
            let commits = t.library.store().commits();
            let outcome = t.library.complete_refresh(&request, b"nope", &mut t.ids);
            assert_eq!(
                outcome,
                Ok(RefreshOutcome::Failed(FailureReason::Malformed))
            );
            let outcome = t
                .library
                .fail_refresh(&request, FailureReason::HttpStatus(404));
            assert_eq!(
                outcome,
                Ok(RefreshOutcome::Failed(FailureReason::HttpStatus(404)))
            );
            assert_eq!(t.library.show(t.a).unwrap(), show);
            assert_eq!(t.library.store().commits(), commits);
        }),
        (
            "an address stored as http is replaced once its https form was read",
            |t| {
                let opml = b"<opml version=\"2.0\"><body>\
                <outline text=\"Plain\" xmlUrl=\"http://plain.example.com/feed.xml\"/></body></opml>";
                let plain = t.library.import(opml, &mut t.ids).unwrap()[0];
                let request = t.library.begin_refresh(plain).unwrap();
                assert_eq!(
                    request.url.expose_canonical(),
                    "https://plain.example.com/feed.xml"
                );
                t.library
                    .fail_refresh(&request, FailureReason::Unreachable)
                    .unwrap();
                assert_eq!(
                    canonical(&t.library, plain).0,
                    "http://plain.example.com/feed.xml"
                );
                t.library
                    .complete_refresh(&request, &rss(&t.feed), &mut t.ids)
                    .unwrap();
                assert_eq!(
                    canonical(&t.library, plain).0,
                    "https://plain.example.com/feed.xml"
                );
                assert!(canonical(&t.library, plain).1.is_empty());
            },
        ),
    ];
    for (name, case) in rows {
        let mut two = two();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| case(&mut two)));
        if let Err(panic) = result {
            eprintln!("announced_address_table row failed: {name}");
            std::panic::resume_unwind(panic);
        }
    }
}
