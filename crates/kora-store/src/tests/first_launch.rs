//! D2: two processes at first launch under the library lock make exactly one
//! library and one key item, and a process killed while holding the lock leaves
//! it free (contracts/launch.md § The lock).

use std::fs;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::tests::launcher::Root;
use crate::tests::support::TempFolder;
use crate::{EncryptedStore, PointerKind, library_folder_name};
use kora_library::store::LibraryStore;

const CHILD: &str = "KORA_STORE_FIRST_LAUNCH";
const TEST: &str = "tests::first_launch::concurrent_first_launch";

fn child(mode: &str, root: &Root) -> Child {
    Command::new(std::env::current_exe().expect("this test binary"))
        .args([TEST, "--exact", "--nocapture", "--test-threads=1"])
        .env(CHILD, format!("{mode}:{}", root.0.display()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start a child")
}

/// In a child: run the launch, or hold the lock until killed.
fn as_child() {
    let Ok(value) = std::env::var(CHILD) else {
        return;
    };
    let (mode, path) = value.split_once(':').expect("mode:path");
    let root = Root(path.into());
    match mode {
        "launch" => {
            root.launch().store();
        }
        "hold" => {
            let _lock = root.lock();
            fs::write(root.0.join("holding"), b"").expect("say the lock is held");
            loop {
                thread::park();
            }
        }
        _ => std::process::exit(2),
    }
    std::process::exit(0);
}

fn wait_for(condition: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(30);
    while !condition() {
        assert!(Instant::now() < deadline, "timed out");
        thread::sleep(Duration::from_millis(10));
    }
}

fn exactly_one_library(root: &Root) {
    let pointer = root.read_pointer();
    assert_eq!(pointer.kind, PointerKind::Created);
    let id = pointer.library_id.unwrap();
    assert_eq!(root.library_folders(), vec![library_folder_name(&id)]);
    assert_eq!(
        root.key_items(),
        vec![format!("database.{}", library_folder_name(&id))]
    );
    let store = EncryptedStore::open(&root.folder(&id), &root.key(&id)).expect("open it");
    assert_eq!(store.counter(), Ok(0));
}

#[test]
fn concurrent_first_launch() {
    as_child();

    // Two first launches at once.
    let folder = TempFolder::new();
    let root = Root(folder.path().to_path_buf());
    let mut children = [child("launch", &root), child("launch", &root)];
    for child in &mut children {
        assert!(child.wait().expect("wait for a child").success());
    }
    exactly_one_library(&root);

    // A holder killed while holding the lock leaves it free.
    let folder = TempFolder::new();
    let root = Root(folder.path().to_path_buf());
    let mut holder = child("hold", &root);
    wait_for(|| root.0.join("holding").exists());
    assert!(!root.lock_is_free(), "the holder has the lock");
    let mut waiting = child("launch", &root);
    thread::sleep(Duration::from_millis(200));
    assert!(
        waiting.try_wait().unwrap().is_none(),
        "the launch waits for the lock"
    );
    holder.kill().expect("kill the holder");
    holder.wait().expect("reap the holder");
    assert!(waiting.wait().expect("wait for the launch").success());
    assert!(root.lock_is_free());
    exactly_one_library(&root);
}
