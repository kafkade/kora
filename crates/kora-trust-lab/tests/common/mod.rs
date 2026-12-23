//! Helpers shared by the lab's integration tests.
#![allow(dead_code)]

use std::fs;
use std::path::Path;

/// A temporary directory removed on drop, without a tempfile dependency.
pub struct TempDir(std::path::PathBuf);

impl TempDir {
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn tempfile_dir() -> TempDir {
    let mut id = [0_u8; 8];
    getrandom::fill(&mut id).unwrap();
    let hex: String = id.iter().map(|b| format!("{b:02x}")).collect();
    let path = std::env::temp_dir().join(format!("kora-trust-lab-{hex}"));
    fs::create_dir_all(&path).unwrap();
    TempDir(path)
}
