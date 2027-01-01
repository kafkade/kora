//! Spec 008 FR-008 and SC-004 (D1 A, contracts/lease.md): while another holder
//! has the library's lease, exclusive or shared, kora's create and open wait,
//! then report `Busy`, and change nothing but, at most, creating the lease's
//! empty file. One process can hold one lease per path: a second waits for the
//! first, as another process would (kafkade-store's `Lease`), so these rounds
//! run in this process with a short wait; `tests/busy.rs` checks a second
//! process.

use std::time::Duration;

use kafkade_store::{Lease, LeaseError};
use kora_library::store::LibraryStore;

use crate::store::LEASE_WAIT_FOR_TESTS;
use crate::tests::paths;
use crate::tests::support::{
    TempFolder, files, files_but_lease, key, lease_name, new_library, seed_batch,
};
use crate::{EncryptedStore, OpenFailure, Phase, Refusal};

const ROUNDS: usize = 100;

/// A holder of the library's lease, exclusive or shared. It may wait: other
/// tests in this process start child processes, which briefly share every open
/// file, the lease's included, until they start their own program.
fn hold(folder: &std::path::Path, exclusive: bool) -> Lease {
    let db = paths(folder).database().to_path_buf();
    let wait = Duration::from_secs(5);
    if exclusive {
        Lease::exclusive(&db, wait).unwrap()
    } else {
        Lease::shared(&db, wait).unwrap()
    }
}

#[test]
fn lease_held_elsewhere_is_busy() {
    LEASE_WAIT_FOR_TESTS.with(|wait| wait.set(Some(Duration::from_millis(5))));
    let (opened_folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    drop(store);
    let empty = TempFolder::new();

    for exclusive in [true, false] {
        for round in 0..ROUNDS {
            let holder = hold(opened_folder.path(), exclusive);
            let before = files(opened_folder.path());
            assert_eq!(
                EncryptedStore::open(opened_folder.path(), &key()).unwrap_err(),
                OpenFailure::refused(Refusal::Busy),
                "open, exclusive {exclusive}, round {round}"
            );
            assert_eq!(files(opened_folder.path()), before, "open changed nothing");

            let held = hold(empty.path(), exclusive);
            let failure = EncryptedStore::create(empty.path(), &key()).unwrap_err();
            assert_eq!(
                (failure.phase, failure.category),
                (Phase::CreationFailed, Refusal::Busy),
                "create, exclusive {exclusive}, round {round}"
            );
            assert_eq!(
                files(empty.path()).into_keys().collect::<Vec<_>>(),
                ["library.db.lease"],
                "create left only the lease's file"
            );
            drop((holder, held));
        }
    }

    // Free again, both work.
    let store = EncryptedStore::open(opened_folder.path(), &key()).unwrap();
    drop(store);
    drop(EncryptedStore::create(empty.path(), &key()).unwrap());
    LEASE_WAIT_FOR_TESTS.with(|wait| wait.set(None));
}

#[test]
fn a_missing_folder_keeps_its_category() {
    // L36: the lease isn't taken where the folder is missing, and nothing is
    // created; opening and creating keep the categories they had before.
    let outer = TempFolder::new();
    let missing = outer.path().join("missing");
    assert_eq!(
        EncryptedStore::open(&missing, &key()).unwrap_err(),
        OpenFailure::refused(Refusal::LibraryMissing)
    );
    let failure = EncryptedStore::create(&missing, &key()).unwrap_err();
    assert_eq!(
        (failure.phase, failure.category),
        (Phase::CreationFailed, Refusal::Failed)
    );
    assert!(!missing.exists());
    assert!(matches!(
        Lease::exclusive(&missing.join("library.db"), Duration::ZERO),
        Err(LeaseError::File(_))
    ));
}

/// Spec 008 SC-002: comparisons leave out only an empty lease file; a lease
/// file with any byte, or any other new file, still shows.
#[test]
fn only_an_empty_lease_file_is_left_out() {
    let folder = TempFolder::new();
    std::fs::write(folder.path().join("library.db"), b"x").unwrap();
    let before = files_but_lease(folder.path());
    std::fs::write(folder.path().join(lease_name()), b"").unwrap();
    assert_eq!(files_but_lease(folder.path()), before);
    std::fs::write(folder.path().join(lease_name()), b"1").unwrap();
    assert_ne!(files_but_lease(folder.path()), before);
    std::fs::write(folder.path().join(lease_name()), b"").unwrap();
    std::fs::write(folder.path().join("library.db.other"), b"").unwrap();
    assert_ne!(files_but_lease(folder.path()), before);
}

/// Spec 008 plan Revision 2: the folder hold is the lease, exclusively, and
/// names the lease's file; while it is held nothing else takes the lease.
#[test]
fn folder_hold_is_the_exclusive_lease() {
    LEASE_WAIT_FOR_TESTS.with(|wait| wait.set(Some(Duration::from_millis(5))));
    let folder = TempFolder::new();
    let hold = crate::FolderHold::take(folder.path()).unwrap();
    assert_eq!(hold.file_name(), lease_name());
    assert!(folder.path().join(lease_name()).exists());
    assert_eq!(
        EncryptedStore::create(folder.path(), &key()).unwrap_err(),
        OpenFailure::creation_failed(Refusal::Busy)
    );
    drop(hold);
    drop(EncryptedStore::create(folder.path(), &key()).unwrap());
    let outer = TempFolder::new();
    assert!(crate::FolderHold::take(&outer.path().join("missing")).is_err());
    LEASE_WAIT_FOR_TESTS.with(|wait| wait.set(None));
}
