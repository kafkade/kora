//! Failures after an accepted library began maintenance close it as
//! `maintenance_failed`, with only the changes contracts/refusals.md § After
//! maintenance began lists, and none deletes or replaces library data.

use std::fs;

use kora_library::MemoryStore;
use kora_library::store::LibraryStore;

use crate::store::{FAULT_FILL, open_in};
use crate::tests::support::{KEY, contents, files, key, new_library, seed_batch};
use crate::tests::{make_read_only, make_writable, paths, raw, set_with_second_step};
use crate::{EncryptedStore, OpenFailure, Refusal};

fn seeded() -> crate::tests::support::TempFolder {
    let (folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    folder
}

fn user_version(folder: &std::path::Path) -> i64 {
    raw(paths(folder).database(), &KEY, false)
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .unwrap()
}

#[test]
fn maintenance_faults() {
    let memory = MemoryStore::new();
    memory.commit(seed_batch()).unwrap();
    let seeded_contents = contents(&memory);

    // A migration step fails on a library part way through the set: the steps
    // before it stay, the failed one is rolled back.
    let folder = seeded();
    let broken = set_with_second_step("CREATE TABLE half (x); INSERT INTO nowhere VALUES (1);");
    let failure = open_in(folder.path(), &key(), &broken).unwrap_err();
    assert_eq!(failure, OpenFailure::maintenance_failed(Refusal::Failed));
    assert_eq!(user_version(folder.path()), 1);
    assert!(!paths(folder.path()).journal().exists());
    let store = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(contents(&store), seeded_contents);
    drop(store);

    // A key-check repair that fails: nothing else is written.
    let folder = seeded();
    fs::remove_file(paths(folder.path()).key_check()).unwrap();
    let before = files(folder.path());
    if make_read_only(folder.path()) {
        let failure = EncryptedStore::open(folder.path(), &key()).unwrap_err();
        make_writable(folder.path());
        assert_eq!(failure.phase, crate::Phase::MaintenanceFailed);
        assert_eq!(files(folder.path()), before);
    }

    // A fault in the folded-title fill: nothing from the fill, which is one
    // transaction; the library is otherwise as it was.
    let folder = seeded();
    raw(paths(folder.path()).database(), &KEY, false)
        .execute_batch("UPDATE episode SET folded_title = NULL;")
        .unwrap();
    FAULT_FILL.with(|fault| fault.set(true));
    let failure = EncryptedStore::open(folder.path(), &key()).unwrap_err();
    assert_eq!(failure, OpenFailure::maintenance_failed(Refusal::Failed));
    let unfilled: i64 = raw(paths(folder.path()).database(), &KEY, false)
        .query_row(
            "SELECT count(*) FROM episode WHERE folded_title IS NULL",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(unfilled, 4, "the fill was rolled back whole");
    let store = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(contents(&store), seeded_contents);
}
