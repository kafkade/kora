//! FR-006 and Q8: a commit is all or nothing, and a full disk rolls the change
//! back and closes the store until the library is opened again.

use std::panic::{AssertUnwindSafe, catch_unwind};

use kora_library::change::{Batch, Op};
use kora_library::store::{LibraryStore, StoreError};

use crate::EncryptedStore;
use crate::tests::support::{
    changes, contents, episode, episode_id, key, new_library, seed_batch, show, show_id,
};

fn second_batch() -> Batch {
    Batch {
        changes: changes(
            6,
            vec![
                Op::Subscribe { show: show_id(3) },
                Op::MarkUnplayed {
                    episode: episode_id(1),
                },
            ],
        ),
        write_shows: vec![show(3)],
        write_episodes: vec![episode(5, 3)],
        delete_episodes: vec![episode_id(4)],
        ..Batch::default()
    }
}

#[test]
fn commit_is_all_or_nothing() {
    // A refused batch applies nothing and leaves the store open.
    let (folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    let seeded = contents(&store);
    let mut refused = second_batch();
    refused.changes.extend(changes(
        8,
        vec![Op::Advance {
            episode: episode_id(99),
            position_ms: 1,
        }],
    ));
    assert_eq!(store.commit(refused), Err(StoreError::Rejected));
    assert_eq!(contents(&store), seeded);

    // A fault part way through a commit: nothing of it is kept, the store
    // closes, and the library opens again with the state before.
    store.fault_next_commit();
    let faulted = catch_unwind(AssertUnwindSafe(|| store.commit(second_batch())));
    assert!(faulted.is_err());
    assert_eq!(store.counter(), Err(StoreError::Unavailable));
    drop(store);
    let reopened = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(contents(&reopened), seeded);
    reopened.commit(second_batch()).unwrap();
    assert_eq!(reopened.counter(), Ok(7));
}

#[test]
fn full_disk_rolls_back_and_closes() {
    let (folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    let seeded = contents(&store);
    // A page-limited library: the database can't grow by more than a page.
    store
        .with_connection(|conn| {
            let pages: i64 = conn.query_row("PRAGMA page_count", [], |row| row.get(0))?;
            conn.execute_batch(&format!("PRAGMA max_page_count = {}", pages + 1))
        })
        .unwrap()
        .unwrap();
    let big = Batch {
        changes: changes(
            6,
            (10..210u8)
                .map(|n| Op::Subscribe { show: show_id(n) })
                .collect(),
        ),
        write_shows: (10..210u8).map(show).collect(),
        write_episodes: (10..210u8).map(|n| episode(n, n)).collect(),
        ..Batch::default()
    };
    assert_eq!(store.commit(big), Err(StoreError::Unavailable));
    assert_eq!(store.shows().map(|_| ()), Err(StoreError::Unavailable));
    assert_eq!(store.commit(Batch::default()), Err(StoreError::Unavailable));
    drop(store);
    let reopened = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(contents(&reopened), seeded, "the change is absent");
}
