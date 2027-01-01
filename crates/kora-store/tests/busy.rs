//! L15 and L28: while another process holds the library in a write, inspecting
//! and opening it are `Busy`, and neither damages it.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use kafkade_store::{Lease, LeaseError, LibraryPaths};
use kora_library::store::LibraryStore;
use kora_store::{EncryptedStore, OpenFailure, Phase, Refusal};
use rusqlite::{Connection, OpenFlags};

use common::{KEY, TempFolder, contents, database, files, key, seed_batch};

const CHILD: &str = "KORA_STORE_BUSY_HOLDER";

/// In the child: hold the library in a write until killed. The connection is
/// the test's own, keyed as kafkade-store keys, with temporary storage in memory.
fn hold(folder: &Path) -> ! {
    let conn = Connection::open_with_flags(
        database(folder),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .unwrap();
    conn.execute_batch("PRAGMA temp_store = MEMORY;").unwrap();
    let hex: String = KEY.iter().map(|byte| format!("{byte:02x}")).collect();
    conn.execute_batch(&format!("PRAGMA key = \"x'{hex}'\";"))
        .unwrap();
    conn.execute_batch("BEGIN EXCLUSIVE; UPDATE library SET counter = counter;")
        .unwrap();
    fs::write(folder.join("..").join("holding"), b"").unwrap();
    loop {
        thread::park();
    }
}

#[test]
fn second_process_is_busy() {
    if let Ok(folder) = std::env::var(CHILD) {
        hold(Path::new(&folder));
    }
    let outer = TempFolder::new();
    let folder = outer.path().join("library");
    fs::create_dir(&folder).unwrap();
    let store = EncryptedStore::create(&folder, &key()).unwrap();
    store.commit(seed_batch()).unwrap();
    let seeded = contents(&store);
    drop(store);

    let mut holder = Command::new(std::env::current_exe().unwrap())
        .args([
            "second_process_is_busy",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, &folder)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    while !outer.path().join("holding").exists() {
        assert!(
            Instant::now() < deadline,
            "the holder never took the library"
        );
        thread::sleep(Duration::from_millis(10));
    }
    let before = files(&folder);
    let opened = EncryptedStore::open(&folder, &key()).unwrap_err();
    let created = EncryptedStore::create(&folder, &key()).unwrap_err();
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert_eq!(
        opened,
        OpenFailure {
            phase: Phase::Refused,
            category: Refusal::Busy,
            rolled_back: false,
        }
    );
    assert_eq!(created.category, Refusal::Busy);
    // The holder's journal is its own; the library's other files are untouched.
    let journal = LibraryPaths::new(&database(&folder)).unwrap();
    let journal = journal.journal().file_name().unwrap().to_string_lossy();
    let mut after = files(&folder);
    after.remove(journal.as_ref());
    let mut before = before;
    before.remove(journal.as_ref());
    assert_eq!(after, before);

    let store = EncryptedStore::open(&folder, &key()).unwrap();
    assert_eq!(contents(&store), seeded, "neither damaged it");
}

const LEASE_CHILD: &str = "KORA_STORE_LEASE_CHILD";

/// In the child: take the library's lease as `mode` says, without waiting, and
/// exit 0 when the result is the one expected. `hold` keeps an exclusive lease
/// until killed.
fn lease_child(argument: &str) -> ! {
    let (mode, db) = argument.split_once('|').unwrap();
    let db = Path::new(db);
    let outcome = match mode {
        "shared-free" => Lease::shared(db, Duration::ZERO).is_ok(),
        "exclusive-busy" => {
            matches!(Lease::exclusive(db, Duration::ZERO), Err(LeaseError::Busy))
        }
        "exclusive-free" => Lease::exclusive(db, Duration::ZERO).is_ok(),
        "hold" => {
            let _lease = Lease::exclusive(db, Duration::ZERO).unwrap();
            fs::write(db.parent().unwrap().join("..").join("leased"), b"").unwrap();
            loop {
                thread::park();
            }
        }
        _ => false,
    };
    std::process::exit(if outcome { 0 } else { 3 });
}

fn lease_process(test: &str, mode: &str, db: &Path) -> std::process::Child {
    Command::new(std::env::current_exe().unwrap())
        .args([test, "--exact", "--nocapture", "--test-threads=1"])
        .env(LEASE_CHILD, format!("{mode}|{}", db.display()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// Spec 008 FR-008 (contracts/lease.md): while kora has the library open it
/// holds the lease shared, so another process can share it but not take it
/// exclusively; once kora closes, it can.
#[test]
fn lease_is_shared_while_open() {
    const TEST: &str = "lease_is_shared_while_open";
    if let Ok(argument) = std::env::var(LEASE_CHILD) {
        lease_child(&argument);
    }
    let outer = TempFolder::new();
    let folder = outer.path().join("library");
    fs::create_dir(&folder).unwrap();
    let store = EncryptedStore::create(&folder, &key()).unwrap();
    let db = database(&folder);
    for mode in ["shared-free", "exclusive-busy"] {
        let status = lease_process(TEST, mode, &db).wait().unwrap();
        assert!(status.success(), "{mode} while kora has the library open");
    }
    drop(store);
    let status = lease_process(TEST, "exclusive-free", &db).wait().unwrap();
    assert!(status.success(), "exclusive once kora closed it");
}

/// Spec 008 FR-008 and SC-004: another process holding the lease exclusively
/// makes opening `Busy` after the lease's wait, changing nothing.
#[test]
fn lease_held_by_another_process_is_busy() {
    const TEST: &str = "lease_held_by_another_process_is_busy";
    if let Ok(argument) = std::env::var(LEASE_CHILD) {
        lease_child(&argument);
    }
    let outer = TempFolder::new();
    let folder = outer.path().join("library");
    fs::create_dir(&folder).unwrap();
    let store = EncryptedStore::create(&folder, &key()).unwrap();
    store.commit(seed_batch()).unwrap();
    let seeded = contents(&store);
    drop(store);

    let mut holder = lease_process(TEST, "hold", &database(&folder));
    let deadline = Instant::now() + Duration::from_secs(30);
    while !outer.path().join("leased").exists() {
        assert!(Instant::now() < deadline, "the holder never took the lease");
        thread::sleep(Duration::from_millis(10));
    }
    let before = files(&folder);
    let opened = EncryptedStore::open(&folder, &key()).unwrap_err();
    holder.kill().unwrap();
    holder.wait().unwrap();
    assert_eq!(
        opened,
        OpenFailure {
            phase: Phase::Refused,
            category: Refusal::Busy,
            rolled_back: false,
        }
    );
    assert_eq!(files(&folder), before, "nothing changed");
    let store = EncryptedStore::open(&folder, &key()).unwrap();
    assert_eq!(contents(&store), seeded);
}
