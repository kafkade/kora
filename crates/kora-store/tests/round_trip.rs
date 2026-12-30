//! Every stored value reads back as written (data-model.md § Database schema):
//! every address form, every refresh code, chapters with and without their
//! optional parts; values above `i64::MAX` are refused before writing.

mod common;

use kora_feed::chapters::Chapter;
use kora_library::change::{Batch, Op};
use kora_library::model::{FailureReason, LastRefresh};
use kora_library::store::{LibraryStore, StoreError};
use kora_store::EncryptedStore;

use common::{TempFolder, address, changes, episode, episode_id, key, new_library, show, show_id};

fn reopened(folder: &TempFolder) -> EncryptedStore {
    EncryptedStore::open(folder.path(), &key()).expect("reopen")
}

#[test]
fn every_address_form_reads_back() {
    let (folder, store) = new_library();
    let forms = [
        "https://feeds.example.com/KORAMARKER006/one.xml",
        "http://insecure.example.com/feed",
        "https://listener:KORAMARKER006@private.example.com/rss?token=AbCdEf123456",
        "https://example.com/path/with%20space/?q=1&b=2",
        "https://xn--caf-dma.example/feed",
        "https://example.com:8443/feed/",
    ];
    let mut one = show(1);
    one.address = address(forms[0]);
    one.previous_addresses = forms[1..].iter().map(|form| address(form)).collect();
    let mut e = episode(1, 1);
    e.audio = address(forms[1]);
    e.keys.enclosure = address(forms[2]);
    store
        .commit(Batch {
            write_shows: vec![one.clone()],
            write_episodes: vec![e.clone()],
            ..Batch::default()
        })
        .unwrap();
    drop(store);
    let store = reopened(&folder);
    let back = store.show(show_id(1)).unwrap().unwrap();
    assert_eq!(back, one);
    assert!(back.previous_addresses[1].is_private());
    assert_eq!(
        back.previous_addresses[0].expose_canonical(),
        "http://insecure.example.com/feed",
        "http is recorded as insecure"
    );
    for form in forms {
        assert_eq!(
            store.show_by_address(&address(form)).unwrap().map(|s| s.id),
            Some(show_id(1))
        );
    }
    assert_eq!(store.episode(episode_id(1)).unwrap().unwrap().episode, e);
}

#[test]
fn every_refresh_code_reads_back() {
    let (folder, store) = new_library();
    let codes = [
        LastRefresh::NeverRead,
        LastRefresh::Succeeded,
        LastRefresh::Failed(FailureReason::Offline),
        LastRefresh::Failed(FailureReason::Unreachable),
        LastRefresh::Failed(FailureReason::TimedOut),
        LastRefresh::Failed(FailureReason::HttpStatus(0)),
        LastRefresh::Failed(FailureReason::HttpStatus(404)),
        LastRefresh::Failed(FailureReason::HttpStatus(u16::MAX)),
        LastRefresh::Failed(FailureReason::TooLarge),
        LastRefresh::Failed(FailureReason::TooManyRedirects),
        LastRefresh::Failed(FailureReason::Malformed),
        LastRefresh::Failed(FailureReason::Unsupported),
        LastRefresh::Failed(FailureReason::Encoding),
    ];
    let shows: Vec<_> = codes
        .iter()
        .zip(1u8..)
        .map(|(code, n)| {
            let mut s = show(n);
            s.last_refresh = *code;
            s.podcast_guid = None;
            s
        })
        .collect();
    store
        .commit(Batch {
            write_shows: shows.clone(),
            ..Batch::default()
        })
        .unwrap();
    drop(store);
    let store = reopened(&folder);
    for expected in shows {
        assert_eq!(store.show(expected.id).unwrap().unwrap(), expected);
    }
}

#[test]
fn chapters_read_back_with_and_without_their_parts() {
    let (folder, store) = new_library();
    let mut e = episode(1, 1);
    e.chapters = vec![
        Chapter {
            title: String::new(),
            start_ms: 0,
            end_ms: None,
            url: None,
        },
        Chapter {
            title: "KORAMARKER006 ✓ chapter".into(),
            start_ms: 5,
            end_ms: Some(i64::MAX as u64),
            url: Some(String::new()),
        },
        Chapter {
            title: "last".into(),
            start_ms: i64::MAX as u64,
            end_ms: Some(0),
            url: Some("not even a URL".into()),
        },
    ];
    e.published = Some(-1);
    e.duration_secs = None;
    e.keys.publisher_id = None;
    e.keys.published_day = None;
    e.in_feed = false;
    e.feed_order = u32::MAX;
    store
        .commit(Batch {
            write_shows: vec![show(1)],
            write_episodes: vec![e.clone()],
            ..Batch::default()
        })
        .unwrap();
    drop(store);
    let store = reopened(&folder);
    assert_eq!(store.episode(episode_id(1)).unwrap().unwrap().episode, e);
}

#[test]
fn values_above_i64_max_are_rejected() {
    let (_folder, store) = new_library();
    store
        .commit(Batch {
            changes: changes(1, vec![Op::Subscribe { show: show_id(1) }]),
            write_shows: vec![show(1)],
            write_episodes: vec![episode(1, 1)],
            ..Batch::default()
        })
        .unwrap();
    let too_big = i64::MAX as u64 + 1;
    let mut chapter = episode(2, 1);
    chapter.chapters[0].start_ms = too_big;
    let mut end = episode(3, 1);
    end.chapters[0].end_ms = Some(too_big);
    let mut duration = episode(4, 1);
    duration.duration_secs = Some(u64::MAX);
    for e in [chapter, end, duration] {
        let batch = Batch {
            write_episodes: vec![e],
            ..Batch::default()
        };
        assert_eq!(store.commit(batch), Err(StoreError::Rejected));
    }
    let position = Batch {
        changes: changes(
            2,
            vec![Op::Seek {
                episode: episode_id(1),
                position_ms: too_big,
            }],
        ),
        ..Batch::default()
    };
    assert_eq!(store.commit(position), Err(StoreError::Rejected));
    let progress = Batch {
        changes: changes(
            2,
            vec![Op::Advance {
                episode: episode_id(1),
                position_ms: u64::MAX,
            }],
        ),
        ..Batch::default()
    };
    assert_eq!(store.commit(progress), Err(StoreError::Rejected));
    // A counter above i64::MAX can't follow the stored one, which is at most
    // i64::MAX: the batch is refused either way, and the store stays open.
    let counter = Batch {
        changes: changes(too_big, vec![Op::Subscribe { show: show_id(1) }]),
        ..Batch::default()
    };
    assert_eq!(store.commit(counter), Err(StoreError::Rejected));
    assert_eq!(store.counter(), Ok(1));
    assert_eq!(store.episodes(show_id(1)).unwrap().len(), 1);
}
