//! A test-only store wrapper that fails or panics on request, and counts
//! and records the batches it commits. It never writes anywhere (FR-010).

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use kora_library::change::Batch;
use kora_library::model::{EpisodeId, FeedAddress, QueueEntry, Show, ShowId};
use kora_library::store::{EpisodeRecord, LibraryStore, SearchHits, ShowRecord, StoreError};

/// The next fault to inject. Each is used once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    /// The next commit is refused, with nothing applied.
    RefuseCommit,
    /// The next commit panics after the inner store applied the batch: the
    /// store can no longer be sure of its contents.
    PanicInCommit,
    /// The next query panics without touching the inner store.
    PanicInRead,
}

pub struct FailingStore<S> {
    inner: S,
    fault: Mutex<Option<Fault>>,
    broken: AtomicBool,
    commits: AtomicUsize,
    committed: Mutex<Vec<Batch>>,
}

impl<S: LibraryStore> FailingStore<S> {
    pub fn new(inner: S) -> Self {
        FailingStore {
            inner,
            fault: Mutex::new(None),
            broken: AtomicBool::new(false),
            commits: AtomicUsize::new(0),
            committed: Mutex::new(Vec::new()),
        }
    }

    /// The batches applied so far, oldest first.
    pub fn committed(&self) -> Vec<Batch> {
        self.committed.lock().unwrap().clone()
    }

    pub fn inject(&self, fault: Fault) {
        *self.fault.lock().unwrap() = Some(fault);
    }

    /// How many commits were applied.
    pub fn commits(&self) -> usize {
        self.commits.load(Ordering::SeqCst)
    }

    fn take(&self, wanted: Fault) -> bool {
        let mut fault = self.fault.lock().unwrap();
        if *fault == Some(wanted) {
            *fault = None;
            true
        } else {
            false
        }
    }

    fn read(&self) -> Result<(), StoreError> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(StoreError::Unavailable);
        }
        if self.take(Fault::PanicInRead) {
            panic!("injected fault while reading");
        }
        Ok(())
    }
}

impl<S: LibraryStore> LibraryStore for FailingStore<S> {
    fn shows(&self) -> Result<Vec<ShowRecord>, StoreError> {
        self.read()?;
        self.inner.shows()
    }

    fn show(&self, id: ShowId) -> Result<Option<Show>, StoreError> {
        self.read()?;
        self.inner.show(id)
    }

    fn show_by_address(&self, address: &FeedAddress) -> Result<Option<Show>, StoreError> {
        self.read()?;
        self.inner.show_by_address(address)
    }

    fn episodes(&self, show: ShowId) -> Result<Vec<EpisodeRecord>, StoreError> {
        self.read()?;
        self.inner.episodes(show)
    }

    fn episode(&self, id: EpisodeId) -> Result<Option<EpisodeRecord>, StoreError> {
        self.read()?;
        self.inner.episode(id)
    }

    fn queue(&self) -> Result<Vec<QueueEntry>, StoreError> {
        self.read()?;
        self.inner.queue()
    }

    fn search(&self, folded_text: &str, limit: usize) -> Result<SearchHits, StoreError> {
        self.read()?;
        self.inner.search(folded_text, limit)
    }

    fn counter(&self) -> Result<u64, StoreError> {
        self.read()?;
        self.inner.counter()
    }

    fn commit(&self, batch: Batch) -> Result<(), StoreError> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(StoreError::Unavailable);
        }
        if self.take(Fault::RefuseCommit) {
            return Err(StoreError::Rejected);
        }
        let panic = self.take(Fault::PanicInCommit);
        if panic {
            self.broken.store(true, Ordering::SeqCst);
        }
        self.inner.commit(batch.clone())?;
        self.commits.fetch_add(1, Ordering::SeqCst);
        self.committed.lock().unwrap().push(batch);
        if panic {
            panic!("injected fault while committing");
        }
        Ok(())
    }
}
