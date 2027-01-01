//! `EncryptedStore`: spec 004's `LibraryStore` over one SQLCipher connection
//! that kafkade-store opened (contracts/storage.md). Creating and opening follow
//! contracts/launch.md § Steps; `commit` follows data-model.md § Commit, with
//! `MemoryStore`'s checks and order.
//!
//! One connection behind a mutex. A constraint failure is `Rejected` and leaves
//! the store open; any other SQLite error, a value that doesn't read back, or a
//! panic while the mutex is held closes it, and every later call is
//! `Unavailable` (guarantee 6). Nothing here opens a file: kafkade-store's
//! `inspect`, `create` and `open` do, and only under the caller's library lock.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use kafkade_crypt::DatabaseKey;
use kafkade_store::{
    CreateError, KeyCheckState, Lease, LeaseError, MigrationSet, OpenError, Repair,
};
use kora_feed::chapters::Chapter;
use kora_library::change::{self, Batch, Change, Op};
use kora_library::model::{
    Episode, EpisodeId, EpisodeKeys, FeedAddress, ListeningState, QueueEntry, Show, ShowId,
    episode_order,
};
use kora_library::search::fold;
use kora_library::store::{EpisodeRecord, LibraryStore, SearchHits, ShowRecord, StoreError};
use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, Transaction, TransactionBehavior};

use crate::codec::{self, CodecError};
use crate::inspection::{OpenDecision, decide_create, decide_header, decide_open};
use crate::keys::{PROVIDER, app};
use crate::schema::SET;
use crate::{
    OpenFailure, OpenNotices, Refusal, create_error, lease_error, open_error, sqlite_error,
    store_error,
};

/// The database's file name in the library's folder. kafkade-store's
/// `LibraryPaths` names every other file from it.
pub const DATABASE: &str = "library.db";

/// How long a write waits for another connection's lock.
const BUSY_TIMEOUT: Duration = Duration::from_secs(3);

/// The encrypted library store. `Debug` prints nothing of the library.
pub struct EncryptedStore {
    conn: Mutex<Option<Connection>>,
    notices: Mutex<OpenNotices>,
    #[cfg(test)]
    fault_next_commit: std::sync::atomic::AtomicBool,
    /// The library's lease, shared, for as long as the store is open; declared
    /// last, so the connection closes before it is released (spec 008
    /// data-model.md `Lease.holder`, `Lease.released`).
    _lease: Lease,
}

impl fmt::Debug for EncryptedStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("EncryptedStore(..)")
    }
}

/// Why a call on the connection failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    /// The batch broke a guarantee; nothing was applied, and the store stays open.
    Rejected,
    /// The store can't be sure of its contents, and closes.
    Close,
}

impl From<rusqlite::Error> for Fault {
    fn from(error: rusqlite::Error) -> Self {
        if error.sqlite_error_code() == Some(ErrorCode::ConstraintViolation) {
            Fault::Rejected
        } else {
            Fault::Close
        }
    }
}

impl From<CodecError> for Fault {
    fn from(error: CodecError) -> Self {
        match error {
            CodecError::OutOfRange => Fault::Rejected,
            CodecError::Unreadable => Fault::Close,
        }
    }
}

impl EncryptedStore {
    /// Make a new library in `folder`, which must exist and hold none of the
    /// library's files (contracts/launch.md create step 4). The library is put at
    /// its path only once migrated; one `create` put there but couldn't finish
    /// is opened in the same call. Every failure is `creation_failed`.
    pub fn create(folder: &Path, key: &DatabaseKey) -> Result<EncryptedStore, OpenFailure> {
        create_in(folder, key, &SET)
    }

    /// Open the library in `folder`: classify it by inspection (table B), then
    /// maintain it (contracts/launch.md "Open").
    pub fn open(folder: &Path, key: &DatabaseKey) -> Result<EncryptedStore, OpenFailure> {
        open_in(folder, key, &SET)
    }

    /// What opening did that the listener is told once; then cleared.
    pub fn notices(&self) -> OpenNotices {
        let mut notices = self
            .notices
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        std::mem::take(&mut *notices)
    }

    fn new(conn: Connection, notices: OpenNotices, lease: Lease) -> EncryptedStore {
        EncryptedStore {
            conn: Mutex::new(Some(conn)),
            notices: Mutex::new(notices),
            #[cfg(test)]
            fault_next_commit: std::sync::atomic::AtomicBool::new(false),
            _lease: lease,
        }
    }

    /// Run `f` on the open connection. A fault closes the store.
    fn with<T>(
        &self,
        f: impl FnOnce(&mut Connection) -> Result<T, Fault>,
    ) -> Result<T, StoreError> {
        let mut guard: MutexGuard<'_, Option<Connection>> =
            self.conn.lock().map_err(|_| StoreError::Unavailable)?;
        let conn = guard.as_mut().ok_or(StoreError::Unavailable)?;
        match f(conn) {
            Ok(value) => Ok(value),
            Err(Fault::Rejected) => Err(StoreError::Rejected),
            Err(Fault::Close) => {
                *guard = None;
                Err(StoreError::Unavailable)
            }
        }
    }

    /// A query: any failure closes the store.
    fn read<T>(&self, f: impl FnOnce(&Connection) -> Result<T, Fault>) -> Result<T, StoreError> {
        self.with(|conn| f(conn).map_err(|_| Fault::Close))
    }

    /// Tests only: the next commit panics after its deletions, while the
    /// connection's mutex is held.
    #[cfg(test)]
    pub(crate) fn fault_next_commit(&self) {
        self.fault_next_commit
            .store(true, std::sync::atomic::Ordering::SeqCst);
    }

    /// Tests only: run `f` on the open connection.
    #[cfg(test)]
    pub(crate) fn with_connection<T>(&self, f: impl FnOnce(&Connection) -> T) -> Option<T> {
        let guard = self.conn.lock().ok()?;
        guard.as_ref().map(f)
    }
}

#[cfg(test)]
fn point(name: &'static str) {
    kafkade_testkit::interrupt::point(name);
}

#[cfg(not(test))]
fn point(_name: &'static str) {}

#[cfg(test)]
thread_local! {
    /// Tests only: the next folded-title fill on this thread fails.
    pub(crate) static FAULT_FILL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Tests only: runs once on this thread just before a key-check repair, to
    /// change the key check between classification and the repair.
    pub(crate) static BEFORE_KEY_CHECK_REPAIR: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
    /// Tests only: how many times `open_in` on this thread inspected and opened
    /// the library, for spec 008's one-open rollback (FR-009).
    pub(crate) static STORE_CALLS: std::cell::Cell<(u32, u32)> =
        const { std::cell::Cell::new((0, 0)) };
}

/// Counts one `inspect` (tests only).
fn counted_inspect() {
    #[cfg(test)]
    STORE_CALLS.with(|calls| calls.set((calls.get().0 + 1, calls.get().1)));
}

/// Counts one `open` (tests only).
fn counted_open() {
    #[cfg(test)]
    STORE_CALLS.with(|calls| calls.set((calls.get().0, calls.get().1 + 1)));
}

/// How long each taking of the library's lease waits: kora's own lock's wait
/// (spec 008 data-model.md `Lease.wait`).
const LEASE_WAIT: Duration = Duration::from_secs(5);

#[cfg(test)]
thread_local! {
    /// Tests only: a shorter wait for the lease on this thread.
    pub(crate) static LEASE_WAIT_FOR_TESTS: std::cell::Cell<Option<Duration>> =
        const { std::cell::Cell::new(None) };
}

fn lease_wait() -> Duration {
    #[cfg(test)]
    if let Some(wait) = LEASE_WAIT_FOR_TESTS.with(std::cell::Cell::get) {
        return wait;
    }
    LEASE_WAIT
}

/// Holds the library's path exclusively, before kora inspects, creates, rolls
/// back, repairs or migrates it (spec 008 contracts/lease.md § Order, steps 3
/// and 4). Taking it may create its empty file, and nothing else.
pub(crate) fn exclusive_lease(path: &Path) -> Result<Lease, LeaseError> {
    Lease::exclusive(path, lease_wait())
}

/// The library's lease, held exclusively, while the app removes a library
/// folder that holds only the lease's file before starting again (row A15;
/// spec 008 plan Revision 2). The vault format lets nothing remove that file,
/// or the folder, while another process may hold the lease; holding it
/// exclusively shows none does. Released when dropped.
pub struct FolderHold {
    _lease: Lease,
    file_name: String,
}

impl FolderHold {
    /// Holds the lease of the library in `folder`, waiting as kora always does.
    /// The folder must exist; taking the lease never creates it.
    pub fn take(folder: &Path) -> Result<FolderHold, Refusal> {
        let path = folder.join(DATABASE);
        let lease = exclusive_lease(&path).map_err(lease_error)?;
        let file_name = kafkade_store::LibraryPaths::new(&path)
            .and_then(|paths| paths.lease().file_name().map(|name| name.to_owned()))
            .and_then(|name| name.into_string().ok())
            .ok_or(Refusal::Failed)?;
        Ok(FolderHold {
            _lease: lease,
            file_name,
        })
    }

    /// The lease's file name in the folder, for the app to remove.
    pub fn file_name(&self) -> &str {
        &self.file_name
    }
}

/// Swaps the exclusive lease for a shared one while the library is open
/// (step 5). One process holds one lease per path, so the exclusive one goes
/// first; kora writes nothing in between.
fn share(exclusive: Lease, path: &Path) -> Result<Lease, Refusal> {
    drop(exclusive);
    Lease::shared(path, lease_wait()).map_err(lease_error)
}

/// `create` with any migration set: kora's in the apps, a test set in tests.
pub(crate) fn create_in(
    folder: &Path,
    key: &DatabaseKey,
    set: &MigrationSet,
) -> Result<EncryptedStore, OpenFailure> {
    point("kora.before-create");
    let app = app().map_err(OpenFailure::creation_failed)?;
    let path = folder.join(DATABASE);
    let lease =
        exclusive_lease(&path).map_err(|error| OpenFailure::creation_failed(lease_error(error)))?;
    let found = kafkade_store::inspect(&path, key, &app, PROVIDER)
        .map_err(|error| OpenFailure::creation_failed(open_error(error)))?;
    decide_create(&found).map_err(OpenFailure::creation_failed)?;
    let created = kafkade_store::create(&path, key, &app, PROVIDER, set, set.last_step());
    let store = after_create(created, folder, key, set, lease)?;
    point("kora.after-create");
    Ok(store)
}

/// What a `create` call's result leaves kora to do: a library it put at the path
/// is opened in the same call; anything else is `creation_failed`, and the next
/// launch decides again from the disk (research R47).
/// `lease` is the exclusive lease `create_in` took; a published library is
/// opened under it, never a second lease (spec 008 research R3).
pub(crate) fn after_create(
    created: Result<kafkade_store::Library, CreateError>,
    folder: &Path,
    key: &DatabaseKey,
    set: &MigrationSet,
    lease: Lease,
) -> Result<EncryptedStore, OpenFailure> {
    match created {
        Ok(library) => {
            let mut conn = library.into_connection();
            prepare(&mut conn).map_err(OpenFailure::creation_failed)?;
            let lease =
                share(lease, &folder.join(DATABASE)).map_err(OpenFailure::creation_failed)?;
            Ok(EncryptedStore::new(conn, OpenNotices::default(), lease))
        }
        Err(error) if error.published() => open_leased(folder, key, set, lease)
            .map_err(|failure| OpenFailure::creation_failed(failure.category)),
        Err(error) => Err(OpenFailure::creation_failed(create_error(&error))),
    }
}

/// `open` with any migration set: kora's in the apps, a test set in tests.
pub(crate) fn open_in(
    folder: &Path,
    key: &DatabaseKey,
    set: &MigrationSet,
) -> Result<EncryptedStore, OpenFailure> {
    point("kora.before-open");
    let path = folder.join(DATABASE);
    let lease = exclusive_lease(&path).map_err(|error| {
        OpenFailure::refused(match error {
            // L36: no folder, so no library (as `inspect` says without a lease).
            LeaseError::File(std::io::ErrorKind::NotFound) => Refusal::LibraryMissing,
            error => lease_error(error),
        })
    })?;
    open_leased(folder, key, set, lease)
}

/// `open_in`'s work, under the exclusive lease the caller holds (spec 008
/// contracts/lease.md § Order, step 4), ending with the shared one (step 5).
fn open_leased(
    folder: &Path,
    key: &DatabaseKey,
    set: &MigrationSet,
    lease: Lease,
) -> Result<EncryptedStore, OpenFailure> {
    let app = app().map_err(OpenFailure::refused)?;
    let path = folder.join(DATABASE);
    let inspect = || {
        counted_inspect();
        kafkade_store::inspect(&path, key, &app, PROVIDER)
    };
    let found = inspect().map_err(|error| OpenFailure::refused(open_error(error)))?;

    let mut notices = OpenNotices::default();
    let maintenance = OpenFailure::maintenance_failed;
    let (opened, migrate) = match decide_open(&found, set) {
        OpenDecision::Refuse(category) => return Err(OpenFailure::refused(category)),
        OpenDecision::Accept { migrate } => {
            counted_open();
            let opened = kafkade_store::open(&path, key, &app, PROVIDER, Repair::Refuse)
                .map_err(|error| maintenance(open_error(error)))?;
            (opened, migrate)
        }
        OpenDecision::RollBack => {
            // B11: SQLite rolls the journal back only with a matching key check;
            // every other result of `open` leaves the files as they were. The
            // open library's header is the one the rollback restored, so B12 to
            // B16 decide from it, and an accepted library stays open (spec 008
            // FR-009).
            counted_open();
            let opened =
                kafkade_store::open(&path, key, &app, PROVIDER, Repair::AllowIfKeyCheckMatches)
                    .map_err(|error| OpenFailure::refused(open_error(error)))?;
            notices.journal_repaired = opened.repaired;
            let rolled_back = |category| OpenFailure {
                rolled_back: true,
                ..OpenFailure::refused(category)
            };
            match decide_header(&opened.header, Some(opened.key_check), set) {
                OpenDecision::Accept { migrate } => (opened, migrate),
                OpenDecision::Refuse(category) => return Err(rolled_back(category)),
                OpenDecision::RollBack => return Err(rolled_back(Refusal::Failed)),
            }
        }
    };

    match opened.key_check {
        KeyCheckState::Matches => {}
        KeyCheckState::NeedsRepair => {
            #[cfg(test)]
            if let Some(hook) = BEFORE_KEY_CHECK_REPAIR.with(|hook| hook.borrow_mut().take()) {
                hook();
            }
            match opened.library.repair_key_check(key, &app) {
                Ok(()) => notices.key_check_repaired = true,
                Err(OpenError::KeyCheckFine) => {}
                Err(error) => return Err(maintenance(open_error(error))),
            }
        }
        KeyCheckState::Unsupported => return Err(maintenance(Refusal::NewerKora)),
    }
    let mut conn = opened.library.into_connection();
    prepare(&mut conn).map_err(maintenance)?;
    if migrate {
        set.migrate(&mut conn)
            .map_err(|error| maintenance(store_error(&error)))?;
    }
    fill_folded_titles(&mut conn).map_err(maintenance)?;
    let lease = share(lease, &path).map_err(maintenance)?;
    point("kora.after-open");
    Ok(EncryptedStore::new(conn, notices, lease))
}

/// The connection's settings: foreign keys, a busy timeout and full syncs.
/// Temporary storage stays where kafkade-store keeps it, in memory (FR-016).
fn prepare(conn: &mut Connection) -> Result<(), Refusal> {
    let failed = |error: rusqlite::Error| sqlite_error(&error);
    conn.pragma_update(None, "foreign_keys", true)
        .map_err(failed)?;
    conn.pragma_update(None, "synchronous", "FULL")
        .map_err(failed)?;
    conn.busy_timeout(BUSY_TIMEOUT).map_err(failed)?;
    let on: bool = conn
        .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
        .map_err(failed)?;
    if !on {
        return Err(Refusal::Failed);
    }
    #[cfg(test)]
    // Every instruction: SQLite counts them per statement, and short ones
    // would otherwise never tick.
    conn.progress_handler(
        1,
        Some(|| {
            kafkade_testkit::interrupt::tick();
            false
        }),
    )
    .map_err(failed)?;
    Ok(())
}

/// Fill folded titles a migration step cleared, in one transaction (research R4).
fn fill_folded_titles(conn: &mut Connection) -> Result<(), Refusal> {
    let failed = |error: rusqlite::Error| sqlite_error(&error);
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(failed)?;
    for table in ["show", "episode"] {
        let missing: Vec<(Vec<u8>, String)> = {
            let mut statement = tx
                .prepare(&format!(
                    "SELECT id, title FROM {table} WHERE folded_title IS NULL"
                ))
                .map_err(failed)?;
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .map_err(failed)?
                .collect::<Result<_, _>>()
                .map_err(failed)?
        };
        let mut update = tx
            .prepare(&format!(
                "UPDATE {table} SET folded_title = ?2 WHERE id = ?1"
            ))
            .map_err(failed)?;
        for (id, title) in missing {
            #[cfg(test)]
            if FAULT_FILL.with(|fault| fault.replace(false)) {
                return Err(Refusal::Failed);
            }
            update.execute((id, fold(&title))).map_err(failed)?;
        }
    }
    tx.commit().map_err(failed)
}

impl LibraryStore for EncryptedStore {
    fn shows(&self) -> Result<Vec<ShowRecord>, StoreError> {
        self.read(|conn| {
            let ids: Vec<Vec<u8>> = query_column(conn, "SELECT id FROM show", [])?;
            ids.into_iter()
                .map(|id| show_record(conn, &id))
                .collect::<Result<Vec<_>, _>>()
        })
    }

    fn show(&self, id: ShowId) -> Result<Option<Show>, StoreError> {
        self.read(|conn| read_show(conn, id.as_bytes()))
    }

    fn show_by_address(&self, address: &FeedAddress) -> Result<Option<Show>, StoreError> {
        self.read(|conn| {
            let owner: Option<Vec<u8>> = conn
                .query_row(
                    "SELECT show FROM feed_key WHERE key = ?1",
                    [address.equivalence_key()],
                    |row| row.get(0),
                )
                .optional()?;
            match owner {
                Some(id) => read_show(conn, &id),
                None => Ok(None),
            }
        })
    }

    fn episodes(&self, show: ShowId) -> Result<Vec<EpisodeRecord>, StoreError> {
        self.read(|conn| {
            let ids: Vec<Vec<u8>> = query_column(
                conn,
                "SELECT id FROM episode WHERE show = ?1",
                [show.as_bytes()],
            )?;
            ids.into_iter()
                .map(|id| episode_record(conn, &id)?.ok_or(Fault::Close))
                .collect()
        })
    }

    fn episode(&self, id: EpisodeId) -> Result<Option<EpisodeRecord>, StoreError> {
        self.read(|conn| episode_record(conn, id.as_bytes()))
    }

    fn queue(&self) -> Result<Vec<QueueEntry>, StoreError> {
        self.read(|conn| {
            let ids: Vec<Vec<u8>> = query_column(
                conn,
                "SELECT episode FROM queue_entry WHERE member = 1 \
                 ORDER BY coalesce(index_text, ''), episode",
                [],
            )?;
            ids.into_iter()
                .map(|id| read_queue(conn, &id)?.ok_or(Fault::Close))
                .collect()
        })
    }

    fn search(&self, folded_text: &str, limit: usize) -> Result<SearchHits, StoreError> {
        self.read(|conn| {
            let mut hits = SearchHits::default();
            if folded_text.is_empty() {
                return Ok(hits);
            }
            let mut shows = folded_rows(conn, "SELECT id, folded_title FROM show", [])?;
            shows.sort();
            for (folded, show) in shows {
                if folded.contains(folded_text) {
                    hits.shows.push(show_record(conn, &show)?);
                }
                let mut episodes = Vec::new();
                for (folded, id) in folded_rows(
                    conn,
                    "SELECT id, folded_title FROM episode WHERE show = ?1",
                    [&show],
                )? {
                    if folded.contains(folded_text) {
                        episodes.push(episode_record(conn, &id)?.ok_or(Fault::Close)?);
                    }
                }
                episodes.sort_by(|a, b| episode_order(&a.episode, &b.episode));
                hits.total_episodes += episodes.len();
                let room = limit.saturating_sub(hits.episodes.len());
                hits.episodes.extend(episodes.into_iter().take(room));
            }
            Ok(hits)
        })
    }

    fn counter(&self) -> Result<u64, StoreError> {
        self.read(stored_counter)
    }

    fn commit(&self, batch: Batch) -> Result<(), StoreError> {
        #[cfg(test)]
        let fault = self
            .fault_next_commit
            .swap(false, std::sync::atomic::Ordering::SeqCst);
        #[cfg(not(test))]
        let fault = false;
        self.with(|conn| commit(conn, batch, fault))
    }
}

fn query_column<T: rusqlite::types::FromSql>(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<Vec<T>, Fault> {
    let mut statement = conn.prepare_cached(sql)?;
    let values = statement
        .query_map(params, |row| row.get(0))?
        .collect::<Result<Vec<T>, _>>()?;
    Ok(values)
}

/// `(folded title, id)` pairs; a title not yet folded doesn't read back.
fn folded_rows(
    conn: &Connection,
    sql: &str,
    params: impl rusqlite::Params,
) -> Result<Vec<(String, Vec<u8>)>, Fault> {
    let mut statement = conn.prepare_cached(sql)?;
    let rows = statement
        .query_map(params, |row| {
            Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, Option<String>>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(id, folded)| Ok((folded.ok_or(Fault::Close)?, id)))
        .collect()
}

fn stored_counter(conn: &Connection) -> Result<u64, Fault> {
    let counter: i64 = conn.query_row("SELECT counter FROM library WHERE id = 1", [], |row| {
        row.get(0)
    })?;
    Ok(codec::uint(counter)?)
}

fn read_show(conn: &Connection, id: &[u8]) -> Result<Option<Show>, Fault> {
    let mut statement = conn.prepare_cached(
        "SELECT id, title, description, address, podcast_guid, refresh_state, \
         refresh_reason, refresh_status FROM show WHERE id = ?1",
    )?;
    let row = statement
        .query_row([id], |row| {
            Ok((
                row.get::<_, Vec<u8>>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, i64>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, Option<i64>>(7)?,
            ))
        })
        .optional()?;
    let Some((id, title, description, address, podcast_guid, state, reason, status)) = row else {
        return Ok(None);
    };
    let previous: Vec<String> = query_column(
        conn,
        "SELECT address FROM show_address WHERE show = ?1 AND position > 0 ORDER BY position",
        [&id],
    )?;
    Ok(Some(Show {
        id: ShowId::from_bytes(codec::id(id)?),
        title,
        description,
        address: codec::read_address(&address)?,
        previous_addresses: previous
            .iter()
            .map(|address| codec::read_address(address))
            .collect::<Result<_, _>>()?,
        podcast_guid,
        last_refresh: codec::read_refresh(state, reason, status)?,
    }))
}

fn show_record(conn: &Connection, id: &[u8]) -> Result<ShowRecord, Fault> {
    let show = read_show(conn, id)?.ok_or(Fault::Close)?;
    let (queued, played): (i64, i64) = conn.query_row(
        "SELECT \
         (SELECT count(*) FROM episode e JOIN queue_entry q ON q.episode = e.id \
          WHERE e.show = ?1 AND q.member = 1), \
         (SELECT count(*) FROM episode e JOIN listening l ON l.episode = e.id \
          WHERE e.show = ?1 AND l.played = 1)",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let count = |n: i64| usize::try_from(n).map_err(|_| Fault::Close);
    Ok(ShowRecord {
        show,
        queued: count(queued)?,
        played: count(played)?,
    })
}

const EPISODE_COLUMNS: &str = "id, show, title, published, duration_secs, audio, publisher_id, \
     enclosure, normalized_title, published_day, in_feed, feed_order";

fn read_episode(conn: &Connection, row: &Row<'_>) -> Result<Episode, Fault> {
    let id = codec::id(row.get(0)?)?;
    let chapters = read_chapters(conn, &id)?;
    let feed_order: i64 = row.get(11)?;
    Ok(Episode {
        id: EpisodeId::from_bytes(id),
        show: ShowId::from_bytes(codec::id(row.get(1)?)?),
        title: row.get(2)?,
        published: row.get(3)?,
        duration_secs: codec::opt_uint(row.get(4)?)?,
        chapters,
        audio: codec::read_address(&row.get::<_, String>(5)?)?,
        keys: EpisodeKeys {
            publisher_id: row.get(6)?,
            enclosure: codec::read_address(&row.get::<_, String>(7)?)?,
            normalized_title: row.get(8)?,
            published_day: row.get(9)?,
        },
        in_feed: codec::read_bool(row.get(10)?)?,
        feed_order: u32::try_from(feed_order).map_err(|_| Fault::Close)?,
    })
}

fn read_chapters(conn: &Connection, episode: &[u8]) -> Result<Vec<Chapter>, Fault> {
    let mut statement = conn.prepare_cached(
        "SELECT title, start_ms, end_ms, url FROM chapter WHERE episode = ?1 ORDER BY position",
    )?;
    let rows = statement
        .query_map([episode], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(title, start, end, url)| {
            Ok(Chapter {
                title,
                start_ms: codec::uint(start)?,
                end_ms: codec::opt_uint(end)?,
                url,
            })
        })
        .collect()
}

fn read_listening(conn: &Connection, episode: &[u8]) -> Result<ListeningState, Fault> {
    let mut statement = conn.prepare_cached(
        "SELECT seek_counter, seek_ms, furthest_counter, furthest_ms, played_counter, played \
         FROM listening WHERE episode = ?1",
    )?;
    let row = statement
        .query_row([episode], |row| {
            Ok((
                row.get::<_, Option<i64>>(0)?,
                row.get::<_, Option<i64>>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, Option<i64>>(4)?,
                row.get::<_, Option<i64>>(5)?,
            ))
        })
        .optional()?;
    let Some((seek_counter, seek, furthest_counter, furthest, played_counter, played)) = row else {
        return Ok(ListeningState::default());
    };
    Ok(ListeningState {
        seek: codec::read_stamped(seek_counter, seek, codec::uint)?,
        furthest: codec::read_stamped(furthest_counter, furthest, codec::uint)?,
        played: codec::read_stamped(played_counter, played, codec::read_bool)?,
    })
}

fn read_queue(conn: &Connection, episode: &[u8]) -> Result<Option<QueueEntry>, Fault> {
    let mut statement = conn.prepare_cached(
        "SELECT member_counter, member, index_counter, index_text \
         FROM queue_entry WHERE episode = ?1",
    )?;
    let row = statement
        .query_row([episode], |row| {
            Ok((
                row.get::<_, Option<i64>>(0)?,
                row.get::<_, Option<i64>>(1)?,
                row.get::<_, Option<i64>>(2)?,
                row.get::<_, Option<String>>(3)?,
            ))
        })
        .optional()?;
    let Some((member_counter, member, index_counter, index)) = row else {
        return Ok(None);
    };
    Ok(Some(QueueEntry {
        episode: EpisodeId::from_bytes(codec::id(episode.to_vec())?),
        member: codec::read_stamped(member_counter, member, codec::read_bool)?,
        index: codec::read_stamped(index_counter, index, Ok)?,
    }))
}

fn episode_record(conn: &Connection, id: &[u8]) -> Result<Option<EpisodeRecord>, Fault> {
    let mut statement = conn.prepare_cached(&format!(
        "SELECT {EPISODE_COLUMNS} FROM episode WHERE id = ?1"
    ))?;
    let mut rows = statement.query([id])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let episode = read_episode(conn, row)?;
    Ok(Some(EpisodeRecord {
        listening: read_listening(conn, id)?,
        queue: read_queue(conn, id)?,
        episode,
    }))
}

/// One batch in one `IMMEDIATE` transaction (data-model.md § Commit).
fn commit(conn: &mut Connection, batch: Batch, fault: bool) -> Result<(), Fault> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let batch = normalize(batch);
    check(&tx, &batch)?;

    for id in &batch.delete_episodes {
        tx.prepare_cached("DELETE FROM episode WHERE id = ?1")?
            .execute([id.as_bytes()])?;
    }
    for id in &batch.delete_shows {
        tx.prepare_cached("DELETE FROM show WHERE id = ?1")?
            .execute([id.as_bytes()])?;
    }
    // Tests only: no app build carries the fault (spec 004 plan, Revision 2).
    #[cfg(test)]
    if fault {
        panic!("injected fault while committing");
    }
    #[cfg(not(test))]
    let _ = fault;

    for show in &batch.write_shows {
        tx.prepare_cached("DELETE FROM feed_key WHERE show = ?1")?
            .execute([show.id.as_bytes()])?;
    }
    for show in &batch.write_shows {
        write_show(&tx, show)?;
    }
    for episode in &batch.write_episodes {
        write_episode(&tx, episode)?;
    }
    for change in &batch.changes {
        apply_change(&tx, change)?;
    }
    if let Some(last) = batch.changes.last() {
        tx.prepare_cached("UPDATE library SET counter = ?1 WHERE id = 1")?
            .execute([codec::int(last.counter)?])?;
    }
    #[cfg(feature = "write-rendezvous")]
    rendezvous::pause_if_due(&tx, &batch)?;
    point("kora.before-commit");
    tx.commit()?;
    point("kora.after-commit");
    Ok(())
}

/// Step 0: the last write per id, as `MemoryStore` keeps; deletions once each.
fn normalize(mut batch: Batch) -> Batch {
    fn last_per_id<T, K: std::hash::Hash + Eq + Copy>(
        items: Vec<T>,
        key: impl Fn(&T) -> K,
    ) -> Vec<T> {
        let last: HashMap<K, usize> = items
            .iter()
            .enumerate()
            .map(|(at, item)| (key(item), at))
            .collect();
        items
            .into_iter()
            .enumerate()
            .filter(|(at, item)| last[&key(item)] == *at)
            .map(|(_, item)| item)
            .collect()
    }
    fn once<T: std::hash::Hash + Eq + Copy>(items: Vec<T>) -> Vec<T> {
        let mut seen = HashSet::new();
        items
            .into_iter()
            .filter(|item| seen.insert(*item))
            .collect()
    }
    batch.write_shows = last_per_id(batch.write_shows, |show| show.id);
    batch.write_episodes = last_per_id(batch.write_episodes, |episode| episode.id);
    batch.delete_shows = once(batch.delete_shows);
    batch.delete_episodes = once(batch.delete_episodes);
    batch
}

/// Step 1: `MemoryStore`'s checks, against the stored rows, before writing.
fn check(tx: &Transaction<'_>, batch: &Batch) -> Result<(), Fault> {
    let reject = Err(Fault::Rejected);
    let counter = stored_counter(tx)?;
    for (offset, change) in batch.changes.iter().enumerate() {
        if Some(change.counter) != counter.checked_add(offset as u64 + 1) {
            return reject;
        }
    }
    let show_stored = |id: &ShowId| -> Result<bool, Fault> {
        Ok(tx
            .prepare_cached("SELECT 1 FROM show WHERE id = ?1")?
            .exists([id.as_bytes()])?)
    };
    let episode_show = |id: &EpisodeId| -> Result<Option<ShowId>, Fault> {
        let show: Option<Vec<u8>> = tx
            .prepare_cached("SELECT show FROM episode WHERE id = ?1")?
            .query_row([id.as_bytes()], |row| row.get(0))
            .optional()?;
        Ok(show.map(codec::id).transpose()?.map(ShowId::from_bytes))
    };
    let deleted_shows: HashSet<ShowId> = batch.delete_shows.iter().copied().collect();
    let deleted_episodes: HashSet<EpisodeId> = batch.delete_episodes.iter().copied().collect();
    let written_shows: HashSet<ShowId> = batch.write_shows.iter().map(|show| show.id).collect();
    let written_episodes: HashMap<EpisodeId, ShowId> = batch
        .write_episodes
        .iter()
        .map(|episode| (episode.id, episode.show))
        .collect();
    for id in &deleted_shows {
        if !show_stored(id)? || written_shows.contains(id) {
            return reject;
        }
    }
    for id in &deleted_episodes {
        if episode_show(id)?.is_none() || written_episodes.contains_key(id) {
            return reject;
        }
    }
    let show_after =
        |id: &ShowId| -> Result<bool, Fault> { Ok(written_shows.contains(id) || show_stored(id)?) };
    let episode_after = |id: &EpisodeId| -> Result<bool, Fault> {
        Ok(written_episodes.contains_key(id)
            || (episode_show(id)?.is_some() && !deleted_episodes.contains(id)))
    };
    for (id, show) in &written_episodes {
        let moved = episode_show(id)?.is_some_and(|stored| stored != *show);
        if moved || !show_after(show)? || deleted_shows.contains(show) {
            return reject;
        }
    }
    for show in &deleted_shows {
        let episodes: Vec<Vec<u8>> = query_column(
            tx,
            "SELECT id FROM episode WHERE show = ?1",
            [show.as_bytes()],
        )?;
        for id in episodes {
            if !deleted_episodes.contains(&EpisodeId::from_bytes(codec::id(id)?)) {
                return reject;
            }
        }
    }
    for change in &batch.changes {
        let whole = match &change.op {
            Op::Subscribe { show } => show_after(show)? && !deleted_shows.contains(show),
            Op::Unsubscribe { .. } => true,
            op => match op.episode() {
                Some(id) => episode_after(&id)?,
                None => false,
            },
        };
        if !whole {
            return reject;
        }
    }
    Ok(())
}

/// Step 3: a show, its addresses, and one feed key per distinct key. Every
/// written show's keys were removed first, so a conflict here means two shows
/// would share an equivalent address: `Rejected`.
fn write_show(tx: &Transaction<'_>, show: &Show) -> Result<(), Fault> {
    let (state, reason, status) = codec::refresh(show.last_refresh);
    tx.prepare_cached(
        "INSERT INTO show (id, title, folded_title, description, address, podcast_guid, \
         refresh_state, refresh_reason, refresh_status) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
         ON CONFLICT (id) DO UPDATE SET title = excluded.title, \
         folded_title = excluded.folded_title, description = excluded.description, \
         address = excluded.address, podcast_guid = excluded.podcast_guid, \
         refresh_state = excluded.refresh_state, refresh_reason = excluded.refresh_reason, \
         refresh_status = excluded.refresh_status",
    )?
    .execute((
        show.id.as_bytes(),
        &show.title,
        fold(&show.title),
        &show.description,
        codec::address(&show.address),
        &show.podcast_guid,
        state,
        reason,
        status,
    ))?;
    tx.prepare_cached("DELETE FROM show_address WHERE show = ?1")?
        .execute([show.id.as_bytes()])?;
    let addresses = std::iter::once(&show.address).chain(&show.previous_addresses);
    let mut keys = HashSet::new();
    for (position, address) in addresses.enumerate() {
        tx.prepare_cached(
            "INSERT INTO show_address (show, position, address) VALUES (?1, ?2, ?3)",
        )?
        .execute((
            show.id.as_bytes(),
            codec::int(position as u64)?,
            codec::address(address),
        ))?;
        if keys.insert(address.equivalence_key()) {
            tx.prepare_cached("INSERT INTO feed_key (key, show) VALUES (?1, ?2)")?
                .execute((address.equivalence_key(), show.id.as_bytes()))?;
        }
    }
    Ok(())
}

/// Step 4: an episode with its chapters replaced whole.
fn write_episode(tx: &Transaction<'_>, episode: &Episode) -> Result<(), Fault> {
    tx.prepare_cached(
        "INSERT INTO episode (id, show, title, folded_title, published, duration_secs, audio, \
         publisher_id, enclosure, normalized_title, published_day, in_feed, feed_order) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) \
         ON CONFLICT (id) DO UPDATE SET show = excluded.show, title = excluded.title, \
         folded_title = excluded.folded_title, published = excluded.published, \
         duration_secs = excluded.duration_secs, audio = excluded.audio, \
         publisher_id = excluded.publisher_id, enclosure = excluded.enclosure, \
         normalized_title = excluded.normalized_title, published_day = excluded.published_day, \
         in_feed = excluded.in_feed, feed_order = excluded.feed_order",
    )?
    .execute(rusqlite::params![
        episode.id.as_bytes(),
        episode.show.as_bytes(),
        &episode.title,
        fold(&episode.title),
        episode.published,
        codec::opt_int(episode.duration_secs)?,
        codec::address(&episode.audio),
        &episode.keys.publisher_id,
        codec::address(&episode.keys.enclosure),
        &episode.keys.normalized_title,
        episode.keys.published_day,
        episode.in_feed,
        i64::from(episode.feed_order),
    ])?;
    tx.prepare_cached("DELETE FROM chapter WHERE episode = ?1")?
        .execute([episode.id.as_bytes()])?;
    for (position, chapter) in episode.chapters.iter().enumerate() {
        tx.prepare_cached(
            "INSERT INTO chapter (episode, position, title, start_ms, end_ms, url) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?
        .execute((
            episode.id.as_bytes(),
            codec::int(position as u64)?,
            &chapter.title,
            codec::int(chapter.start_ms)?,
            codec::opt_int(chapter.end_ms)?,
            &chapter.url,
        ))?;
    }
    Ok(())
}

/// Step 5: an episode operation through `change::apply`, written back with both
/// of its rows, as `MemoryStore` keeps them.
fn apply_change(tx: &Transaction<'_>, change: &Change) -> Result<(), Fault> {
    let Some(id) = change.op.episode() else {
        return Ok(());
    };
    let mut listening = read_listening(tx, id.as_bytes())?;
    let mut entry = read_queue(tx, id.as_bytes())?.unwrap_or(QueueEntry {
        episode: id,
        member: None,
        index: None,
    });
    change::apply(change, &mut listening, &mut entry);
    let (seek_counter, seek) = codec::stamped(&listening.seek, |value| codec::int(*value))?;
    let (furthest_counter, furthest) =
        codec::stamped(&listening.furthest, |value| codec::int(*value))?;
    let (played_counter, played) = codec::stamped(&listening.played, |value| Ok(*value))?;
    tx.prepare_cached(
        "INSERT OR REPLACE INTO listening (episode, seek_counter, seek_ms, furthest_counter, \
         furthest_ms, played_counter, played) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
    )?
    .execute((
        id.as_bytes(),
        seek_counter,
        seek,
        furthest_counter,
        furthest,
        played_counter,
        played,
    ))?;
    let (member_counter, member) = codec::stamped(&entry.member, |value| Ok(*value))?;
    let (index_counter, index) = codec::stamped(&entry.index, |value| Ok(value.clone()))?;
    tx.prepare_cached(
        "INSERT OR REPLACE INTO queue_entry (episode, member_counter, member, index_counter, \
         index_text) VALUES (?1, ?2, ?3, ?4, ?5)",
    )?
    .execute((id.as_bytes(), member_counter, member, index_counter, index))?;
    Ok(())
}

/// The Debug UI tests' stopped write (data-model.md `UI test fixture.rendezvous`;
/// research R27, R31): armed by the launch argument, the next commit whose batch
/// writes the show titled [`rendezvous::TITLE`] writes its changed pages to the
/// database file and then pauses inside its transaction until kora is stopped.
/// The next open must roll the journal back.
#[cfg(feature = "write-rendezvous")]
pub mod rendezvous {
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use kora_library::change::Batch;
    use rusqlite::Transaction;

    use super::Fault;

    /// The launch argument that arms the pause.
    pub const ARM_ARGUMENT: &str = "--kora-ui-test-arm-pause";
    /// The title of the show whose write pauses.
    pub const TITLE: &str = "KORA-UITEST-PAUSE";

    static PAUSED: AtomicBool = AtomicBool::new(false);
    static USED: AtomicBool = AtomicBool::new(false);

    /// Whether a commit is paused at the rendezvous.
    pub fn paused() -> bool {
        PAUSED.load(Ordering::SeqCst)
    }

    fn armed() -> bool {
        static ARMED: OnceLock<bool> = OnceLock::new();
        *ARMED.get_or_init(|| std::env::args().any(|argument| argument == ARM_ARGUMENT))
    }

    /// Whether `batch` writes the paused show.
    pub(crate) fn due(batch: &Batch) -> bool {
        batch.write_shows.iter().any(|show| show.title == TITLE)
    }

    /// Pauses an armed, due commit, once, after its pages reach the file.
    pub(super) fn pause_if_due(tx: &Transaction<'_>, batch: &Batch) -> Result<(), Fault> {
        if !armed() || !due(batch) || USED.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        tx.flush_prepared_statement_cache();
        tx.cache_flush()?;
        PAUSED.store(true, Ordering::SeqCst);
        loop {
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}
