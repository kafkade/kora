//! Test support shared by kora-ffi's integration tests.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A made-up key; never a real one.
pub const KEY: [u8; 32] = [0x6b; 32];

/// A new, empty folder in the system's temporary folder, removed with what it
/// holds when dropped.
pub struct TempFolder(PathBuf);

impl TempFolder {
    pub fn new() -> TempFolder {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!(
            "kora-ffi-test-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).expect("make a temporary folder");
        TempFolder(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn string(&self) -> String {
        self.0.to_str().expect("a UTF-8 temporary path").to_string()
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every file in `folder`, by name, with its bytes.
pub fn snapshot(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| {
                    (
                        entry.file_name().to_string_lossy().into_owned(),
                        fs::read(entry.path()).unwrap_or_default(),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    files
}

/// The library's lease's file name: `.lease` after the database's (vault
/// format, names beside a library).
pub const LEASE: &str = "library.db.lease";

/// `snapshot(folder)` without the library's lease's file while it is empty: the
/// one file taking the lease may create (spec 008 FR-008, SC-002). A lease file
/// holding any byte stays in.
pub fn snapshot_but_lease(folder: &Path) -> Vec<(String, Vec<u8>)> {
    snapshot(folder)
        .into_iter()
        .filter(|(name, bytes)| !(name == LEASE && bytes.is_empty()))
        .collect()
}
