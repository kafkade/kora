//! FR-003 and SC-001: everything committed is there after the library is
//! closed and opened again with the same key.

mod common;

use kora_library::MemoryStore;
use kora_library::change::{Batch, Op};
use kora_library::model::{FailureReason, LastRefresh};
use kora_library::store::LibraryStore;
use kora_store::EncryptedStore;
use std::path::{Path, PathBuf};

use common::{
    TempFolder, address, changes, contents, episode, episode_id, key, new_library, seed_batch,
    show, show_id,
};

/// Every batch the reopening test commits, in order.
fn batches() -> Vec<Batch> {
    let mut moved = show(2);
    moved.address = address("https://moved.example.com/KORAMARKER006MOVED.xml");
    moved.previous_addresses = vec![show(2).address];
    moved.last_refresh = LastRefresh::Failed(FailureReason::TimedOut);
    let mut refreshed = episode(4, 2);
    refreshed.title = "KORAMARKER006 refreshed".into();
    refreshed.in_feed = false;
    refreshed.chapters.pop();
    vec![
        seed_batch(),
        Batch {
            changes: changes(
                6,
                vec![
                    Op::QueueInsert {
                        episode: episode_id(2),
                        index: "a".into(),
                    },
                    Op::QueueInsert {
                        episode: episode_id(4),
                        index: "b".into(),
                    },
                    Op::QueueMove {
                        episode: episode_id(4),
                        index: "Z".into(),
                    },
                    Op::QueueRemove {
                        episode: episode_id(1),
                    },
                    Op::Seek {
                        episode: episode_id(3),
                        position_ms: 1_234_567,
                    },
                    Op::Advance {
                        episode: episode_id(3),
                        position_ms: 2_000_000,
                    },
                    Op::MarkUnplayed {
                        episode: episode_id(1),
                    },
                    Op::MarkPlayed {
                        episode: episode_id(4),
                    },
                ],
            ),
            write_shows: vec![moved],
            write_episodes: vec![refreshed, episode(5, 2)],
            ..Batch::default()
        },
        Batch {
            changes: changes(14, vec![Op::Subscribe { show: show_id(3) }]),
            write_shows: vec![show(3)],
            write_episodes: vec![episode(6, 3)],
            ..Batch::default()
        },
        Batch {
            changes: changes(15, vec![Op::Unsubscribe { show: show_id(3) }]),
            delete_shows: vec![show_id(3)],
            delete_episodes: vec![episode_id(6)],
            ..Batch::default()
        },
    ]
}

#[test]
fn reopening_keeps_everything() {
    let batches = batches();
    let memory = MemoryStore::new();
    let (folder, store) = new_library();
    for batch in batches {
        memory.commit(batch.clone()).unwrap();
        store.commit(batch).unwrap();
    }
    let before = contents(&store);
    assert_eq!(before, contents(&memory));
    assert_eq!(before.counter, 15);
    let search = store.search("koramarker006", 3).unwrap();
    drop(store);

    let reopened = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(contents(&reopened), before);
    assert_eq!(reopened.search("koramarker006", 3).unwrap(), search);
    assert_eq!(
        reopened
            .show_by_address(&show(2).address)
            .unwrap()
            .map(|show| show.id),
        Some(show_id(2)),
        "a previous address still finds its show"
    );
    assert_eq!(reopened.notices(), Default::default());
}

/// The library T001 of spec 008 made with kora-store on kafkade-core v0.3.0,
/// before kora moved to v0.4.0: `batches()`, with the suite's made-up key.
fn v0_3_0_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/library-v0.3.0")
}

/// Makes the v0.3.0 fixture. Run once, on kafkade-core v0.3.0 only:
/// `cargo test -p kora-store --test reopen -- --ignored make_v0_3_0_fixture`.
/// It refuses to replace a fixture, which run on a later release would make a
/// library of that release instead.
#[test]
#[ignore = "makes the v0.3.0 fixture; run once, before moving kafkade-core"]
fn make_v0_3_0_fixture() {
    let folder = v0_3_0_fixture();
    assert!(!folder.exists(), "the fixture exists; never make it again");
    std::fs::create_dir_all(&folder).unwrap();
    let store = EncryptedStore::create(&folder, &key()).unwrap();
    for batch in batches() {
        store.commit(batch).unwrap();
    }
}

/// Spec 008 FR-002: a library kora made on v0.3.0 opens with the same content,
/// takes a change, and keeps it after another reopening.
#[test]
fn opens_a_v0_3_0_library() {
    let folder = TempFolder::new();
    for entry in std::fs::read_dir(v0_3_0_fixture()).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), folder.path().join(entry.file_name())).unwrap();
    }
    let memory = MemoryStore::new();
    for batch in batches() {
        memory.commit(batch).unwrap();
    }

    let store = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(contents(&store), contents(&memory));
    assert_eq!(store.notices(), Default::default());

    let change = Batch {
        changes: changes(16, vec![Op::Subscribe { show: show_id(3) }]),
        write_shows: vec![show(3)],
        write_episodes: vec![episode(6, 3)],
        ..Batch::default()
    };
    memory.commit(change.clone()).unwrap();
    store.commit(change).unwrap();
    drop(store);
    let reopened = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(contents(&reopened), contents(&memory));
}
