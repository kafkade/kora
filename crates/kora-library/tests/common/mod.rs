//! Helpers shared by integration tests: deterministic IDs, synthetic feeds
//! and kora-feed's fixtures.
#![allow(dead_code, unused_imports)]

pub mod failing_store;

use std::path::{Path, PathBuf};

pub use kora_library::conformance::model;
pub use kora_library::conformance::{Counter, Feed, Item, address, rss};

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../kora-feed/tests/fixtures")
}

pub fn fixture(relative: &str) -> Vec<u8> {
    let path = fixtures().join(relative);
    std::fs::read(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}
