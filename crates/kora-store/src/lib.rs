//! kora's encrypted library store ([spec 006], [ADR-018]): spec 004's
//! [`LibraryStore`](kora_library::store::LibraryStore) kept on the device in
//! kafkade-core's [vault format], always encrypted.
//!
//! - [`EncryptedStore`] creates, opens and commits through kafkade-store, which
//!   makes and reads every file: this crate opens no file itself and knows the
//!   library's file names only through [`kafkade_store::LibraryPaths`].
//! - [`plan_launch`] decides each launch step from facts that need no key
//!   (contracts/launch.md table A); creating and opening decide from an
//!   inspection of the library's path (table B).
//! - [`read_pointer`] and [`pointer_bytes`] read and write the plain pointer
//!   that names the library.
//!
//! Every failure is a category with no data: no path, key, id or content.
//! Nothing here logs.
//!
//! [spec 006]: https://github.com/kafkade/kora/blob/main/specs/006-encrypted-library-storage/spec.md
//! [ADR-018]: https://github.com/kafkade/kora/blob/main/docs/adr/018-encrypted-library-store.md
//! [vault format]: https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library

mod codec;
mod inspection;
mod keys;
mod launch;
mod pointer;
mod schema;
mod store;

#[cfg(test)]
mod tests;

// Lets the test support shared with `tests/` name this crate the same way there.
#[cfg(test)]
extern crate self as kora_store;

use std::fmt;
use std::io;

use kafkade_store::{CreateError, LeaseError, OpenError, StoreError};
use rusqlite::ffi;

pub use keys::{KEY_LENGTH, database_key, new_database_key, new_library_id};
pub use launch::{
    FolderEntries, KeyFact, LaunchFacts, LaunchStep, LibrariesEntries, Protection, StepKind,
    library_folder_name, plan_launch,
};
pub use pointer::{PointerKind, PointerRead, PointerState, pointer_bytes, read_pointer};
pub use schema::SET;
#[cfg(feature = "write-rendezvous")]
pub use store::rendezvous;
pub use store::{DATABASE, EncryptedStore, FolderHold};

/// Why kora didn't open or make its library (contracts/refusals.md): a
/// category only, with no data. Swift words each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Refusal {
    /// The database code isn't safe to use (L1–L3, L19, L20).
    UnsafeDatabaseCode,
    /// The library isn't here, though signs of it are (L4, A13, A14, A20, B5).
    LibraryMissing,
    /// The library's file isn't encrypted (L5, L6).
    NotEncrypted,
    /// The key doesn't match the library (L7).
    WrongKey,
    /// The library looks damaged (L8).
    Damaged,
    /// Either the key doesn't match or the library is damaged (L9).
    WrongKeyOrDamaged,
    /// An unfinished write can't be repaired safely (L12, L14).
    NeedsRepair,
    /// Another copy of kora holds the library (L15).
    Busy,
    /// Library files were found where none were expected (L16).
    AlreadyExists,
    /// The library opens but can't be saved to.
    CantWrite,
    /// Anything else, including a value this build doesn't know.
    Failed,
    /// The pointer can't be read (A1).
    PointerUnreadable,
    /// A newer kora made the pointer or the library (A2, B13, B15, L11, L17).
    NewerKora,
    /// Library files without a pointer (A5).
    LibraryWithoutPointer,
    /// Names kora doesn't recognise beside the library (A6, A7, B6).
    UnexpectedFiles,
    /// The library's protection doesn't read back (A8).
    NotProtected,
    /// The key item can't be read (A10).
    KeyUnreadable,
    /// The library is here, but its key isn't (A12, A17).
    KeyMissing,
    /// The library's file belongs to something else (B2, B9, B12, B14).
    NotKoraLibrary,
    /// A key item kora didn't expect is already saved.
    KeyExists,
    /// A new key item couldn't be saved.
    KeyNotSaved,
    /// No random id or key could be made.
    NoRandomness,
    /// The build has no Keychain access group.
    NoAccessGroup,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

impl std::error::Error for Refusal {}

/// Where a failure to make or open the library happened (data-model.md
/// `OpenFailure.phase`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// Decided before any write: nothing changed, except after the rollback
    /// that `rolled_back` reports.
    Refused,
    /// A create step stopped; the next launch decides again from the disk.
    CreationFailed,
    /// An accepted library failed while being prepared; only the changes
    /// contracts/refusals.md § After maintenance began lists.
    MaintenanceFailed,
}

/// Why `EncryptedStore::create` or `EncryptedStore::open` returned no store
/// (data-model.md `OpenFailure`). Holds no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct OpenFailure {
    pub phase: Phase,
    pub category: Refusal,
    /// The refusal came after SQLite rolled back an interrupted write (table B
    /// row B11): the one exception to refusals that change nothing.
    pub rolled_back: bool,
}

impl OpenFailure {
    pub(crate) fn refused(category: Refusal) -> Self {
        OpenFailure {
            phase: Phase::Refused,
            category,
            rolled_back: false,
        }
    }

    pub(crate) fn creation_failed(category: Refusal) -> Self {
        OpenFailure {
            phase: Phase::CreationFailed,
            category,
            rolled_back: false,
        }
    }

    pub(crate) fn maintenance_failed(category: Refusal) -> Self {
        OpenFailure {
            phase: Phase::MaintenanceFailed,
            category,
            rolled_back: false,
        }
    }
}

impl fmt::Display for OpenFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

impl std::error::Error for OpenFailure {}

/// What opening the library did that the listener is told about once
/// (data-model.md `OpenNotices`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct OpenNotices {
    /// An interrupted write was rolled back (L13).
    pub journal_repaired: bool,
    /// The key check was written again (L10).
    pub key_check_repaired: bool,
}

/// The category of a kafkade-store open, inspect or key-check result. A value
/// this build doesn't know is `Failed`.
pub(crate) fn open_error(error: OpenError) -> Refusal {
    match error {
        OpenError::UnsafeEngine(_) => Refusal::UnsafeDatabaseCode,
        OpenError::NotFound => Refusal::LibraryMissing,
        OpenError::NotEncrypted => Refusal::NotEncrypted,
        OpenError::ProbablyWrongKey => Refusal::WrongKey,
        OpenError::ProbablyDamaged => Refusal::Damaged,
        OpenError::WrongKeyOrDamaged => Refusal::WrongKeyOrDamaged,
        OpenError::NeedsRepair => Refusal::NeedsRepair,
        OpenError::Busy => Refusal::Busy,
        OpenError::AlreadyExists => Refusal::AlreadyExists,
        OpenError::KeyCheckNewer => Refusal::NewerKora,
        OpenError::CantWrite => Refusal::CantWrite,
        OpenError::File(kind) => file_error(kind),
        OpenError::Database(failure) => sqlite_code(failure.code()),
        _ => Refusal::Failed,
    }
}

/// The category of a failed creation that put nothing at the path. A library
/// `create` did put there is opened instead, so its variants aren't mapped here.
pub(crate) fn create_error(error: &CreateError) -> Refusal {
    match error {
        CreateError::NotCreated(error) => open_error(*error),
        CreateError::Migration(error) => store_error(error),
        _ => Refusal::Failed,
    }
}

/// The category of a migration runner error, read by variant; for a failed
/// step or database error only SQLite's extended code is read (research R17),
/// so each keeps the category it had before kafkade-core v0.4.0 (spec 008
/// research R2).
pub(crate) fn store_error(error: &StoreError) -> Refusal {
    match error {
        StoreError::StepFailed { cause, .. } | StoreError::Database(cause) => {
            sqlite_code(cause.code())
        }
        StoreError::Busy { .. } => Refusal::Busy,
        StoreError::Ahead { .. } => Refusal::NewerKora,
        StoreError::AnotherSet
        | StoreError::UnmarkedNotEmpty
        | StoreError::UnmarkedNumbered { .. } => Refusal::NotKoraLibrary,
        StoreError::ReadOnly => Refusal::CantWrite,
        _ => Refusal::Failed,
    }
}

/// The category of a SQLite error on kora's own connection.
pub(crate) fn sqlite_error(error: &rusqlite::Error) -> Refusal {
    error.sqlite_error().map_or(Refusal::Failed, |error| {
        sqlite_code(error.extended_code.get())
    })
}

fn sqlite_code(code: i32) -> Refusal {
    match code & 0xff {
        ffi::SQLITE_BUSY | ffi::SQLITE_LOCKED => Refusal::Busy,
        ffi::SQLITE_FULL | ffi::SQLITE_READONLY => Refusal::CantWrite,
        _ => Refusal::Failed,
    }
}

/// The category of a lease that wasn't taken (spec 008 data-model.md
/// `Storage failure category`).
pub(crate) fn lease_error(error: LeaseError) -> Refusal {
    match error {
        LeaseError::Busy => Refusal::Busy,
        LeaseError::File(kind) => file_error(kind),
        _ => Refusal::Failed,
    }
}

fn file_error(kind: io::ErrorKind) -> Refusal {
    match kind {
        io::ErrorKind::StorageFull | io::ErrorKind::ReadOnlyFilesystem => Refusal::CantWrite,
        _ => Refusal::Failed,
    }
}
