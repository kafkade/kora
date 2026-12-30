//! kafkade-core's shared checks C3 and C4 in Rust (contracts/shared-checks.md
//! § In Rust; FR-006, FR-011, SC-002). Each interruption stops a real operation
//! in a child process at kora's own points (`kora.before-commit` and the like:
//! the testkit allows only letters, digits, spaces, `-`, `_` and `.` in a point's
//! name) and at ticks of SQLite's progress handler on kora's connection, scans
//! the folder for the made-up markers and key, then reopens and checks the
//! state. Steps inside kafkade-store are its own tests'.

use std::path::{Path, PathBuf};

use kafkade_testkit::interrupt::{Interruption, Summary};
use kafkade_testkit::this_test;
use kora_library::MemoryStore;
use kora_library::change::{Batch, Op};
use kora_library::model::{FailureReason, LastRefresh};
use kora_library::store::LibraryStore;

use crate::EncryptedStore;
use crate::tests::support::{
    Contents, KEY, MARKER, address, changes, contents, episode, episode_id, key, seed_batch, show,
    show_id,
};

/// The library's folder inside a run's folder.
fn library(dir: &Path) -> PathBuf {
    dir.join("library")
}

/// Print a qualifying test's stops, for SC-002's evidence.
fn report(test: &str, summary: Summary) {
    println!(
        "kora-shared-checks: {test} points={} runs={}",
        summary.points, summary.runs
    );
}

/// Changes to an existing library: each reopens with exactly the state before or
/// after it. A refusal or a missing library fails the run. These alone count
/// towards SC-002.
mod changes {
    use super::*;

    #[derive(Debug, Clone, Copy)]
    enum Change {
        AddShow,
        Refresh,
        Import,
        Advance,
        Seek,
        Played,
        Unplayed,
        QueueInsert,
        QueueMove,
        QueueRemove,
        RemoveShow,
    }

    /// The seeded library's counter is 5.
    fn batch(change: Change) -> Batch {
        let op = |op| Batch {
            changes: changes(6, vec![op]),
            ..Batch::default()
        };
        match change {
            Change::AddShow => Batch {
                changes: changes(6, vec![Op::Subscribe { show: show_id(3) }]),
                write_shows: vec![show(3)],
                write_episodes: vec![episode(5, 3), episode(6, 3)],
                ..Batch::default()
            },
            Change::Refresh => {
                let mut moved = show(2);
                moved.address = address("https://moved.example.com/KORAMARKER006MOVED.xml");
                moved.previous_addresses = vec![show(2).address];
                moved.last_refresh = LastRefresh::Failed(FailureReason::Malformed);
                let mut changed = episode(4, 2);
                changed.title = format!("{MARKER} refreshed title");
                changed.in_feed = false;
                Batch {
                    write_shows: vec![moved],
                    write_episodes: vec![changed, episode(7, 2), episode(8, 2)],
                    ..Batch::default()
                }
            }
            Change::Import => {
                let ids: Vec<u8> = (10..210).map(|n| n as u8).collect();
                Batch {
                    changes: changes(
                        6,
                        ids.iter()
                            .map(|n| Op::Subscribe { show: show_id(*n) })
                            .collect(),
                    ),
                    write_shows: ids.iter().map(|n| show(*n)).collect(),
                    write_episodes: ids.iter().map(|n| episode(*n, *n)).collect(),
                    ..Batch::default()
                }
            }
            Change::Advance => op(Op::Advance {
                episode: episode_id(2),
                position_ms: 900_000,
            }),
            Change::Seek => op(Op::Seek {
                episode: episode_id(3),
                position_ms: 42_000,
            }),
            Change::Played => op(Op::MarkPlayed {
                episode: episode_id(3),
            }),
            Change::Unplayed => op(Op::MarkUnplayed {
                episode: episode_id(1),
            }),
            Change::QueueInsert => op(Op::QueueInsert {
                episode: episode_id(4),
                index: "a".into(),
            }),
            Change::QueueMove => op(Op::QueueMove {
                episode: episode_id(1),
                index: "Z".into(),
            }),
            Change::QueueRemove => op(Op::QueueRemove {
                episode: episode_id(1),
            }),
            Change::RemoveShow => Batch {
                changes: changes(6, vec![Op::Unsubscribe { show: show_id(1) }]),
                delete_shows: vec![show_id(1)],
                delete_episodes: vec![episode_id(1), episode_id(2), episode_id(3)],
                ..Batch::default()
            },
        }
    }

    /// The state before and after `change`, from `MemoryStore`.
    fn expected(change: Change) -> (Contents, Contents) {
        let memory = MemoryStore::new();
        memory.commit(seed_batch()).unwrap();
        let before = contents(&memory);
        memory.commit(batch(change)).unwrap();
        (before, contents(&memory))
    }

    fn run(test: &str, change: Change) {
        let summary = Interruption::new()
            .setup(|dir| {
                std::fs::create_dir(library(dir)).unwrap();
                let store = EncryptedStore::create(&library(dir), &key()).unwrap();
                store.commit(seed_batch()).unwrap();
            })
            .operation(move |dir| {
                let store = EncryptedStore::open(&library(dir), &key()).unwrap();
                store.commit(batch(change)).unwrap();
            })
            .check(move |dir, _stop| {
                let Ok(store) = EncryptedStore::open(&library(dir), &key()) else {
                    return Err("refused");
                };
                let (before, after) = expected(change);
                let now = contents(&store);
                if now == before || now == after {
                    Ok(())
                } else {
                    Err("neither-before-nor-after")
                }
            })
            .marker(MARKER)
            .secret(&KEY)
            .witness(crate::tests::witness())
            .expect_points(&[
                "kora.before-open",
                "kora.after-open",
                "kora.before-commit",
                "kora.after-commit",
            ])
            .expect_ticks()
            .run(test);
        report(test, summary);
    }

    #[test]
    fn add_a_show() {
        run(&this_test!(), Change::AddShow);
    }

    #[test]
    fn refresh() {
        run(&this_test!(), Change::Refresh);
    }

    #[test]
    fn import_sized_batch() {
        run(&this_test!(), Change::Import);
    }

    #[test]
    fn advance() {
        run(&this_test!(), Change::Advance);
    }

    #[test]
    fn seek() {
        run(&this_test!(), Change::Seek);
    }

    #[test]
    fn played() {
        run(&this_test!(), Change::Played);
    }

    #[test]
    fn unplayed() {
        run(&this_test!(), Change::Unplayed);
    }

    #[test]
    fn queue_insert() {
        run(&this_test!(), Change::QueueInsert);
    }

    #[test]
    fn queue_move() {
        run(&this_test!(), Change::QueueMove);
    }

    #[test]
    fn queue_remove() {
        run(&this_test!(), Change::QueueRemove);
    }

    #[test]
    fn remove_a_show() {
        run(&this_test!(), Change::RemoveShow);
    }
}

include!("startup_checks.rs");
