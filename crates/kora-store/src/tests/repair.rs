//! FR-007: an interrupted write is repaired only with a matching key check, and
//! a key check is repaired only once table B accepted the library, before any
//! other write (L10–L14, L17; B10, B11; research R34, R41).

use std::fs;

use kafkade_testkit::interrupt::Interruption;
use kafkade_testkit::this_test;
use kora_library::MemoryStore;
use kora_library::store::LibraryStore;

use crate::store::{BEFORE_KEY_CHECK_REPAIR, STORE_CALLS, open_in};
use crate::tests::support::{
    KEY, MARKER, OTHER_KEY, TempFolder, contents, files, key, new_library, seed_batch,
};
use crate::tests::{
    interrupt_a_write, make_read_only, make_writable, paths, set_with_second_step, write_key_check,
    write_newer_key_check,
};
use crate::{EncryptedStore, OpenFailure, Phase, Refusal};

fn seeded_library() -> (TempFolder, crate::tests::support::Contents) {
    let (folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    let seeded = contents(&store);
    drop(store);
    (folder, seeded)
}

#[test]
fn journal_repaired_only_with_matching_key_check() {
    // L13, B11: a matching key check allows the rollback, with its notice.
    let (folder, seeded) = seeded_library();
    interrupt_a_write(folder.path(), &KEY);
    let store = EncryptedStore::open(folder.path(), &key()).unwrap();
    assert_eq!(contents(&store), seeded);
    let notices = store.notices();
    assert!(notices.journal_repaired && !notices.key_check_repaired);
    assert!(!store.notices().journal_repaired, "a notice is given once");
    drop(store);
    assert!(!paths(folder.path()).journal().exists());

    // L12, L14, B10: without a matching key check, nothing is repaired or
    // changed.
    type Spoil = fn(&std::path::Path);
    let spoilers: [(&str, Spoil); 3] = [
        ("missing", |folder| {
            fs::remove_file(paths(folder).key_check()).unwrap()
        }),
        ("another key's", |folder| {
            write_key_check(folder, &OTHER_KEY)
        }),
        ("unreadable", |folder| {
            fs::write(paths(folder).key_check(), b"KCHK").unwrap()
        }),
    ];
    for (name, spoil) in spoilers {
        let (folder, _) = seeded_library();
        interrupt_a_write(folder.path(), &KEY);
        spoil(folder.path());
        let before = files(folder.path());
        let failure = EncryptedStore::open(folder.path(), &key()).unwrap_err();
        assert_eq!(
            failure,
            OpenFailure::refused(Refusal::NeedsRepair),
            "{name}"
        );
        assert_eq!(files(folder.path()), before, "{name}: nothing changed");
    }
}

#[test]
fn key_check_repaired_after_classification() {
    // L10, repair succeeds: the notice, and the library as it was.
    for spoil in ["missing", "another key's"] {
        let (folder, seeded) = seeded_library();
        match spoil {
            "missing" => fs::remove_file(paths(folder.path()).key_check()).unwrap(),
            _ => write_key_check(folder.path(), &OTHER_KEY),
        }
        let store = EncryptedStore::open(folder.path(), &key()).unwrap();
        assert!(store.notices().key_check_repaired, "{spoil}");
        assert_eq!(contents(&store), seeded);
        drop(store);
        assert!(
            !EncryptedStore::open(folder.path(), &key())
                .unwrap()
                .notices()
                .key_check_repaired
        );
    }

    // L10, repair fails: maintenance_failed, and no other write.
    let (folder, _) = seeded_library();
    fs::remove_file(paths(folder.path()).key_check()).unwrap();
    let before = files(folder.path());
    if make_read_only(folder.path()) {
        let failure = EncryptedStore::open(folder.path(), &key()).unwrap_err();
        make_writable(folder.path());
        assert_eq!(failure.phase, Phase::MaintenanceFailed);
        assert_eq!(failure.category, Refusal::Failed);
        assert_eq!(files(folder.path()), before);
        let store = EncryptedStore::open(folder.path(), &key()).unwrap();
        assert!(
            store.notices().key_check_repaired,
            "tried again at the next launch"
        );
    }
}

#[test]
fn key_check_newer_during_repair() {
    // L17: the key check read again during the repair is a newer version.
    let (folder, seeded) = seeded_library();
    fs::remove_file(paths(folder.path()).key_check()).unwrap();
    let path = folder.path().to_path_buf();
    BEFORE_KEY_CHECK_REPAIR.with(|hook| {
        *hook.borrow_mut() = Some(Box::new(move || write_newer_key_check(&path, &KEY)));
    });
    let before_database = fs::read(paths(folder.path()).database()).unwrap();
    let failure = EncryptedStore::open(folder.path(), &key()).unwrap_err();
    assert_eq!(failure, OpenFailure::maintenance_failed(Refusal::NewerKora));
    assert_eq!(
        fs::read(paths(folder.path()).database()).unwrap(),
        before_database,
        "no migration or listener write"
    );
    assert!(!paths(folder.path()).journal().exists());
    // The newer key check stays, so the next launch refuses before any open.
    let refused = EncryptedStore::open(folder.path(), &key()).unwrap_err();
    assert_eq!(refused, OpenFailure::refused(Refusal::NewerKora));
    let _ = seeded;
}

/// A later step, applied after a key-check repair, stopped at every point and
/// at ticks: reopening rolls the step back and finishes it (research R34).
#[test]
fn migration_stop_after_key_check_repair() {
    static SECOND: &str = "CREATE TABLE second_step (x BLOB);
        WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 200)
        INSERT INTO second_step SELECT randomblob(2000) FROM n;";
    let test = this_test!();
    Interruption::new()
        .setup(|dir| {
            fs::create_dir(dir.join("library")).unwrap();
            let store = EncryptedStore::create(&dir.join("library"), &key()).unwrap();
            store.commit(seed_batch()).unwrap();
            drop(store);
            fs::remove_file(paths(&dir.join("library")).key_check()).unwrap();
        })
        .operation(|dir| {
            let set = set_with_second_step(SECOND);
            open_in(&dir.join("library"), &key(), &set).unwrap();
        })
        .check(|dir, _stop| {
            let set = set_with_second_step(SECOND);
            let Ok(store) = open_in(&dir.join("library"), &key(), &set) else {
                return Err("refused");
            };
            let memory = MemoryStore::new();
            memory.commit(seed_batch()).unwrap();
            if contents(&store) != contents(&memory) {
                return Err("library-changed");
            }
            let steps: i64 = store
                .with_connection(|conn| {
                    conn.query_row("SELECT count(*) FROM second_step", [], |row| row.get(0))
                })
                .ok_or("closed")?
                .map_err(|_| "second-step-missing")?;
            if steps == 200 {
                Ok(())
            } else {
                Err("second-step-half-done")
            }
        })
        .marker(MARKER)
        .secret(&KEY)
        .witness(crate::tests::witness())
        .expect_points(&["kora.before-open", "kora.after-open"])
        .expect_ticks()
        .run(&test);
}

/// Spec 008 FR-009 (D2 A): a library needing rollback is decided from the
/// header the rollback restored, inspected and opened once: accepted with the
/// repaired-write notice, or refused with `rolled_back` set.
#[test]
fn rollback_decides_in_one_open() {
    let open_counted = |folder: &std::path::Path| {
        STORE_CALLS.with(|calls| calls.set((0, 0)));
        let result = EncryptedStore::open(folder, &key());
        (result, STORE_CALLS.with(|calls| calls.get()))
    };

    let (folder, seeded) = seeded_library();
    interrupt_a_write(folder.path(), &KEY);
    let (opened, calls) = open_counted(folder.path());
    let store = opened.unwrap();
    assert_eq!(calls, (1, 1), "inspected, then opened once");
    assert_eq!(contents(&store), seeded);
    assert!(store.notices().journal_repaired);
    drop(store);

    for (pragma, expected) in [
        ("PRAGMA user_version = 99;", Refusal::NewerKora),
        ("PRAGMA application_id = 12345;", Refusal::NotKoraLibrary),
    ] {
        let (folder, _) = seeded_library();
        let conn = crate::tests::raw(paths(folder.path()).database(), &KEY, false);
        conn.execute_batch(pragma).unwrap();
        drop(conn);
        interrupt_a_write(folder.path(), &KEY);
        let (refused, calls) = open_counted(folder.path());
        assert_eq!(
            refused.unwrap_err(),
            OpenFailure {
                rolled_back: true,
                ..OpenFailure::refused(expected)
            },
            "{pragma}"
        );
        assert_eq!(calls, (1, 1), "{pragma}: inspected, then opened once");
        assert!(
            !paths(folder.path()).journal().exists(),
            "{pragma}: rolled back"
        );
    }
}
