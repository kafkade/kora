//! `EncryptedStore` against `MemoryStore` on the same batches (research R14,
//! R25): the same result, and the same contents afterwards.

mod common;

use kora_library::MemoryStore;
use kora_library::change::{Batch, Op};
use kora_library::store::{LibraryStore, StoreError};

use common::{
    Contents, address, changes, contents, episode, episode_id, new_library, seed_batch, show,
    show_id,
};

/// Commit each batch to both stores; every result and the contents after it
/// must match.
fn same(batches: Vec<Batch>) -> Vec<Result<(), StoreError>> {
    let memory = MemoryStore::new();
    let (_folder, encrypted) = new_library();
    let mut results = Vec::new();
    for batch in batches {
        let expected = memory.commit(batch.clone());
        assert_eq!(encrypted.commit(batch), expected);
        let (want, got): (Contents, Contents) = (contents(&memory), contents(&encrypted));
        assert_eq!(got, want);
        results.push(expected);
    }
    results
}

#[test]
fn mixed_batch_matches_memory_store() {
    let results = same(vec![
        seed_batch(),
        // Unsubscribe needs nothing; its show goes with its episodes, while
        // another show's episodes change.
        Batch {
            changes: changes(
                6,
                vec![
                    Op::Unsubscribe { show: show_id(1) },
                    Op::QueueInsert {
                        episode: episode_id(4),
                        index: "a".into(),
                    },
                    Op::Seek {
                        episode: episode_id(4),
                        position_ms: 42,
                    },
                    Op::MarkPlayed {
                        episode: episode_id(4),
                    },
                    Op::Unsubscribe { show: show_id(9) },
                ],
            ),
            delete_shows: vec![show_id(1)],
            delete_episodes: vec![episode_id(1), episode_id(2), episode_id(3)],
            ..Batch::default()
        },
        // An operation on an episode deleted in the same batch is refused.
        Batch {
            changes: changes(
                11,
                vec![Op::MarkUnplayed {
                    episode: episode_id(4),
                }],
            ),
            delete_episodes: vec![episode_id(4)],
            ..Batch::default()
        },
        // Subscribe needs its show after the batch.
        Batch {
            changes: changes(11, vec![Op::Subscribe { show: show_id(3) }]),
            write_shows: vec![show(3)],
            ..Batch::default()
        },
        Batch {
            changes: changes(12, vec![Op::Subscribe { show: show_id(7) }]),
            ..Batch::default()
        },
    ]);
    assert_eq!(
        results,
        vec![
            Ok(()),
            Ok(()),
            Err(StoreError::Rejected),
            Ok(()),
            Err(StoreError::Rejected)
        ]
    );
}

#[test]
fn feed_key_reassignment_in_any_order() {
    for reversed in [false, true] {
        let mut one = show(1);
        one.address = address("https://feeds.example.com/new-one.xml");
        let mut two = show(2);
        // Show 2 takes show 1's old address, equivalent by scheme and slash.
        two.address = address("http://feeds.example.com/KORAMARKER006FEED001.xml/");
        two.previous_addresses = vec![show(2).address];
        let mut writes = vec![one, two];
        if reversed {
            writes.reverse();
        }
        let results = same(vec![
            Batch {
                write_shows: vec![show(1), show(2)],
                ..Batch::default()
            },
            Batch {
                write_shows: writes,
                ..Batch::default()
            },
        ]);
        assert_eq!(results, vec![Ok(()), Ok(())], "reversed: {reversed}");
    }
}

#[test]
fn repeated_show_write_uses_the_last() {
    let mut first = show(1);
    first.address = address("https://feeds.example.com/first.xml");
    let mut last = show(1);
    last.address = address("https://feeds.example.com/last.xml");
    last.title = "the last write".into();
    let mut claimant = show(2);
    claimant.address = address("https://feeds.example.com/first.xml");
    let results = same(vec![
        Batch {
            write_shows: vec![first.clone(), claimant.clone(), last.clone()],
            write_episodes: vec![episode(1, 1), episode(1, 1)],
            ..Batch::default()
        },
        // The first write's address now belongs to show 2, so the reverse
        // claim is refused.
        Batch {
            write_shows: vec![first],
            ..Batch::default()
        },
    ]);
    assert_eq!(results, vec![Ok(()), Err(StoreError::Rejected)]);
}
