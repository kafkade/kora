//! The store conformance suite (contracts/storage.md § Guarantees): one test
//! per guarantee, generic over `LibraryStore`, run over `MemoryStore` and the
//! test-only failing wrapper. Stage 2's encrypted store must pass it too.

mod common;

use std::panic::{AssertUnwindSafe, catch_unwind};

use kora_library::MemoryStore;
use kora_library::change::{Batch, Change, Op};
use kora_library::model::{Episode, EpisodeId, EpisodeKeys, LastRefresh, QueueEntry, Show, ShowId};
use kora_library::search::fold;
use kora_library::store::{EpisodeRecord, LibraryStore, ShowRecord, StoreError};

use common::address;
use common::failing_store::{FailingStore, Fault};

fn show_id(n: u8) -> ShowId {
    ShowId::from_bytes([n; 16])
}

fn episode_id(n: u8) -> EpisodeId {
    EpisodeId::from_bytes([n; 16])
}

fn show(n: u8, url: &str) -> Show {
    Show {
        id: show_id(n),
        title: format!("Show {n}"),
        description: String::new(),
        address: address(url),
        previous_addresses: Vec::new(),
        podcast_guid: None,
        last_refresh: LastRefresh::Succeeded,
    }
}

fn episode(n: u8, show: u8) -> Episode {
    let audio = address(&format!("https://cdn.example.com/{n}.mp3"));
    Episode {
        id: episode_id(n),
        show: show_id(show),
        title: format!("Episode {n}"),
        published: Some(1_700_000_000 + i64::from(n)),
        duration_secs: Some(600),
        chapters: Vec::new(),
        keys: EpisodeKeys {
            publisher_id: Some(format!("g{n}")),
            enclosure: audio.clone(),
            normalized_title: format!("episode {n}"),
            published_day: Some(19_675),
        },
        audio,
        in_feed: true,
        feed_order: u32::from(n),
    }
}

fn changes(first: u64, ops: Vec<Op>) -> Vec<Change> {
    ops.into_iter()
        .zip(first..)
        .map(|(op, counter)| Change { counter, op })
        .collect()
}

/// Show 1 at `feeds.example.com/one.xml` with episodes 1 and 2: episode 1
/// queued and played, episode 2 half heard. Counters 1 to 4.
fn seed(store: &impl LibraryStore) {
    let batch = Batch {
        changes: changes(
            1,
            vec![
                Op::Subscribe { show: show_id(1) },
                Op::QueueInsert {
                    episode: episode_id(1),
                    index: "V".into(),
                },
                Op::MarkPlayed {
                    episode: episode_id(1),
                },
                Op::Advance {
                    episode: episode_id(2),
                    position_ms: 300_000,
                },
            ],
        ),
        write_shows: vec![show(1, "https://feeds.example.com/one.xml")],
        write_episodes: vec![episode(1, 1), episode(2, 1)],
        ..Batch::default()
    };
    store.commit(batch).unwrap();
}

/// Everything a store holds, in a stable order.
#[derive(Debug, PartialEq, Eq)]
struct Contents {
    shows: Vec<ShowRecord>,
    episodes: Vec<Vec<EpisodeRecord>>,
    queue: Vec<QueueEntry>,
    counter: u64,
}

fn contents(store: &impl LibraryStore) -> Contents {
    let mut shows = store.shows().unwrap();
    shows.sort_by_key(|record| record.show.id);
    let episodes = shows
        .iter()
        .map(|record| {
            let mut episodes = store.episodes(record.show.id).unwrap();
            episodes.sort_by_key(|record| record.episode.id);
            episodes
        })
        .collect();
    Contents {
        shows,
        episodes,
        queue: store.queue().unwrap(),
        counter: store.counter().unwrap(),
    }
}

fn refused(store: &impl LibraryStore, batch: Batch) {
    let before = contents(store);
    assert_eq!(store.commit(batch), Err(StoreError::Rejected));
    assert_eq!(contents(store), before, "a refused batch changed the store");
}

/// 1. After `commit` returns or fails, readers see the whole batch or none.
fn all_or_nothing(store: impl LibraryStore) {
    seed(&store);
    let mut batch = Batch {
        changes: changes(
            5,
            vec![
                Op::Subscribe { show: show_id(2) },
                Op::MarkUnplayed {
                    episode: episode_id(1),
                },
                // The last change is invalid, so nothing before it may apply.
                Op::Advance {
                    episode: episode_id(99),
                    position_ms: 1,
                },
            ],
        ),
        write_shows: vec![show(2, "https://feeds.example.com/two.xml")],
        write_episodes: vec![episode(3, 2)],
        delete_episodes: vec![episode_id(2)],
        ..Batch::default()
    };
    refused(&store, batch.clone());

    batch.changes.pop();
    store.commit(batch).unwrap();
    let after = contents(&store);
    assert_eq!(after.counter, 6);
    assert_eq!(after.shows.len(), 2);
    assert_eq!(store.episode(episode_id(2)).unwrap(), None);
    assert!(store.episode(episode_id(3)).unwrap().is_some());
    assert!(
        !store
            .episode(episode_id(1))
            .unwrap()
            .unwrap()
            .listening
            .is_played()
    );
}

/// 2. A successful commit is visible to the next read.
fn readable_at_once(store: impl LibraryStore) {
    seed(&store);
    let records = store.shows().unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!((records[0].queued, records[0].played), (1, 1));
    assert_eq!(store.show(show_id(1)).unwrap().unwrap().title, "Show 1");
    for form in [
        "https://feeds.example.com/one.xml",
        "http://feeds.example.com/one.xml",
        "https://FEEDS.example.com/one.xml/",
    ] {
        let found = store.show_by_address(&address(form)).unwrap();
        assert_eq!(found.map(|show| show.id), Some(show_id(1)), "{form}");
    }
    assert_eq!(store.episodes(show_id(1)).unwrap().len(), 2);
    let first = store.episode(episode_id(1)).unwrap().unwrap();
    assert!(first.is_queued() && first.listening.is_played());
    let second = store.episode(episode_id(2)).unwrap().unwrap();
    assert_eq!(second.listening.position_ms(), 300_000);
    let queue = store.queue().unwrap();
    assert_eq!(queue.len(), 1);
    assert_eq!(queue[0].episode, episode_id(1));
    let hits = store.search(&fold("EPISODE"), 1).unwrap();
    assert_eq!((hits.episodes.len(), hits.total_episodes), (1, 2));
    assert_eq!(store.search(&fold("show 1"), 10).unwrap().shows.len(), 1);
    assert_eq!(store.counter().unwrap(), 4);

    let mut moved = show(1, "https://new.example.org/one.xml");
    moved.previous_addresses = vec![address("https://feeds.example.com/one.xml")];
    store
        .commit(Batch {
            write_shows: vec![moved],
            ..Batch::default()
        })
        .unwrap();
    for form in [
        "https://new.example.org/one.xml",
        "http://feeds.example.com/one.xml",
    ] {
        let found = store.show_by_address(&address(form)).unwrap();
        assert_eq!(found.map(|show| show.id), Some(show_id(1)), "{form}");
    }
}

/// 3. A batch whose counters don't follow the stored one is refused.
fn counters_only_rise(store: impl LibraryStore) {
    let subscribe = |counter| Batch {
        changes: changes(counter, vec![Op::Subscribe { show: show_id(1) }]),
        write_shows: vec![show(1, "https://feeds.example.com/one.xml")],
        ..Batch::default()
    };
    refused(&store, subscribe(0));
    refused(&store, subscribe(2));
    let mut repeated = subscribe(1);
    repeated.changes.push(Change {
        counter: 1,
        op: Op::Subscribe { show: show_id(1) },
    });
    refused(&store, repeated);
    store.commit(subscribe(1)).unwrap();
    assert_eq!(store.counter().unwrap(), 1);
    refused(&store, subscribe(1));
    store
        .commit(Batch {
            write_shows: vec![show(1, "https://feeds.example.com/one.xml")],
            ..Batch::default()
        })
        .unwrap();
    assert_eq!(store.counter().unwrap(), 1, "rows alone take no counter");
    store.commit(subscribe(2)).unwrap();
    assert_eq!(store.counter().unwrap(), 2);
}

/// 4. A batch can't leave an episode without a show, or listening state or an
///    Up Next entry without an episode.
fn whole_references(store: impl LibraryStore) {
    seed(&store);
    let next = || store.counter().unwrap() + 1;
    refused(
        &store,
        Batch {
            write_episodes: vec![episode(9, 7)],
            ..Batch::default()
        },
    );
    refused(
        &store,
        Batch {
            delete_shows: vec![show_id(1)],
            delete_episodes: vec![episode_id(1)],
            ..Batch::default()
        },
    );
    refused(
        &store,
        Batch {
            delete_shows: vec![show_id(7)],
            ..Batch::default()
        },
    );
    refused(
        &store,
        Batch {
            write_shows: vec![show(2, "https://feeds.example.com/two.xml")],
            write_episodes: vec![episode(1, 2)],
            ..Batch::default()
        },
    );
    for op in [
        Op::Advance {
            episode: episode_id(9),
            position_ms: 1,
        },
        Op::QueueInsert {
            episode: episode_id(9),
            index: "V".into(),
        },
        Op::MarkPlayed {
            episode: episode_id(2),
        },
        Op::Subscribe { show: show_id(7) },
    ] {
        let deleting = matches!(op, Op::MarkPlayed { .. });
        refused(
            &store,
            Batch {
                changes: changes(next(), vec![op]),
                delete_episodes: if deleting {
                    vec![episode_id(2)]
                } else {
                    Vec::new()
                },
                ..Batch::default()
            },
        );
    }

    // Deleting an episode takes its listening state and Up Next entry.
    store
        .commit(Batch {
            delete_episodes: vec![episode_id(1)],
            ..Batch::default()
        })
        .unwrap();
    assert!(store.queue().unwrap().is_empty());
    assert_eq!(store.episode(episode_id(1)).unwrap(), None);
    let records = store.shows().unwrap();
    assert_eq!((records[0].queued, records[0].played), (0, 0));
    store
        .commit(Batch {
            write_episodes: vec![episode(1, 1)],
            ..Batch::default()
        })
        .unwrap();
    let back = store.episode(episode_id(1)).unwrap().unwrap();
    assert!(!back.is_queued() && !back.listening.is_played());

    store
        .commit(Batch {
            changes: changes(next(), vec![Op::Unsubscribe { show: show_id(1) }]),
            delete_shows: vec![show_id(1)],
            delete_episodes: vec![episode_id(1), episode_id(2)],
            ..Batch::default()
        })
        .unwrap();
    assert!(store.shows().unwrap().is_empty());
    assert!(store.episodes(show_id(1)).unwrap().is_empty());
}

/// 5. Two shows can't share an equivalent current or previous address.
fn unique_feeds(store: impl LibraryStore) {
    seed(&store);
    let mut moved = show(1, "https://new.example.org/one.xml");
    moved.previous_addresses = vec![address("https://feeds.example.com/one.xml")];
    store
        .commit(Batch {
            write_shows: vec![moved],
            ..Batch::default()
        })
        .unwrap();
    for (two, three) in [
        (
            "https://feeds.example.com/two.xml",
            Some("http://feeds.example.com/two.xml/"),
        ),
        ("http://new.example.org/one.xml", None),
        ("https://feeds.example.com/one.xml", None),
    ] {
        let mut shows = vec![show(2, two)];
        if let Some(three) = three {
            shows.push(show(3, three));
        }
        refused(
            &store,
            Batch {
                write_shows: shows,
                ..Batch::default()
            },
        );
    }
    store
        .commit(Batch {
            write_shows: vec![show(2, "https://feeds.example.com/two.xml")],
            ..Batch::default()
        })
        .unwrap();
    let mut taking = show(2, "https://feeds.example.com/two.xml");
    taking.previous_addresses = vec![address("https://new.example.org/one.xml")];
    refused(
        &store,
        Batch {
            write_shows: vec![taking],
            ..Batch::default()
        },
    );
    // Once a show is gone, its addresses are free again.
    store
        .commit(Batch {
            changes: changes(5, vec![Op::Unsubscribe { show: show_id(1) }]),
            delete_shows: vec![show_id(1)],
            delete_episodes: vec![episode_id(1), episode_id(2)],
            ..Batch::default()
        })
        .unwrap();
    store
        .commit(Batch {
            write_shows: vec![show(3, "https://feeds.example.com/one.xml")],
            ..Batch::default()
        })
        .unwrap();
}

/// 6. If the store can't be sure of its contents, every later call fails with
///    `Unavailable`; it never presents an empty library. `arm` makes the store's
///    next commit fail partway through, as only the store itself can.
fn closed_failure<S: LibraryStore>(store: S, arm: fn(&S)) {
    seed(&store);
    // A refused batch is not a fault: the store stays open.
    refused(
        &store,
        Batch {
            changes: changes(9, vec![Op::Subscribe { show: show_id(1) }]),
            ..Batch::default()
        },
    );

    arm(&store);
    let faulted = catch_unwind(AssertUnwindSafe(|| {
        store.commit(Batch {
            changes: changes(5, vec![Op::Subscribe { show: show_id(2) }]),
            write_shows: vec![show(2, "https://feeds.example.com/two.xml")],
            delete_episodes: vec![episode_id(2)],
            ..Batch::default()
        })
    }));
    assert!(faulted.is_err(), "the armed fault must panic inside commit");
    let unavailable = Err(StoreError::Unavailable);
    assert_eq!(store.shows().map(|_| ()), unavailable);
    assert_eq!(store.show(show_id(1)).map(|_| ()), unavailable);
    let one = address("https://feeds.example.com/one.xml");
    assert_eq!(store.show_by_address(&one).map(|_| ()), unavailable);
    assert_eq!(store.episodes(show_id(1)).map(|_| ()), unavailable);
    assert_eq!(store.episode(episode_id(1)).map(|_| ()), unavailable);
    assert_eq!(store.queue().map(|_| ()), unavailable);
    assert_eq!(store.search("episode", 10).map(|_| ()), unavailable);
    assert_eq!(store.counter().map(|_| ()), unavailable);
    assert_eq!(store.commit(Batch::default()), unavailable);
}

/// 7. Errors are categories only.
fn no_text_in_errors(store: impl LibraryStore) {
    seed(&store);
    let secret = "https://listener:hunter2@feeds.example.com/AbCd1234EfGh5678/rss";
    let mut clash = show(2, secret);
    clash.title = "Sentinel title 7f3a".into();
    clash.previous_addresses = vec![address("https://feeds.example.com/one.xml")];
    let error = store
        .commit(Batch {
            write_shows: vec![clash],
            ..Batch::default()
        })
        .unwrap_err();
    assert_eq!(format!("{error:?}"), "Rejected");
    for error in [StoreError::Rejected, StoreError::Unavailable] {
        let rendered = format!("{error:?}");
        assert!(rendered == "Rejected" || rendered == "Unavailable");
    }
    assert_eq!(std::mem::size_of::<StoreError>(), 1, "errors carry no data");
}

macro_rules! conformance {
    ($subject:ident, $make:expr, $arm:expr $(, #[$closed:meta])*) => {
        mod $subject {
            use super::*;

            #[test]
            fn all_or_nothing() {
                super::all_or_nothing($make());
            }

            #[test]
            fn readable_at_once() {
                super::readable_at_once($make());
            }

            #[test]
            fn counters_only_rise() {
                super::counters_only_rise($make());
            }

            #[test]
            fn whole_references() {
                super::whole_references($make());
            }

            #[test]
            fn unique_feeds() {
                super::unique_feeds($make());
            }

            #[test]
            $(#[$closed])*
            fn closed_failure() {
                super::closed_failure($make(), $arm);
            }

            #[test]
            fn no_text_in_errors() {
                super::no_text_in_errors($make());
            }
        }
    };
}

/// Panic inside `MemoryStore::commit` while it holds its write lock.
#[cfg(feature = "fault-injection")]
fn fault_memory_store(store: &MemoryStore) {
    store.fault_next_commit();
}

#[cfg(not(feature = "fault-injection"))]
fn fault_memory_store(_: &MemoryStore) {
    unreachable!("closed_failure needs --features fault-injection");
}

conformance!(
    memory_store,
    MemoryStore::new,
    fault_memory_store,
    #[cfg_attr(
        not(feature = "fault-injection"),
        ignore = "faulting MemoryStore needs --features fault-injection"
    )]
);

// The test-only wrapper must keep every guarantee of the store it wraps; its
// own injected fault stands in for the store's here. This tests the wrapper,
// not MemoryStore.
conformance!(
    failing_store_wrapper_itself,
    || FailingStore::new(MemoryStore::new()),
    |store: &FailingStore<MemoryStore>| store.inject(Fault::PanicInCommit)
);
