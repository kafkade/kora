//! L15 and L28: while another process holds the library in a write, inspecting
//! and opening it are `Busy`, and neither damages it.

mod common;

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use kafkade_store::LibraryPaths;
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
