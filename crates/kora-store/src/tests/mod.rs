//! Test-only code: the conformance run, the shared checks, and the refusal,
//! repair, failure and scan tests built from real libraries with made-up keys.
//! The only place in this crate's sources allowed to touch files, and to open a
//! library file other than through kafkade-store, to build damaged or foreign
//! libraries.

pub(crate) mod launcher;
pub(crate) mod support;

mod commit;
mod conformance;
mod decisions;
mod engine;
mod first_launch;
mod lease;
mod maintenance;
mod phases;
mod refusals;
mod repair;
mod scans;
mod shared_checks;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use kafkade_crypt::{AppId, DatabaseKey, KeyCheck};
use kafkade_store::{LibraryPaths, Migration, MigrationSet};
use rusqlite::{Connection, OpenFlags};

use crate::schema::INITIAL_SCHEMA;
use crate::store::DATABASE;

pub(crate) fn paths(folder: &Path) -> LibraryPaths {
    LibraryPaths::new(&folder.join(DATABASE)).expect("a library's paths")
}

/// A file name in `folder`'s library, from `LibraryPaths`.
pub(crate) fn name(path: &Path) -> String {
    path.file_name()
        .expect("a file name")
        .to_string_lossy()
        .into_owned()
}

/// What a closed, finished library's folder holds: its database and key check.
pub(crate) fn finished_library(folder: &Path) -> Vec<String> {
    let files = paths(folder);
    vec![name(files.database()), name(files.key_check())]
}

/// The store's name for a database being created, with `suffix`, and for its
/// journal: built from kafkade-store's prefix and `LibraryPaths`, never spelled.
pub(crate) fn creating_leftovers(folder: &Path, suffix: &str) -> (String, String) {
    let files = paths(folder);
    let database = name(files.database());
    let journal = name(files.journal());
    let leftover = format!("{database}{}{suffix}", kafkade_store::CREATING);
    let journal_leftover = format!("{leftover}{}", &journal[database.len()..]);
    (leftover, journal_leftover)
}

/// The witness for an interruption check whose library is in `library/`.
pub(crate) fn witness() -> std::path::PathBuf {
    Path::new("library").join(DATABASE)
}

pub(crate) fn app() -> AppId {
    AppId::new("kora").unwrap()
}

/// A connection of the test's own to the database at `path`, keyed with
/// `key`, keeping temporary storage in memory as every connection to a library
/// must. `create` makes the file if it's missing.
pub(crate) fn raw(path: &Path, key: &[u8; 32], create: bool) -> Connection {
    let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    if create {
        flags |= OpenFlags::SQLITE_OPEN_CREATE;
    }
    let conn = Connection::open_with_flags(path, flags).expect("open the database");
    conn.execute_batch("PRAGMA temp_store = MEMORY;").unwrap();
    let hex: String = key.iter().map(|byte| format!("{byte:02x}")).collect();
    conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";"))
        .expect("key the connection");
    conn
}

/// A blank encrypted database at `path`, page 1 written and nothing else, as no
/// kora `create` ever leaves at the path.
pub(crate) fn blank_database(path: &Path, key: &[u8; 32]) {
    let conn = raw(path, key, true);
    conn.execute_batch("VACUUM;").unwrap();
}

/// A key check for `key` beside the library in `folder`.
pub(crate) fn write_key_check(folder: &Path, key: &[u8; 32]) {
    let check = KeyCheck::make(&DatabaseKey::from_bytes(key), &app()).unwrap();
    fs::write(paths(folder).key_check(), check.to_bytes()).unwrap();
}

/// A key check of a newer version than this build knows.
pub(crate) fn write_newer_key_check(folder: &Path, key: &[u8; 32]) {
    let mut bytes = KeyCheck::make(&DatabaseKey::from_bytes(key), &app())
        .unwrap()
        .to_bytes();
    bytes[4] += 1;
    fs::write(paths(folder).key_check(), bytes).unwrap();
}

/// Leave the library in `folder` as a stop during a write would: its database
/// part written and its rollback journal hot. The write happens on a copy, whose
/// files are copied back while its transaction is still open.
pub(crate) fn interrupt_a_write(folder: &Path, key: &[u8; 32]) {
    let staging = support::TempFolder::new();
    let files = paths(folder);
    for file in [files.database(), files.key_check()] {
        if file.exists() {
            fs::copy(file, staging.path().join(file.file_name().unwrap())).unwrap();
        }
    }
    let staged = paths(staging.path());
    let conn = raw(staged.database(), key, false);
    conn.execute_batch(
        "PRAGMA cache_size = 2;
         BEGIN IMMEDIATE;
         CREATE TABLE interrupted (x BLOB);
         WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 300)
         INSERT INTO interrupted SELECT randomblob(3000) FROM n;",
    )
    .expect("write part of a change");
    let journal = fs::read(staged.journal()).expect("a hot journal");
    assert!(journal.len() > 512, "the journal holds pages");
    fs::copy(staged.database(), files.database()).unwrap();
    fs::write(files.journal(), journal).unwrap();
    conn.execute_batch("ROLLBACK;").unwrap();
}

/// Make `folder` read-only. Returns whether that holds for this user: it
/// doesn't for a superuser, and the caller then skips its check.
pub(crate) fn make_read_only(folder: &Path) -> bool {
    fs::set_permissions(folder, fs::Permissions::from_mode(0o555)).unwrap();
    let probe = folder.join("probe");
    match fs::write(&probe, b"") {
        Ok(()) => {
            let _ = fs::remove_file(probe);
            make_writable(folder);
            false
        }
        Err(_) => true,
    }
}

pub(crate) fn make_writable(folder: &Path) {
    fs::set_permissions(folder, fs::Permissions::from_mode(0o755)).unwrap();
}

/// kora's set with a second step: `sql`.
pub(crate) fn set_with_second_step(sql: &'static str) -> MigrationSet {
    let steps: &'static [Migration] = Box::leak(Box::new([
        Migration {
            step: 1,
            name: "initial_schema",
            sql: INITIAL_SCHEMA,
        },
        Migration {
            step: 2,
            name: "second",
            sql,
        },
    ]));
    MigrationSet::new("kora-library", steps)
}
