//! The store conformance suite (contracts/storage.md § Guarantees), from
//! `kora_library::conformance`: one test per guarantee, generic over
//! `LibraryStore`, run over `MemoryStore` and the test-only failing wrapper.
//! The encrypted store in `kora-store` runs it too.

mod common;

use kora_library::{MemoryStore, conformance};

use common::failing_store::{FailingStore, Fault};

/// Panic inside `MemoryStore::commit` while it holds its write lock.
#[cfg(feature = "fault-injection")]
fn fault_memory_store(store: &MemoryStore) {
    store.fault_next_commit();
}

#[cfg(not(feature = "fault-injection"))]
fn fault_memory_store(_: &MemoryStore) {
    unreachable!("closed_failure needs --features fault-injection");
}

conformance!(
    memory_store,
    MemoryStore::new,
    fault_memory_store,
    #[cfg_attr(
        not(feature = "fault-injection"),
        ignore = "faulting MemoryStore needs --features fault-injection"
    )]
);

// The test-only wrapper must keep every guarantee of the store it wraps; its
// own injected fault stands in for the store's here. This tests the wrapper,
// not MemoryStore.
conformance!(
    failing_store_wrapper_itself,
    || FailingStore::new(MemoryStore::new()),
    |store: &FailingStore<MemoryStore>| store.inject(Fault::PanicInCommit)
);
