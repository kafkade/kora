//! Table A of contracts/launch.md: what to do at launch, before any key is
//! used. `plan_launch` is pure: the same facts give the same step, and it makes
//! no id or key. Names in the library's folder are sorted only through
//! kafkade-store's `LibraryPaths` (research R50).

use std::ffi::OsStr;
use std::path::Path;

use kafkade_store::LibraryPaths;

use crate::Refusal;
use crate::pointer::{PointerKind, PointerRead, hex};
use crate::store::DATABASE;

/// The names in `libraries/` (data-model.md `LaunchFacts.libraries_entries`).
/// A missing folder is an empty list. `Debug` counts the names: a folder's name
/// is a library id.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum LibrariesEntries {
    Names(Vec<String>),
    Unreadable,
}

/// The names in the pointer's library folder (data-model.md
/// `LaunchFacts.folder_entries`); Swift lists them and opens no file. `Debug`
/// counts the names.
#[derive(Clone, PartialEq, Eq, Hash)]
pub enum FolderEntries {
    Names(Vec<String>),
    Absent,
    Unreadable,
}

impl std::fmt::Debug for LibrariesEntries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LibrariesEntries::Names(names) => write!(f, "Names({} names)", names.len()),
            LibrariesEntries::Unreadable => f.write_str("Unreadable"),
        }
    }
}

impl std::fmt::Debug for FolderEntries {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FolderEntries::Names(names) => write!(f, "Names({} names)", names.len()),
            FolderEntries::Absent => f.write_str("Absent"),
            FolderEntries::Unreadable => f.write_str("Unreadable"),
        }
    }
}

/// The library folder's protection, read back (data-model.md
/// `LaunchFacts.protection`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Protection {
    Held,
    NotHeld,
    Unreadable,
    NoFolder,
}

/// What reading the key item found; never the key (data-model.md
/// `LaunchFacts.key`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyFact {
    Found,
    WrongLength,
    Missing,
    NotAvailableNow,
    Failed,
}

/// Everything table A decides from (data-model.md `LaunchFacts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchFacts {
    pub pointer: PointerRead,
    pub libraries_entries: LibrariesEntries,
    pub folder_entries: FolderEntries,
    pub protection: Protection,
    pub key: KeyFact,
}

/// The step to take (data-model.md `LaunchStep.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepKind {
    CreateFirst,
    ContinueCreating,
    StartAgain,
    Open,
    WaitForUnlock,
    Refuse,
}

/// What `plan_launch` decided (data-model.md `LaunchStep`).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct LaunchStep {
    pub kind: StepKind,
    /// The pointer's id, for `ContinueCreating` and `Open`. `CreateFirst` and
    /// `StartAgain` carry none: Swift asks `new_library_id()`.
    pub library_id: Option<[u8; 16]>,
    /// `ContinueCreating` only: make and save a new key (A19); false reuses the
    /// saved one (A18).
    pub make_key: bool,
    /// `Open` only: the pointer says `creating`, so mark it `created` (A16).
    pub mark_created: bool,
    /// `StartAgain` only: remove the old id's folder, which is empty.
    pub remove_empty_folder: bool,
    /// Whether the pointer this step writes carries the startup notice: set by
    /// starting again over a created library (A15), kept otherwise.
    pub started_again: bool,
    /// `Refuse` only.
    pub refusal: Option<Refusal>,
}

impl std::fmt::Debug for LaunchStep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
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

impl LaunchStep {
    fn new(kind: StepKind) -> Self {
        LaunchStep {
            kind,
            library_id: None,
            make_key: false,
            mark_created: false,
            remove_empty_folder: false,
            started_again: false,
            refusal: None,
        }
    }

    fn refuse(refusal: Refusal) -> Self {
        LaunchStep {
            refusal: Some(refusal),
            ..LaunchStep::new(StepKind::Refuse)
        }
    }
}

/// The name of a library's folder in `libraries/`: its id as 32 lowercase
/// hexadecimal characters.
pub fn library_folder_name(library_id: &[u8; 16]) -> String {
    hex(library_id)
}

/// What the library's folder holds, sorted by `LibraryPaths` (data-model.md
/// `Library folder.entries`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sorted {
    library_files: bool,
    leftovers: bool,
    other: bool,
}

fn sort(names: &[String]) -> Sorted {
    let mut sorted = Sorted {
        library_files: false,
        leftovers: false,
        other: false,
    };
    let Some(paths) = LibraryPaths::new(Path::new(DATABASE)) else {
        sorted.other = !names.is_empty();
        return sorted;
    };
    let library_files = [
        paths.database(),
        paths.journal(),
        paths.log(),
        paths.log_index(),
        paths.key_check(),
    ];
    for name in names {
        let name = OsStr::new(name.as_str());
        if library_files
            .iter()
            .any(|file| file.file_name() == Some(name))
        {
            sorted.library_files = true;
        } else if paths.leftover(name).is_some() {
            sorted.leftovers = true;
        } else {
            sorted.other = true;
        }
    }
    sorted
}

/// Table A, rows A1 to A22 in order: the first matching row decides, and any
/// combination no row lists is refused as `Failed` (A22).
pub fn plan_launch(facts: &LaunchFacts) -> LaunchStep {
    use FolderEntries as Folder;
    use KeyFact as Key;
    use LaunchStep as Step;

    let pointer = &facts.pointer;
    match pointer.kind {
        PointerKind::Unreadable => return Step::refuse(Refusal::PointerUnreadable),
        PointerKind::Newer => return Step::refuse(Refusal::NewerKora),
        _ => {}
    }
    let LibrariesEntries::Names(libraries) = &facts.libraries_entries else {
        return Step::refuse(Refusal::Failed);
    };
    let (id, created) = match (pointer.kind, pointer.library_id) {
        (PointerKind::None, _) if libraries.is_empty() => {
            return Step::new(StepKind::CreateFirst);
        }
        (PointerKind::None, _) => return Step::refuse(Refusal::LibraryWithoutPointer),
        (PointerKind::Created, Some(id)) => (id, true),
        (PointerKind::Creating, Some(id)) => (id, false),
        _ => return Step::refuse(Refusal::Failed),
    };
    let own = library_folder_name(&id);
    if libraries.iter().any(|name| *name != own) {
        return Step::refuse(Refusal::UnexpectedFiles);
    }
    let sorted = match &facts.folder_entries {
        Folder::Unreadable => return Step::refuse(Refusal::UnexpectedFiles),
        Folder::Names(names) => {
            let sorted = sort(names);
            if sorted.other {
                return Step::refuse(Refusal::UnexpectedFiles);
            }
            Some(sorted)
        }
        Folder::Absent => None,
    };
    let library_files = sorted.is_some_and(|sorted| sorted.library_files);
    if library_files
        && matches!(
            facts.protection,
            Protection::NotHeld | Protection::Unreadable
        )
    {
        return Step::refuse(Refusal::NotProtected);
    }
    match facts.key {
        Key::NotAvailableNow => return Step::new(StepKind::WaitForUnlock),
        Key::WrongLength | Key::Failed => return Step::refuse(Refusal::KeyUnreadable),
        Key::Found | Key::Missing => {}
    }
    let found = facts.key == Key::Found;
    let held = facts.protection == Protection::Held;
    let empty = sorted.is_none_or(|sorted| !sorted.leftovers);
    let keep = pointer.started_again;
    let with_id = |kind| Step {
        library_id: Some(id),
        started_again: keep,
        ..Step::new(kind)
    };

    if library_files {
        return match (held, found) {
            // A11, A16.
            (true, true) => Step {
                mark_created: !created,
                ..with_id(StepKind::Open)
            },
            // A12, A17.
            (true, false) => Step::refuse(Refusal::KeyMissing),
            _ => Step::refuse(Refusal::Failed),
        };
    }
    if created {
        if sorted.is_some() && !empty {
            // A13: only leftovers; kora won't start again over them.
            return Step::refuse(Refusal::LibraryMissing);
        }
        return if found {
            // A14.
            Step::refuse(Refusal::LibraryMissing)
        } else {
            // A15.
            Step {
                remove_empty_folder: sorted.is_some(),
                started_again: true,
                ..Step::new(StepKind::StartAgain)
            }
        };
    }
    match (sorted.is_some(), found) {
        // A18: this device's own unfinished creation, with the key it saved.
        (true, true) => with_id(StepKind::ContinueCreating),
        // A19.
        (true, false) => Step {
            make_key: true,
            ..with_id(StepKind::ContinueCreating)
        },
        // A20: a pointer restored from a backup, with its key item.
        (false, true) => Step::refuse(Refusal::LibraryMissing),
        // A21.
        (false, false) => Step {
            started_again: keep,
            ..Step::new(StepKind::StartAgain)
        },
    }
}
