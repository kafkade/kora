//! data-model.md `OpenFailure.phase`, one case per phase and per `CreateError`
//! variant, comparing the folder before and after; then the next launch's step,
//! read from the disk (contracts/refusals.md § When creating fails; research
//! R29, R36, R47).

use std::fs;

use std::path::Path;

use kafkade_store::{CreateError, OpenError, WRITING_KEY_CHECK};
use kora_library::store::LibraryStore;

use crate::schema::SET;
use crate::store::{FAULT_FILL, after_create, create_in, exclusive_lease};
use crate::tests::launcher::Root;
use crate::tests::support::{
    KEY, OTHER_KEY, TempFolder, files, key, names, names_but_lease, new_library, other_key,
    seed_batch,
};
use crate::tests::{
    creating_leftovers, finished_library, make_read_only, make_writable, name, paths, raw,
    set_with_second_step, write_key_check,
};
use crate::{EncryptedStore, OpenFailure, Phase, PointerState, Refusal, StepKind};

/// A root whose first creation stopped after saving its key: pointer
/// `creating`, the folder, and the key item.
fn stopped_after_the_key(root: &Root) -> [u8; 16] {
    let id = [0x77; 16];
    root.write_pointer(&id, PointerState::Creating, false)
        .unwrap();
    fs::create_dir_all(root.folder(&id)).unwrap();
    fs::create_dir_all(root.0.join("keychain")).unwrap();
    fs::write(
        root.0
            .join("keychain")
            .join(format!("database.{}", crate::library_folder_name(&id))),
        KEY,
    )
    .unwrap();
    id
}

/// The next launch takes `kind` and opens the one library with the saved key.
fn next_launch(root: &Root, id: &[u8; 16], kind: StepKind, mark_created: bool) {
    let launched = root.launch();
    let step = launched.step();
    assert_eq!(
        (step.kind, step.make_key, step.mark_created),
        (kind, false, mark_created)
    );
    drop(launched.store());
    assert_eq!(root.key(id).expose(), &KEY, "the same key item");
    assert_eq!(root.library_folders(), vec![crate::library_folder_name(id)]);
}

#[test]
fn failure_phases_refused_changes_nothing() {
    let (folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    drop(store);
    let before = files(folder.path());
    let failure = EncryptedStore::open(folder.path(), &other_key()).unwrap_err();
    assert_eq!(failure.phase, Phase::Refused);
    assert!(!failure.rolled_back);
    assert_eq!(files(folder.path()), before);
}

#[test]
fn failure_phases_not_created() {
    let temp = TempFolder::new();
    let root = Root(temp.path().to_path_buf());
    let id = stopped_after_the_key(&root);
    let folder = root.folder(&id);
    if !make_read_only(&folder) {
        return;
    }
    let failure = EncryptedStore::create(&folder, &key()).unwrap_err();
    make_writable(&folder);
    assert_eq!(failure.phase, Phase::CreationFailed);
    assert_eq!(names(&folder), Vec::<String>::new(), "nothing at the path");
    next_launch(&root, &id, StepKind::ContinueCreating, false);
}

#[test]
fn failure_phases_migration_failed() {
    let temp = TempFolder::new();
    let root = Root(temp.path().to_path_buf());
    let id = stopped_after_the_key(&root);
    let folder = root.folder(&id);
    // Earlier leftovers of the store's own, which `create` clears first.
    let (leftover, journal) = creating_leftovers(&folder, "0011223344556677");
    fs::write(folder.join(leftover), b"made up").unwrap();
    fs::write(folder.join(journal), b"made up").unwrap();
    let broken = set_with_second_step("INSERT INTO nowhere VALUES (1);");
    let failure = create_in(&folder, &key(), &broken).unwrap_err();
    assert_eq!(failure, OpenFailure::creation_failed(Refusal::Failed));
    let left = names_but_lease(&folder);
    assert!(
        left.iter()
            .all(|name| paths(&folder).leftover(name.as_ref()).is_some()),
        "only the store's leftovers, if any: {left:?}"
    );
    next_launch(&root, &id, StepKind::ContinueCreating, false);
    assert_eq!(names_but_lease(&folder), finished_library(&folder));
}

#[test]
fn failure_phases_published_without_key_check() {
    // The library at its path without its key check: opened in the same call,
    // the key check written first.
    let (folder, store) = new_library();
    drop(store);
    fs::remove_file(paths(folder.path()).key_check()).unwrap();
    let error = CreateError::PublishedWithoutKeyCheck(OpenError::File(std::io::ErrorKind::Other));
    let store = after_create(
        Err(error),
        folder.path(),
        &key(),
        &SET,
        lease(folder.path()),
    )
    .unwrap();
    assert!(store.notices().key_check_repaired);
    assert_eq!(store.counter(), Ok(0));

    // Opening it fails too: creation_failed, and the next launch opens it (A16).
    let temp = TempFolder::new();
    let root = Root(temp.path().to_path_buf());
    let id = stopped_after_the_key(&root);
    let folder = root.folder(&id);
    drop(EncryptedStore::create(&folder, &key()).unwrap());
    fs::remove_file(paths(&folder).key_check()).unwrap();
    if !make_read_only(&folder) {
        return;
    }
    let before = files(&folder);
    let error = CreateError::PublishedWithoutKeyCheck(OpenError::File(std::io::ErrorKind::Other));
    let failure = after_create(Err(error), &folder, &key(), &SET, lease(&folder)).unwrap_err();
    make_writable(&folder);
    assert_eq!(failure, OpenFailure::creation_failed(Refusal::Failed));
    assert_eq!(files(&folder), before);
    next_launch(&root, &id, StepKind::Open, true);
}

#[test]
fn failure_phases_published() {
    let (folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    drop(store);
    let store = after_create(
        Err(CreateError::Published(OpenError::Busy)),
        folder.path(),
        &key(),
        &SET,
        lease(folder.path()),
    )
    .unwrap();
    assert_eq!(store.counter(), Ok(5));
    assert_eq!(store.notices(), Default::default());
}

#[test]
fn failure_phases_key_check_repair_leftovers() {
    // A failed key-check repair may leave the old key check, the new one, or a
    // leftover beside either; the next launch reads which and goes on.
    let leftover = format!(
        "{}{WRITING_KEY_CHECK}0123456789abcdef",
        name(paths(Path::new(".")).database())
    );
    for (old, repaired) in [(true, true), (false, false)] {
        let (folder, store) = new_library();
        drop(store);
        if old {
            write_key_check(folder.path(), &OTHER_KEY);
        }
        fs::write(folder.path().join(&leftover), b"part of a key check").unwrap();
        let store = EncryptedStore::open(folder.path(), &key()).unwrap();
        assert_eq!(store.notices().key_check_repaired, repaired);
        drop(store);
        // A key-check write removes the store's earlier key-check leftovers;
        // nothing else does.
        assert_eq!(names(folder.path()).contains(&leftover), !repaired);
    }
}

#[test]
fn failure_phases_maintenance_failed() {
    // A fault in the folded-title fill: the library closes; only what the fill
    // would have written is missing, and the next launch fills it.
    let (folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    drop(store);
    raw(paths(folder.path()).database(), &KEY, false)
        .execute_batch("UPDATE show SET folded_title = NULL;")
        .unwrap();
    let before = files(folder.path());
    FAULT_FILL.with(|fault| fault.set(true));
    let failure = EncryptedStore::open(folder.path(), &key()).unwrap_err();
    assert_eq!(failure, OpenFailure::maintenance_failed(Refusal::Failed));
    let after = files(folder.path());
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>()
    );
    let store = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(
        store
            .search("koramarker006showtitle001", 10)
            .unwrap()
            .shows
            .len(),
        1
    );
}

/// The exclusive lease `create_in` holds when it calls `after_create`.
fn lease(folder: &std::path::Path) -> kafkade_store::Lease {
    exclusive_lease(&folder.join(crate::DATABASE)).unwrap()
}
