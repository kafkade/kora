//! The store conformance suite and spec 004's generated sequences, for every
//! store to run ([contracts/storage.md] § Guarantees; spec 006 research R1).
//!
//! Tests only: compiled with the `conformance` feature, which only
//! dev-dependencies enable. Moved unchanged from `tests/`: one function per
//! guarantee, generic over [`LibraryStore`], with the [`conformance!`](crate::conformance!)
//! macro that makes one test per guarantee; and the separate [`model`], its
//! generator and the runner that compares a library with it after every action.
//! It does no I/O.
//!
//! [contracts/storage.md]: https://github.com/kafkade/kora/blob/main/specs/004-podcast-library/contracts/storage.md

pub mod model;

use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::change::{Batch, Change, Op};
use crate::model::{
    Episode, EpisodeId, EpisodeKeys, FailureReason, FeedAddress, LastRefresh, QueueEntry, Show,
    ShowId,
};
use crate::refresh::{RefreshOutcome, RefreshRequest};
use crate::search::fold;
use crate::store::{EpisodeRecord, LibraryStore, ShowRecord, StoreError};
use crate::{IdSource, Library};

use model::{Action, Model, Retrieval, Rng, Snapshot, World, generate, observe};

/// A deterministic ID source counting up from `start + 1`, recording what it
/// gave out.
#[derive(Debug, Clone)]
pub struct Counter {
    next: u128,
    pub issued: Vec<[u8; 16]>,
    /// Give no more IDs once this many were given.
    pub limit: Option<usize>,
}

impl Counter {
    pub fn new(start: u128) -> Self {
        Counter {
            next: start,
            issued: Vec::new(),
            limit: None,
        }
    }
}

impl IdSource for Counter {
    fn next_id(&mut self) -> Option<[u8; 16]> {
        if self.limit.is_some_and(|limit| self.issued.len() >= limit) {
            return None;
        }
        self.next += 1;
        let id = self.next.to_be_bytes();
        self.issued.push(id);
        Some(id)
    }
}

pub fn address(input: &str) -> FeedAddress {
    FeedAddress::parse(input).unwrap_or_else(|error| panic!("{input:?}: {error}"))
}

/// One synthetic episode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub guid: Option<String>,
    pub title: String,
    pub audio: String,
    /// UTC seconds.
    pub published: Option<i64>,
    pub duration_secs: Option<u64>,
}

/// One synthetic RSS 2.0 feed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Feed {
    pub title: String,
    pub description: String,
    pub podcast_guid: Option<String>,
    pub new_feed_url: Option<String>,
    pub items: Vec<Item>,
}

impl Item {
    pub fn new(guid: &str, title: &str, audio: &str, published: Option<i64>) -> Self {
        Item {
            guid: Some(guid.to_string()),
            title: title.to_string(),
            audio: audio.to_string(),
            published,
            duration_secs: None,
        }
    }
}

impl Feed {
    pub fn new(title: &str, items: Vec<Item>) -> Self {
        Feed {
            title: title.to_string(),
            items,
            ..Feed::default()
        }
    }
}

/// The feed as RSS 2.0 bytes.
pub fn rss(feed: &Feed) -> Vec<u8> {
    let mut xml = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
        "<rss version=\"2.0\" xmlns:itunes=\"http://www.itunes.com/dtds/podcast-1.0.dtd\" ",
        "xmlns:podcast=\"https://podcastindex.org/namespace/1.0\">\n<channel>\n",
    ));
    xml.push_str(&format!("<title>{}</title>\n", escape(&feed.title)));
    xml.push_str(&format!(
        "<description>{}</description>\n",
        escape(&feed.description)
    ));
    if let Some(guid) = &feed.podcast_guid {
        xml.push_str(&format!("<podcast:guid>{}</podcast:guid>\n", escape(guid)));
    }
    if let Some(url) = &feed.new_feed_url {
        xml.push_str(&format!(
            "<itunes:new-feed-url>{}</itunes:new-feed-url>\n",
            escape(url)
        ));
    }
    for item in &feed.items {
        xml.push_str("<item>\n");
        xml.push_str(&format!("<title>{}</title>\n", escape(&item.title)));
        if let Some(guid) = &item.guid {
            xml.push_str(&format!(
                "<guid isPermaLink=\"false\">{}</guid>\n",
                escape(guid)
            ));
        }
        if let Some(published) = item.published {
            xml.push_str(&format!("<pubDate>{}</pubDate>\n", rfc2822(published)));
        }
        if let Some(duration) = item.duration_secs {
            xml.push_str(&format!("<itunes:duration>{duration}</itunes:duration>\n"));
        }
        xml.push_str(&format!(
            "<enclosure url=\"{}\" type=\"audio/mpeg\" length=\"1\"/>\n</item>\n",
            escape(&item.audio)
        ));
    }
    xml.push_str("</channel>\n</rss>\n");
    xml.into_bytes()
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// UTC seconds as an RFC 2822 date.
fn rfc2822(seconds: i64) -> String {
    const DAYS: [&str; 7] = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{}, {:02} {} {} {:02}:{:02}:{:02} +0000",
        DAYS[days.rem_euclid(7) as usize],
        day,
        MONTHS[(month - 1) as usize],
        year,
        time / 3_600,
        time % 3_600 / 60,
        time % 60
    )
}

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
pub fn all_or_nothing(store: impl LibraryStore) {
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
pub fn readable_at_once(store: impl LibraryStore) {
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
pub fn counters_only_rise(store: impl LibraryStore) {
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
pub fn whole_references(store: impl LibraryStore) {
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
pub fn unique_feeds(store: impl LibraryStore) {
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
pub fn closed_failure<S: LibraryStore>(store: S, arm: fn(&S)) {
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
pub fn no_text_in_errors(store: impl LibraryStore) {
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

#[macro_export]
macro_rules! conformance {
    ($subject:ident, $make:expr, $arm:expr $(, #[$closed:meta])*) => {
        mod $subject {
            #[allow(unused_imports)]
            use super::*;

            #[test]
            fn all_or_nothing() {
                $crate::conformance::all_or_nothing($make());
            }

            #[test]
            fn readable_at_once() {
                $crate::conformance::readable_at_once($make());
            }

            #[test]
            fn counters_only_rise() {
                $crate::conformance::counters_only_rise($make());
            }

            #[test]
            fn whole_references() {
                $crate::conformance::whole_references($make());
            }

            #[test]
            fn unique_feeds() {
                $crate::conformance::unique_feeds($make());
            }

            #[test]
            $(#[$closed])*
            fn closed_failure() {
                $crate::conformance::closed_failure($make(), $arm);
            }

            #[test]
            fn no_text_in_errors() {
                $crate::conformance::no_text_in_errors($make());
            }
        }
    };
}

/// Every tenth seed runs up to 200 actions and the others up to 50, which
/// keeps a run to seconds in a debug build.
const MOST_ACTIONS: usize = 200;
const MOST_ACTIONS_USUALLY: usize = 50;

/// What an action returned, compared between the library and the model.
#[derive(Debug, PartialEq, Eq)]
enum Reply {
    Nothing,
    Value(String),
    Refresh(Option<RefreshRequest>, RefreshOutcome),
}

fn settle(
    world: &World,
    request: &RefreshRequest,
    retrieval: Retrieval,
) -> Result<Vec<u8>, FailureReason> {
    match retrieval {
        Retrieval::Serve => world.serve(&request.url).ok_or(FailureReason::Unreachable),
        Retrieval::Garbage => Ok(b"<html>not a feed</html>".to_vec()),
        Retrieval::Fail(reason) => Err(reason),
    }
}

/// Complete `request` in both, keep any follow-up for later, and return what
/// each said.
fn complete<S: LibraryStore>(
    library: &Library<S>,
    model: &mut Model,
    world: &mut World,
    request: RefreshRequest,
    retrieval: Retrieval,
    base: u128,
) -> (Reply, Reply) {
    let (got, want) = match settle(world, &request, retrieval) {
        Ok(bytes) => (
            library
                .complete_refresh(&request, &bytes, &mut Counter::new(base))
                .unwrap(),
            model.complete_refresh(&request, &bytes, &mut Counter::new(base)),
        ),
        Err(reason) => (
            library.fail_refresh(&request, reason).unwrap(),
            model.fail_refresh(&request, reason),
        ),
    };
    if let RefreshOutcome::Updated {
        follow_up: Some(follow_up),
        ..
    } = &got
    {
        world.pending.push(follow_up.clone());
    }
    (
        Reply::Refresh(Some(request.clone()), got),
        Reply::Refresh(Some(request), want),
    )
}

fn run<S: LibraryStore>(
    library: &Library<S>,
    model: &mut Model,
    world: &mut World,
    rng: &mut Rng,
    action: &Action,
    base: u128,
) -> (Reply, Reply) {
    fn reply<T: std::fmt::Debug>(result: T) -> Reply {
        Reply::Value(format!("{result:?}"))
    }
    match action.clone() {
        Action::Mutate(k, mutation) => {
            world.mutate(rng, k, mutation);
            (Reply::Nothing, Reply::Nothing)
        }
        Action::Add { url, garbage } => {
            let address = FeedAddress::parse(&url).unwrap();
            let bytes = match garbage {
                true => b"garbage".to_vec(),
                false => world.serve(&address.secured()).unwrap(),
            };
            (
                reply(library.add_show(&address, &bytes, &mut Counter::new(base))),
                reply(model.add_show(&address, &bytes, &mut Counter::new(base))),
            )
        }
        Action::Remove(show) => (
            reply(library.remove_show(show)),
            reply(model.remove_show(show)),
        ),
        Action::Refresh(show, retrieval) => {
            let (got, want) = (library.begin_refresh(show), model.begin_refresh(show));
            match (got, want) {
                (Ok(got), Ok(want)) if got == want => {
                    complete(library, model, world, got, retrieval, base)
                }
                (got, want) => (reply(got), reply(want)),
            }
        }
        Action::Begin(show) => {
            let (got, want) = (library.begin_refresh(show), model.begin_refresh(show));
            if let (Ok(got), Ok(want)) = (&got, &want)
                && got == want
            {
                world.pending.push(got.clone());
            }
            (reply(got), reply(want))
        }
        Action::Complete(at, retrieval) => {
            let request = world.pending.remove(at);
            complete(library, model, world, request, retrieval, base)
        }
        Action::Import(opml) => (
            reply(library.import(&opml, &mut Counter::new(base))),
            reply(model.import(&opml, &mut Counter::new(base))),
        ),
        Action::PlayNext(e) => (reply(library.play_next(e)), reply(model.play_next(e))),
        Action::AddToEnd(e) => (reply(library.add_to_end(e)), reply(model.add_to_end(e))),
        Action::Move(e, before) => (
            reply(library.move_in_up_next(e, before)),
            reply(model.move_in_up_next(e, before)),
        ),
        Action::Dequeue(e) => (
            reply(library.remove_from_up_next(e)),
            reply(model.remove_from_up_next(e)),
        ),
        Action::MarkPlayed(e) => (reply(library.mark_played(e)), reply(model.mark_played(e))),
        Action::MarkUnplayed(e) => (
            reply(library.mark_unplayed(e)),
            reply(model.mark_unplayed(e)),
        ),
        Action::Progress(e, p) => (reply(library.progress(e, p)), reply(model.progress(e, p))),
        Action::Seek(e, p) => (reply(library.seek(e, p)), reply(model.seek(e, p))),
        Action::Stop(e, p, length) => (
            reply(library.stop(e, p, length)),
            reply(model.stop(e, p, length)),
        ),
        Action::Finish(e, p) => (reply(library.finish(e, p)), reply(model.finish(e, p))),
        Action::Start(e) => (reply(library.start(e)), reply(model.start(e))),
    }
}

/// Run seed `seed`'s generated sequence of actions on `library`, which must be
/// empty, comparing its replies and state with the model's after every action.
/// Returns the library and the model's last snapshot, so a store that saves can
/// be reopened and compared again.
pub fn run_seed<S: LibraryStore>(seed: u64, library: Library<S>) -> (Library<S>, Snapshot) {
    let mut rng = Rng::new(seed);
    let mut world = World::new(&mut rng);
    let mut model = Model::default();
    let most = match seed % 10 {
        0 => MOST_ACTIONS,
        _ => MOST_ACTIONS_USUALLY,
    };
    let actions = 1 + rng.below(most);
    let mut history = Vec::new();
    for step in 0..actions {
        let action = generate(&mut rng, &model, &world);
        history.push(action.clone());
        let base = (step as u128 + 1) << 64;
        let (got, want) = run(&library, &mut model, &mut world, &mut rng, &action, base);
        assert_eq!(
            got, want,
            "failing seed {seed}, step {step}: replies differ after {history:#?}"
        );
        assert_eq!(
            observe(&library),
            model.snapshot(),
            "failing seed {seed}, step {step}: state differs after {history:#?}"
        );
    }
    (library, model.snapshot())
}

/// Run `check` for every seed below `seeds`, spread over the machine's threads,
/// and name the first failing seed.
pub fn run_seeds(name: &str, seeds: u64, check: impl Fn(u64) + Sync) {
    let threads = std::thread::available_parallelism().map_or(4, usize::from) as u64;
    let check = &check;
    std::thread::scope(|scope| {
        for first in 0..threads {
            scope.spawn(move || {
                for seed in (first..seeds).step_by(threads as usize) {
                    if let Err(panic) = catch_unwind(AssertUnwindSafe(|| check(seed))) {
                        eprintln!("{name}: failing seed {seed}");
                        std::panic::resume_unwind(panic);
                    }
                }
            });
        }
    });
}
