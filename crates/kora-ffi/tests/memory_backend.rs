//! The one test that needs the in-memory store: a fault injected inside its
//! commit (spec 006 contracts/library-boundary.md). Built only with
//! `memory-backend`, which only the all-features run enables.

#![cfg(feature = "memory-backend")]

use kora_ffi::KoraError;
use kora_ffi::library::Library;

const ADDRESS: &str = "https://example.com/feed.xml";

fn mixed() -> Vec<u8> {
    std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../kora-feed/tests/fixtures/feeds/rss_mixed.xml"
    ))
    .expect("fixture")
}

fn ids() -> Option<[u8; 16]> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes).ok()?;
    Some(bytes)
}

#[test]
fn a_fault_while_committing_closes_the_library() {
    let library = Library::memory_with_ids(ids);
    library.add_show(ADDRESS.to_string(), mixed()).expect("add");
    library
        .memory_store()
        .expect("in memory")
        .fault_next_commit();
    let faulted = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        library.add_show("https://example.com/other.xml".to_string(), mixed())
    }));
    assert!(faulted.is_err(), "the injected fault must panic");
    assert_eq!(library.shows().unwrap_err(), KoraError::LibraryUnavailable);
    assert_eq!(
        library
            .add_show("https://example.com/third.xml".to_string(), mixed())
            .unwrap_err(),
        KoraError::LibraryUnavailable
    );
    // A new library starts empty and works.
    let reopened = Library::memory_with_ids(ids);
    assert!(reopened.shows().expect("shows").is_empty());
}
