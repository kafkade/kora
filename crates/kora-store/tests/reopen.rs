//! FR-003 and SC-001: everything committed is there after the library is
//! closed and opened again with the same key.

mod common;

use kora_library::MemoryStore;
use kora_library::change::{Batch, Op};
use kora_library::model::{FailureReason, LastRefresh};
use kora_library::store::LibraryStore;
use kora_store::EncryptedStore;

use common::{
    address, changes, contents, episode, episode_id, key, new_library, seed_batch, show, show_id,
};

#[test]
fn reopening_keeps_everything() {
    let mut moved = show(2);
    moved.address = address("https://moved.example.com/KORAMARKER006MOVED.xml");
    moved.previous_addresses = vec![show(2).address];
    moved.last_refresh = LastRefresh::Failed(FailureReason::TimedOut);
    let mut refreshed = episode(4, 2);
    refreshed.title = "KORAMARKER006 refreshed".into();
    refreshed.in_feed = false;
    refreshed.chapters.pop();
    let batches = vec![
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
    ];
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
