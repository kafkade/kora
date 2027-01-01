//! Finding, making and opening the encrypted library
//! ([spec 006 contracts/library-boundary.md]): the pointer's bytes, table A's
//! launch decision, new ids and keys, and the categories every failure is
//! reported as. Rust decides; Swift moves bytes and talks to Apple.
//!
//! No value here holds a key, path or content. A library id isn't secret, but
//! `Debug` doesn't print it either.
//!
//! [spec 006 contracts/library-boundary.md]: https://github.com/kafkade/kora/blob/main/specs/006-encrypted-library-storage/contracts/library-boundary.md

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use crate::{KoraError, enter};

/// Why kora didn't open or make its library (contracts/refusals.md): a
/// category only. Swift words each one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum Refusal {
    UnsafeDatabaseCode,
    LibraryMissing,
    NotEncrypted,
    WrongKey,
    Damaged,
    WrongKeyOrDamaged,
    NeedsRepair,
    Busy,
    AlreadyExists,
    CantWrite,
    Failed,
    PointerUnreadable,
    NewerKora,
    LibraryWithoutPointer,
    UnexpectedFiles,
    NotProtected,
    KeyUnreadable,
    KeyMissing,
    NotKoraLibrary,
    KeyExists,
    KeyNotSaved,
    NoRandomness,
    NoAccessGroup,
}

impl From<kora_store::Refusal> for Refusal {
    fn from(refusal: kora_store::Refusal) -> Self {
        use kora_store::Refusal as R;
        match refusal {
            R::UnsafeDatabaseCode => Refusal::UnsafeDatabaseCode,
            R::LibraryMissing => Refusal::LibraryMissing,
            R::NotEncrypted => Refusal::NotEncrypted,
            R::WrongKey => Refusal::WrongKey,
            R::Damaged => Refusal::Damaged,
            R::WrongKeyOrDamaged => Refusal::WrongKeyOrDamaged,
            R::NeedsRepair => Refusal::NeedsRepair,
            R::Busy => Refusal::Busy,
            R::AlreadyExists => Refusal::AlreadyExists,
            R::CantWrite => Refusal::CantWrite,
            R::Failed => Refusal::Failed,
            R::PointerUnreadable => Refusal::PointerUnreadable,
            R::NewerKora => Refusal::NewerKora,
            R::LibraryWithoutPointer => Refusal::LibraryWithoutPointer,
            R::UnexpectedFiles => Refusal::UnexpectedFiles,
            R::NotProtected => Refusal::NotProtected,
            R::KeyUnreadable => Refusal::KeyUnreadable,
            R::KeyMissing => Refusal::KeyMissing,
            R::NotKoraLibrary => Refusal::NotKoraLibrary,
            R::KeyExists => Refusal::KeyExists,
            R::KeyNotSaved => Refusal::KeyNotSaved,
            R::NoRandomness => Refusal::NoRandomness,
            R::NoAccessGroup => Refusal::NoAccessGroup,
        }
    }
}

/// Why `Library.create` or `Library.open` returned no library (data-model.md
/// `OpenFailure`): its phase, as the variant, and its category. Holds no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Error)]
pub enum OpenFailure {
    /// Decided before any write: nothing changed, except after the rollback
    /// `rolled_back` reports (table B row B11).
    Refused {
        category: Refusal,
        rolled_back: bool,
    },
    /// A create step stopped; the next launch decides again from the disk.
    CreationFailed { category: Refusal },
    /// An accepted library failed while being prepared.
    MaintenanceFailed { category: Refusal },
}

impl OpenFailure {
    pub(crate) fn refused(category: kora_store::Refusal) -> Self {
        OpenFailure::Refused {
            category: category.into(),
            rolled_back: false,
        }
    }

    pub(crate) fn creation_failed(category: kora_store::Refusal) -> Self {
        OpenFailure::CreationFailed {
            category: category.into(),
        }
    }
}

impl From<kora_store::OpenFailure> for OpenFailure {
    fn from(failure: kora_store::OpenFailure) -> Self {
        let category = failure.category.into();
        match failure.phase {
            kora_store::Phase::Refused => OpenFailure::Refused {
                category,
                rolled_back: failure.rolled_back,
            },
            kora_store::Phase::CreationFailed => OpenFailure::CreationFailed { category },
            kora_store::Phase::MaintenanceFailed => OpenFailure::MaintenanceFailed { category },
        }
    }
}

impl fmt::Display for OpenFailure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self, f)
    }
}

impl std::error::Error for OpenFailure {}

/// What opening the library did that the listener is told once (data-model.md
/// `OpenNotices`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, uniffi::Record)]
pub struct OpenNotices {
    /// An interrupted write was rolled back (L13).
    pub journal_repaired: bool,
    /// The key check was written again (L10).
    pub key_check_repaired: bool,
}

impl From<kora_store::OpenNotices> for OpenNotices {
    fn from(notices: kora_store::OpenNotices) -> Self {
        OpenNotices {
            journal_repaired: notices.journal_repaired,
            key_check_repaired: notices.key_check_repaired,
        }
    }
}

/// What the pointer says (data-model.md `PointerRead.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum PointerKind {
    None,
    Unreadable,
    Newer,
    Creating,
    Created,
}

/// The state a pointer records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum PointerState {
    Creating,
    Created,
}

/// A pointer, read (data-model.md `PointerRead`).
#[derive(Clone, PartialEq, Eq, Hash, uniffi::Record)]
pub struct PointerRead {
    pub kind: PointerKind,
    /// 16 bytes, only for `Creating` and `Created`.
    pub library_id: Option<Vec<u8>>,
    pub started_again: bool,
}

/// The names in `libraries/` (data-model.md `LaunchFacts.libraries_entries`).
/// A missing folder is an empty list.
#[derive(Clone, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum LibrariesEntries {
    Names { names: Vec<String> },
    Unreadable,
}

/// The names in the pointer's library folder (data-model.md
/// `LaunchFacts.folder_entries`).
#[derive(Clone, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum FolderEntries {
    Names { names: Vec<String> },
    Absent,
    Unreadable,
}

/// The library folder's protection, read back (data-model.md
/// `LaunchFacts.protection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum Protection {
    Held,
    NotHeld,
    Unreadable,
    NoFolder,
}

/// What reading the key item found; never the key (data-model.md
/// `LaunchFacts.key`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum KeyFact {
    Found,
    WrongLength,
    Missing,
    NotAvailableNow,
    Failed,
}

/// Everything table A decides from (data-model.md `LaunchFacts`).
#[derive(Clone, PartialEq, Eq, Hash, uniffi::Record)]
pub struct LaunchFacts {
    pub pointer: PointerRead,
    pub libraries_entries: LibrariesEntries,
    pub folder_entries: FolderEntries,
    pub protection: Protection,
    pub key: KeyFact,
}

/// The step to take (data-model.md `LaunchStep.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, uniffi::Enum)]
pub enum StepKind {
    CreateFirst,
    ContinueCreating,
    StartAgain,
    Open,
    WaitForUnlock,
    Refuse,
}

/// What `plan_launch` decided (data-model.md `LaunchStep`).
#[derive(Clone, PartialEq, Eq, Hash, uniffi::Record)]
pub struct LaunchStep {
    pub kind: StepKind,
    /// The pointer's id, for `ContinueCreating` and `Open`.
    pub library_id: Option<Vec<u8>>,
    /// `ContinueCreating` only: make and save a new key (A19).
    pub make_key: bool,
    /// `Open` only: mark the pointer `created` (A16).
    pub mark_created: bool,
    /// `StartAgain` only: remove the old id's folder, which is empty.
    pub remove_empty_folder: bool,
    /// Whether the pointer this step writes carries the startup notice.
    pub started_again: bool,
    /// `Refuse` only.
    pub refusal: Option<Refusal>,
}

impl fmt::Debug for PointerRead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PointerRead")
            .field("kind", &self.kind)
            .field("started_again", &self.started_again)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for LibrariesEntries {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LibrariesEntries::Names { names } => write!(f, "Names({} names)", names.len()),
            LibrariesEntries::Unreadable => f.write_str("Unreadable"),
        }
    }
}

impl fmt::Debug for FolderEntries {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FolderEntries::Names { names } => write!(f, "Names({} names)", names.len()),
            FolderEntries::Absent => f.write_str("Absent"),
            FolderEntries::Unreadable => f.write_str("Unreadable"),
        }
    }
}

impl fmt::Debug for LaunchFacts {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchFacts")
            .field("pointer", &self.pointer)
            .field("libraries_entries", &self.libraries_entries)
            .field("folder_entries", &self.folder_entries)
            .field("protection", &self.protection)
            .field("key", &self.key)
            .finish()
    }
}

impl fmt::Debug for LaunchStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LaunchStep")
            .field("kind", &self.kind)
            .field("make_key", &self.make_key)
            .field("mark_created", &self.mark_created)
            .field("remove_empty_folder", &self.remove_empty_folder)
            .field("started_again", &self.started_again)
            .field("refusal", &self.refusal)
            .finish_non_exhaustive()
    }
}

/// Read a pointer's bytes; `None` when there is no pointer. Bad bytes are
/// `Unreadable`, never an error.
#[uniffi::export]
pub fn read_pointer(bytes: Option<Vec<u8>>) -> Result<PointerRead, KoraError> {
    enter();
    let read = kora_store::read_pointer(bytes.as_deref());
    Ok(PointerRead {
        kind: match read.kind {
            kora_store::PointerKind::None => PointerKind::None,
            kora_store::PointerKind::Unreadable => PointerKind::Unreadable,
            kora_store::PointerKind::Newer => PointerKind::Newer,
            kora_store::PointerKind::Creating => PointerKind::Creating,
            kora_store::PointerKind::Created => PointerKind::Created,
        },
        library_id: read.library_id.map(|id| id.to_vec()),
        started_again: read.started_again,
    })
}

/// A pointer's bytes: the only writer of the format. An id that isn't 16
/// bytes is `NotFound`.
#[uniffi::export]
pub fn pointer_bytes(
    library_id: Vec<u8>,
    state: PointerState,
    started_again: bool,
) -> Result<Vec<u8>, KoraError> {
    enter();
    let id = library_id_bytes(&library_id).ok_or(KoraError::NotFound)?;
    let state = match state {
        PointerState::Creating => kora_store::PointerState::Creating,
        PointerState::Created => kora_store::PointerState::Created,
    };
    Ok(kora_store::pointer_bytes(&id, state, started_again))
}

/// Table A: the step to take, from facts that need no key. Pure: the same
/// facts give the same step, and it makes no id or key. A pointer id that
/// isn't 16 bytes can't come from `read_pointer`, and is refused as `Failed`.
#[uniffi::export]
pub fn plan_launch(facts: LaunchFacts) -> Result<LaunchStep, KoraError> {
    enter();
    let Some(facts) = store_facts(facts) else {
        return Ok(LaunchStep {
            kind: StepKind::Refuse,
            library_id: None,
            make_key: false,
            mark_created: false,
            remove_empty_folder: false,
            started_again: false,
            refusal: Some(Refusal::Failed),
        });
    };
    let step = kora_store::plan_launch(&facts);
    Ok(LaunchStep {
        kind: match step.kind {
            kora_store::StepKind::CreateFirst => StepKind::CreateFirst,
            kora_store::StepKind::ContinueCreating => StepKind::ContinueCreating,
            kora_store::StepKind::StartAgain => StepKind::StartAgain,
            kora_store::StepKind::Open => StepKind::Open,
            kora_store::StepKind::WaitForUnlock => StepKind::WaitForUnlock,
            kora_store::StepKind::Refuse => StepKind::Refuse,
        },
        library_id: step.library_id.map(|id| id.to_vec()),
        make_key: step.make_key,
        mark_created: step.mark_created,
        remove_empty_folder: step.remove_empty_folder,
        started_again: step.started_again,
        refusal: step.refusal.map(Refusal::from),
    })
}

/// The name of a library's folder in `libraries/`: its id as 32 lowercase
/// hexadecimal characters. An id that isn't 16 bytes is `NotFound`.
#[uniffi::export]
pub fn library_folder_name(library_id: Vec<u8>) -> Result<String, KoraError> {
    enter();
    let id = library_id_bytes(&library_id).ok_or(KoraError::NotFound)?;
    Ok(kora_store::library_folder_name(&id))
}

/// A new library id: 16 bytes from the system's random source.
#[uniffi::export]
pub fn new_library_id() -> Result<Vec<u8>, KoraError> {
    enter();
    kora_store::new_library_id()
        .map(|id| id.to_vec())
        .map_err(|_| KoraError::RandomnessUnavailable)
}

/// A new database key: 32 bytes from the system's random source, for Swift to
/// save in the Keychain. Rust keeps no copy.
#[uniffi::export]
pub fn new_database_key() -> Result<Vec<u8>, KoraError> {
    enter();
    let key = kora_store::new_database_key().map_err(|_| KoraError::RandomnessUnavailable)?;
    Ok(key.expose().to_vec())
}

fn library_id_bytes(bytes: &[u8]) -> Option<[u8; 16]> {
    bytes.try_into().ok()
}

fn store_facts(facts: LaunchFacts) -> Option<kora_store::LaunchFacts> {
    let library_id = match facts.pointer.library_id {
        Some(id) => Some(library_id_bytes(&id)?),
        None => None,
    };
    Some(kora_store::LaunchFacts {
        pointer: kora_store::PointerRead {
            kind: match facts.pointer.kind {
                PointerKind::None => kora_store::PointerKind::None,
                PointerKind::Unreadable => kora_store::PointerKind::Unreadable,
                PointerKind::Newer => kora_store::PointerKind::Newer,
                PointerKind::Creating => kora_store::PointerKind::Creating,
                PointerKind::Created => kora_store::PointerKind::Created,
            },
            library_id,
            started_again: facts.pointer.started_again,
        },
        libraries_entries: match facts.libraries_entries {
            LibrariesEntries::Names { names } => kora_store::LibrariesEntries::Names(names),
            LibrariesEntries::Unreadable => kora_store::LibrariesEntries::Unreadable,
        },
        folder_entries: match facts.folder_entries {
            FolderEntries::Names { names } => kora_store::FolderEntries::Names(names),
            FolderEntries::Absent => kora_store::FolderEntries::Absent,
            FolderEntries::Unreadable => kora_store::FolderEntries::Unreadable,
        },
        protection: match facts.protection {
            Protection::Held => kora_store::Protection::Held,
            Protection::NotHeld => kora_store::Protection::NotHeld,
            Protection::Unreadable => kora_store::Protection::Unreadable,
            Protection::NoFolder => kora_store::Protection::NoFolder,
        },
        key: match facts.key {
            KeyFact::Found => kora_store::KeyFact::Found,
            KeyFact::WrongLength => kora_store::KeyFact::WrongLength,
            KeyFact::Missing => kora_store::KeyFact::Missing,
            KeyFact::NotAvailableNow => kora_store::KeyFact::NotAvailableNow,
            KeyFact::Failed => kora_store::KeyFact::Failed,
        },
    })
}

/// The library's lease, held exclusively while Swift removes a library folder
/// that holds only the lease's file, before starting again (row A15; spec 008
/// plan Revision 2). Released when Swift drops it.
#[derive(uniffi::Object)]
pub struct LibraryFolderHold {
    hold: kora_store::FolderHold,
}

#[uniffi::export]
impl LibraryFolderHold {
    /// The lease's file name in the folder, for Swift to remove while it holds
    /// this.
    pub fn lease_file_name(&self) -> Result<String, KoraError> {
        enter();
        Ok(self.hold.file_name().to_string())
    }
}

/// Holds the lease of the library in `folder`, which must exist, so Swift may
/// remove the lease's file and the empty folder. A failure is `CreationFailed`:
/// starting again stops, and the next launch decides again.
#[uniffi::export]
pub fn hold_library_folder(folder: String) -> Result<Arc<LibraryFolderHold>, OpenFailure> {
    enter();
    kora_store::FolderHold::take(Path::new(&folder))
        .map(|hold| Arc::new(LibraryFolderHold { hold }))
        .map_err(OpenFailure::creation_failed)
}

/// Debug UI tests only: whether a commit is paused at the write rendezvous
/// (spec 006 data-model.md `UI test fixture.rendezvous`). Always exported, so
/// the bindings match in every build; `Ok(false)` unless `kora-store`'s
/// `write-rendezvous` is built in, which only `fault-injection` (Debug) does.
#[uniffi::export]
pub fn ui_test_write_paused() -> Result<bool, KoraError> {
    enter();
    #[cfg(feature = "fault-injection")]
    return Ok(kora_store::rendezvous::paused());
    #[cfg(not(feature = "fault-injection"))]
    Ok(false)
}
