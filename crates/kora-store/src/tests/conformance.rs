//! Spec 004's store conformance suite over `EncryptedStore` (contracts/storage.md
//! § Conformance; FR-002): a new library in a new temporary folder per test, and
//! the store's own fault, a panic inside `commit` while the connection's mutex is
//! held.

use kora_library::change::Batch;
use kora_library::conformance;
use kora_library::model::{EpisodeId, FeedAddress, QueueEntry, Show, ShowId};
use kora_library::store::{EpisodeRecord, LibraryStore, SearchHits, ShowRecord, StoreError};

use crate::EncryptedStore;
use crate::tests::support::{TempFolder, key};

/// A library in its own temporary folder, removed after the test.
struct Subject {
    store: EncryptedStore,
    _folder: TempFolder,
}

fn subject() -> Subject {
    let folder = TempFolder::new();
    let store = EncryptedStore::create(folder.path(), &key()).expect("create a library");
    Subject {
        store,
        _folder: folder,
    }
}

impl LibraryStore for Subject {
    fn shows(&self) -> Result<Vec<ShowRecord>, StoreError> {
        self.store.shows()
    }
    fn show(&self, id: ShowId) -> Result<Option<Show>, StoreError> {
        self.store.show(id)
    }
    fn show_by_address(&self, address: &FeedAddress) -> Result<Option<Show>, StoreError> {
        self.store.show_by_address(address)
    }
    fn episodes(&self, show: ShowId) -> Result<Vec<EpisodeRecord>, StoreError> {
        self.store.episodes(show)
    }
    fn episode(&self, id: EpisodeId) -> Result<Option<EpisodeRecord>, StoreError> {
        self.store.episode(id)
    }
    fn queue(&self) -> Result<Vec<QueueEntry>, StoreError> {
        self.store.queue()
    }
    fn search(&self, folded_text: &str, limit: usize) -> Result<SearchHits, StoreError> {
        self.store.search(folded_text, limit)
    }
    fn counter(&self) -> Result<u64, StoreError> {
        self.store.counter()
    }
    fn commit(&self, batch: Batch) -> Result<(), StoreError> {
        self.store.commit(batch)
    }
}

/// Panic inside `EncryptedStore::commit` while it holds the connection's mutex.
fn fault(subject: &Subject) {
    subject.store.fault_next_commit();
}

conformance!(encrypted_store, subject, fault);
