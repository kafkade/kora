//! FR-008, FR-010 and SC-003: every refusing row of the vault format's local
//! library table and of contracts/launch.md table B, from real libraries made
//! with made-up keys. A refusal leaves every file byte for byte as it was, except
//! the stated rollback exception (`rolled_back`).

use std::fs;
use std::path::Path;

use kafkade_store::{OpenError, SqliteFailure, StepId, StoreError, UnsafeEngine};
use kora_library::store::LibraryStore;
use rusqlite::Connection;

use crate::tests::support::{
    KEY, OTHER_KEY, TempFolder, contents, files, files_but_lease, key, new_library, other_key,
    seed_batch,
};
use crate::tests::{
    blank_database, interrupt_a_write, make_writable, paths, raw, write_key_check,
    write_newer_key_check,
};
use crate::{EncryptedStore, OpenFailure, Refusal, open_error, store_error};

/// A seeded kora library, edited afterwards through a connection of the test's
/// own.
fn library_with(edit: impl FnOnce(&Connection)) -> TempFolder {
    let (folder, store) = new_library();
    store.commit(seed_batch()).unwrap();
    drop(store);
    let conn = raw(paths(folder.path()).database(), &KEY, false);
    edit(&conn);
    drop(conn);
    folder
}

/// Opening refuses with `expected`, changing no file but, at most, creating
/// the lease's empty one (spec 008 FR-008).
fn refused(folder: &Path, key: &kafkade_crypt::DatabaseKey, expected: Refusal) {
    let before = files_but_lease(folder);
    let failure = EncryptedStore::open(folder, key).unwrap_err();
    assert_eq!(failure, OpenFailure::refused(expected));
    assert_eq!(
        files_but_lease(folder),
        before,
        "{expected:?}: a refusal changes nothing"
    );
}

/// Opening refuses with `expected` after rolling back an interrupted write: the
/// journal is gone, and the database holds what was committed and nothing of
/// the write. SQLCipher writes the restored pages with new IVs, so the check
/// reads them rather than comparing bytes.
fn refused_once_rolled_back(folder: &Path, expected: Refusal) {
    let committed = schema(folder);
    interrupt_a_write(folder, &KEY);
    assert!(paths(folder).journal().exists());
    let failure = EncryptedStore::open(folder, &key()).unwrap_err();
    assert_eq!(
        failure,
        OpenFailure {
            rolled_back: true,
            ..OpenFailure::refused(expected)
        }
    );
    assert!(!paths(folder).journal().exists(), "rolled back");
    assert_eq!(schema(folder), committed);
}

/// The database's header values and schema, read through a connection of the
/// test's own.
fn schema(folder: &Path) -> (i64, i64, Vec<String>) {
    let conn = raw(paths(folder).database(), &KEY, false);
    let header = |pragma: &str| {
        conn.query_row(pragma, [], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    let mut names: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_schema ORDER BY name")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    names.retain(|name| !name.starts_with("sqlite_"));
    (
        header("PRAGMA application_id"),
        header("PRAGMA user_version"),
        names,
    )
}

/// A copy of a write-ahead-log library's files, taken while its writer is still
/// open, so the log and its index are there.
fn wal_library(with_log: bool, stray_journal: Option<&[u8]>) -> TempFolder {
    let staging = library_with(|conn| {
        conn.execute_batch("PRAGMA journal_mode = WAL; CREATE TABLE extra (x);")
            .unwrap();
    });
    let folder = TempFolder::new();
    let from = paths(staging.path());
    let to = paths(folder.path());
    if with_log {
        let conn = raw(from.database(), &KEY, false);
        conn.execute_batch(
            "PRAGMA wal_autocheckpoint = 0; INSERT INTO extra VALUES (randomblob(5000));",
        )
        .unwrap();
        fs::copy(from.database(), to.database()).unwrap();
        fs::copy(from.log(), to.log()).unwrap();
        fs::copy(from.log_index(), to.log_index()).unwrap();
        drop(conn);
    } else {
        fs::copy(from.database(), to.database()).unwrap();
    }
    fs::copy(from.key_check(), to.key_check()).unwrap();
    if let Some(journal) = stray_journal {
        fs::write(to.journal(), journal).unwrap();
    }
    folder
}

#[test]
fn refusal_table() {
    // L1–L3, L19, L20: unsafe database code, through the mapping.
    for kind in [
        UnsafeEngine::NotSqlcipher,
        UnsafeEngine::TooOld,
        UnsafeEngine::WrongProvider,
        UnsafeEngine::KeySupportNotBuilt,
        UnsafeEngine::TemporaryFiles,
    ] {
        assert_eq!(
            open_error(OpenError::UnsafeEngine(kind)),
            Refusal::UnsafeDatabaseCode
        );
    }
    // L4: the library's other files without its database.
    let folder = TempFolder::new();
    write_key_check(folder.path(), &KEY);
    fs::write(paths(folder.path()).journal(), b"").unwrap();
    refused(folder.path(), &key(), Refusal::LibraryMissing);
    // L5: an empty file; L6: an unencrypted SQLite database.
    let folder = TempFolder::new();
    fs::write(paths(folder.path()).database(), b"").unwrap();
    refused(folder.path(), &key(), Refusal::NotEncrypted);
    let folder = TempFolder::new();
    Connection::open(paths(folder.path()).database())
        .unwrap()
        .execute_batch("CREATE TABLE plain (x); INSERT INTO plain VALUES ('KORAMARKER006');")
        .unwrap();
    refused(folder.path(), &key(), Refusal::NotEncrypted);
    // L7: the wrong key, which the key check doesn't match.
    let folder = library_with(|_| {});
    refused(folder.path(), &other_key(), Refusal::WrongKey);
    // L8: damage the key check can't explain.
    let folder = library_with(|_| {});
    let mut bytes = fs::read(paths(folder.path()).database()).unwrap();
    for byte in &mut bytes[200..400] {
        *byte ^= 0xff;
    }
    fs::write(paths(folder.path()).database(), bytes).unwrap();
    refused(folder.path(), &key(), Refusal::Damaged);
    // L9: the wrong key, with no key check to tell.
    let folder = library_with(|_| {});
    fs::remove_file(paths(folder.path()).key_check()).unwrap();
    refused(folder.path(), &other_key(), Refusal::WrongKeyOrDamaged);
    // L12, L14: an interrupted write without a matching key check.
    let folder = library_with(|_| {});
    interrupt_a_write(folder.path(), &KEY);
    write_key_check(folder.path(), &OTHER_KEY);
    refused(folder.path(), &key(), Refusal::NeedsRepair);
    // L16: creating where a library's files are.
    for file in ["database", "journal", "key check"] {
        let folder = TempFolder::new();
        let files_ = paths(folder.path());
        let path = match file {
            "database" => files_.database(),
            "journal" => files_.journal(),
            _ => files_.key_check(),
        };
        fs::write(path, b"made up").unwrap();
        let before = files_but_lease(folder.path());
        let failure = EncryptedStore::create(folder.path(), &key()).unwrap_err();
        assert_eq!(
            failure,
            OpenFailure::creation_failed(Refusal::AlreadyExists),
            "{file}"
        );
        assert_eq!(files_but_lease(folder.path()), before);
    }
    // The rest of the mapping.
    for (error, category) in [
        (OpenError::NotFound, Refusal::LibraryMissing),
        (OpenError::Busy, Refusal::Busy),
        (OpenError::CantWrite, Refusal::CantWrite),
        (OpenError::KeyCheckNewer, Refusal::NewerKora),
        (OpenError::KeyCheckFine, Refusal::Failed),
        (
            OpenError::File(std::io::ErrorKind::PermissionDenied),
            Refusal::Failed,
        ),
        (
            OpenError::File(std::io::ErrorKind::StorageFull),
            Refusal::CantWrite,
        ),
        (
            OpenError::Database(SqliteFailure::from_code(rusqlite::ffi::SQLITE_BUSY)),
            Refusal::Busy,
        ),
        (
            OpenError::Database(SqliteFailure::from_code(rusqlite::ffi::SQLITE_FULL)),
            Refusal::CantWrite,
        ),
        (
            OpenError::Database(SqliteFailure::from_code(rusqlite::ffi::SQLITE_IOERR_READ)),
            Refusal::Failed,
        ),
    ] {
        assert_eq!(open_error(error), category, "{error:?}");
    }
}

/// Spec 008 FR-003: on kafkade-core v0.4.0, a SQLite failure from inspecting,
/// opening or the migration runner keeps the category kora gave it before
/// (data-model.md `Storage failure category`).
#[test]
fn store_error_categories() {
    use rusqlite::ffi;
    const STEP: StepId = StepId {
        set: "kora",
        step: 1,
        name: "initial schema",
    };
    for (code, category) in [
        (ffi::SQLITE_BUSY, Refusal::Busy),
        (ffi::SQLITE_BUSY_SNAPSHOT, Refusal::Busy),
        (ffi::SQLITE_LOCKED, Refusal::Busy),
        (ffi::SQLITE_FULL, Refusal::CantWrite),
        (ffi::SQLITE_READONLY, Refusal::CantWrite),
        (ffi::SQLITE_READONLY_DBMOVED, Refusal::CantWrite),
        (ffi::SQLITE_CORRUPT, Refusal::Failed),
        (ffi::SQLITE_NOTADB, Refusal::Failed),
        (ffi::SQLITE_IOERR_WRITE, Refusal::Failed),
        (12_345, Refusal::Failed),
    ] {
        let cause = SqliteFailure::from_code(code);
        assert_eq!(open_error(OpenError::Database(cause)), category, "{code}");
        assert_eq!(
            store_error(&StoreError::Database(cause)),
            category,
            "{code}"
        );
        assert_eq!(
            store_error(&StoreError::StepFailed { at: STEP, cause }),
            category,
            "{code}"
        );
    }
    assert_eq!(store_error(&StoreError::Busy { at: None }), Refusal::Busy);
    assert_eq!(
        store_error(&StoreError::Busy { at: Some(STEP) }),
        Refusal::Busy
    );
    assert_eq!(open_error(OpenError::Busy), Refusal::Busy);
}

#[test]
fn inspection_table() {
    // B1: an inspection that fails for any other reason is Failed.
    let folder = library_with(|_| {});
    fs::set_permissions(
        folder.path(),
        std::os::unix::fs::PermissionsExt::from_mode(0o000),
    )
    .unwrap();
    let locked_out = fs::read_dir(folder.path()).is_err();
    if locked_out {
        let failure = EncryptedStore::open(folder.path(), &key()).unwrap_err();
        assert_eq!(failure, OpenFailure::refused(Refusal::Failed));
    }
    make_writable(folder.path());
    // B2: a log or its index (L21, L27): never kora's.
    refused(
        wal_library(true, None).path(),
        &key(),
        Refusal::NotKoraLibrary,
    );
    // B3: nothing of a library, or only the store's leftovers: create.
    let folder = TempFolder::new();
    EncryptedStore::create(folder.path(), &key()).unwrap();
    // B4: anything else (see L16 in `refusal_table`).
    let folder = library_with(|_| {});
    let before = files(folder.path());
    assert_eq!(
        EncryptedStore::create(folder.path(), &key()).unwrap_err(),
        OpenFailure::creation_failed(Refusal::AlreadyExists)
    );
    assert_eq!(files(folder.path()), before);
    // B5: no database, with other library files (L4 above); B6: its name isn't a file.
    let folder = TempFolder::new();
    fs::create_dir(paths(folder.path()).database()).unwrap();
    refused(folder.path(), &key(), Refusal::UnexpectedFiles);
    // B7, B8: L5 to L9 above. B9 (a log without a usable index) can't be
    // reached: a log is B2 first.
    // B10, B11: `repair.rs`, and `refused_after_rollback` below.
    // B12: a write-ahead-log library with no log.
    refused(
        wal_library(false, None).path(),
        &key(),
        Refusal::NotKoraLibrary,
    );
    // B13: a newer kora's library.
    let folder = library_with(|conn| conn.execute_batch("PRAGMA user_version = 99;").unwrap());
    refused(folder.path(), &key(), Refusal::NewerKora);
    // B14: not kora's.
    let another_set = library_with(|conn| {
        conn.execute_batch("PRAGMA application_id = 12345;")
            .unwrap()
    });
    refused(another_set.path(), &key(), Refusal::NotKoraLibrary);
    let blank = TempFolder::new();
    blank_database(paths(blank.path()).database(), &KEY);
    write_key_check(blank.path(), &KEY);
    refused(blank.path(), &key(), Refusal::NotKoraLibrary);
    let unmarked = TempFolder::new();
    raw(paths(unmarked.path()).database(), &KEY, true)
        .execute_batch("CREATE TABLE other (x);")
        .unwrap();
    write_key_check(unmarked.path(), &KEY);
    refused(unmarked.path(), &key(), Refusal::NotKoraLibrary);
    let numbered = TempFolder::new();
    raw(paths(numbered.path()).database(), &KEY, true)
        .execute_batch("PRAGMA user_version = 3;")
        .unwrap();
    write_key_check(numbered.path(), &KEY);
    refused(numbered.path(), &key(), Refusal::NotKoraLibrary);
    // B15: a newer key check.
    let folder = library_with(|_| {});
    write_newer_key_check(folder.path(), &KEY);
    refused(folder.path(), &key(), Refusal::NewerKora);
    // B16: accepted with a matching key check, one to repair, or none.
    for key_check in ["matching", "another key's", "missing"] {
        let folder = library_with(|_| {});
        match key_check {
            "another key's" => write_key_check(folder.path(), &OTHER_KEY),
            "missing" => fs::remove_file(paths(folder.path()).key_check()).unwrap(),
            _ => {}
        }
        let store = EncryptedStore::open(folder.path(), &key()).unwrap();
        assert_eq!(store.notices().key_check_repaired, key_check != "matching");
        let memory = kora_library::MemoryStore::new();
        memory.commit(seed_batch()).unwrap();
        assert_eq!(contents(&store), contents(&memory));
    }
}

#[test]
fn refused_after_rollback() {
    let newer = library_with(|conn| conn.execute_batch("PRAGMA user_version = 99;").unwrap());
    refused_once_rolled_back(newer.path(), Refusal::NewerKora);
    let foreign = library_with(|conn| {
        conn.execute_batch("PRAGMA application_id = 12345;")
            .unwrap()
    });
    refused_once_rolled_back(foreign.path(), Refusal::NotKoraLibrary);
}

#[test]
fn not_started_hot_journal() {
    let folder = TempFolder::new();
    blank_database(paths(folder.path()).database(), &KEY);
    write_key_check(folder.path(), &KEY);
    refused_once_rolled_back(folder.path(), Refusal::NotKoraLibrary);
}

#[test]
fn incoming_wal_vault_is_refused_unchanged() {
    // L27's stray journal is one that isn't hot: empty or zeroed. A hot one is
    // the rollback exception, as for any library.
    let zeroed = [0u8; 512];
    for (with_log, stray_journal) in [
        (true, None),
        (false, None),
        (false, Some(&b""[..])),
        (false, Some(&zeroed[..])),
        (true, Some(&zeroed[..])),
    ] {
        let folder = wal_library(with_log, stray_journal);
        refused(folder.path(), &key(), Refusal::NotKoraLibrary);
    }
}

#[test]
fn newer_key_check_is_refused() {
    let folder = library_with(|_| {});
    write_newer_key_check(folder.path(), &KEY);
    refused(folder.path(), &key(), Refusal::NewerKora);
}
