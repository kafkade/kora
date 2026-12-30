//! A test-only stand-in for `KoraKit`'s side of launch (contracts/launch.md),
//! so Rust tests can run whole launches: the library lock, the pointer written
//! beside, synced, renamed and its folder synced, the library folder, and a
//! made-up Keychain of files. It follows each `LaunchStep` and decides nothing
//! itself. Its stop points are the first-launch boundaries of
//! contracts/shared-checks.md § First creation.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use kafkade_crypt::DatabaseKey;

use crate::{
    EncryptedStore, FolderEntries, KeyFact, LaunchFacts, LaunchStep, LibrariesEntries, OpenFailure,
    PointerKind, PointerState, Protection, Refusal, StepKind, database_key, library_folder_name,
    new_database_key, new_library_id, plan_launch, pointer_bytes, read_pointer,
};

const LOCK: &str = "library.lock";
const POINTER: &str = "library-pointer";
const LIBRARIES: &str = "libraries";
const KEYCHAIN: &str = "keychain";

fn point(name: &'static str) {
    kafkade_testkit::interrupt::point(name);
}

/// kora's folder: `Application Support/kora/` in the apps.
#[derive(Debug, Clone)]
pub(crate) struct Root(pub(crate) PathBuf);

/// How a launch ended.
pub(crate) enum Launched {
    Opened(EncryptedStore, LaunchStep),
    Refused(LaunchStep),
    Failed(OpenFailure, LaunchStep),
}

impl Launched {
    pub(crate) fn step(&self) -> LaunchStep {
        match self {
            Launched::Opened(_, step) | Launched::Refused(step) | Launched::Failed(_, step) => {
                *step
            }
        }
    }

    pub(crate) fn store(self) -> EncryptedStore {
        match self {
            Launched::Opened(store, _) => store,
            Launched::Refused(step) => panic!("refused: {step:?}"),
            Launched::Failed(failure, step) => panic!("failed: {failure:?} at {step:?}"),
        }
    }
}

impl Root {
    pub(crate) fn libraries(&self) -> PathBuf {
        self.0.join(LIBRARIES)
    }

    pub(crate) fn folder(&self, id: &[u8; 16]) -> PathBuf {
        self.libraries().join(library_folder_name(id))
    }

    pub(crate) fn pointer(&self) -> PathBuf {
        self.0.join(POINTER)
    }

    fn key_item(&self, id: &[u8; 16]) -> PathBuf {
        self.0
            .join(KEYCHAIN)
            .join(format!("database.{}", library_folder_name(id)))
    }

    /// Take the library lock, waiting as long as it takes.
    pub(crate) fn lock(&self) -> File {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.0.join(LOCK))
            .expect("open the lock file");
        file.lock().expect("take the library lock");
        file
    }

    /// Whether the lock is free now.
    pub(crate) fn lock_is_free(&self) -> bool {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.0.join(LOCK))
            .expect("open the lock file");
        file.try_lock().is_ok()
    }

    pub(crate) fn read_pointer(&self) -> crate::PointerRead {
        match fs::read(self.pointer()) {
            Ok(bytes) => read_pointer(Some(&bytes)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => read_pointer(None),
            Err(_) => read_pointer(Some(b"")),
        }
    }

    /// The facts of contracts/launch.md § Facts, in stages; no file is opened in
    /// the library's folder. Protection isn't modelled here: a folder is held.
    pub(crate) fn facts(&self) -> LaunchFacts {
        let pointer = self.read_pointer();
        let libraries_entries = match list(&self.libraries()) {
            Ok(Some(names)) => LibrariesEntries::Names(names),
            Ok(None) => LibrariesEntries::Names(Vec::new()),
            Err(_) => LibrariesEntries::Unreadable,
        };
        let (folder_entries, protection, key) = match pointer.library_id {
            Some(id) => {
                let folder = match list(&self.folder(&id)) {
                    Ok(Some(names)) => FolderEntries::Names(names),
                    Ok(None) => FolderEntries::Absent,
                    Err(_) => FolderEntries::Unreadable,
                };
                let protection = if folder == FolderEntries::Absent {
                    Protection::NoFolder
                } else {
                    Protection::Held
                };
                let key = match fs::read(self.key_item(&id)) {
                    Ok(bytes) if bytes.len() == crate::KEY_LENGTH => KeyFact::Found,
                    Ok(_) => KeyFact::WrongLength,
                    Err(error) if error.kind() == io::ErrorKind::NotFound => KeyFact::Missing,
                    Err(_) => KeyFact::Failed,
                };
                (folder, protection, key)
            }
            None => (
                FolderEntries::Absent,
                Protection::NoFolder,
                KeyFact::Missing,
            ),
        };
        LaunchFacts {
            pointer,
            libraries_entries,
            folder_entries,
            protection,
            key,
        }
    }

    /// The key items saved, by library folder name.
    pub(crate) fn key_items(&self) -> Vec<String> {
        list(&self.0.join(KEYCHAIN))
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    pub(crate) fn library_folders(&self) -> Vec<String> {
        list(&self.libraries()).ok().flatten().unwrap_or_default()
    }

    pub(crate) fn key(&self, id: &[u8; 16]) -> DatabaseKey {
        database_key(fs::read(self.key_item(id)).expect("read the key item")).expect("a key")
    }

    fn save_key(&self, id: &[u8; 16], key: &DatabaseKey) -> io::Result<()> {
        let path = self.key_item(id);
        fs::create_dir_all(path.parent().expect("a keychain folder"))?;
        // `replacing: false`: an existing item is never overwritten.
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        file.write_all(key.expose())?;
        file.sync_all()?;
        sync(path.parent().expect("a keychain folder"))
    }

    /// Write the pointer durably: beside, synced, renamed, folder synced.
    pub(crate) fn write_pointer(
        &self,
        id: &[u8; 16],
        state: PointerState,
        started_again: bool,
    ) -> io::Result<()> {
        let beside = self.0.join(format!("{POINTER}.new"));
        let mut file = File::create(&beside)?;
        file.write_all(&pointer_bytes(id, state, started_again))?;
        file.sync_all()?;
        fs::rename(&beside, self.pointer())?;
        sync(&self.0)
    }

    /// One whole launch under the lock: facts, `plan_launch`, then its step.
    pub(crate) fn launch(&self) -> Launched {
        let _lock = self.lock();
        let step = plan_launch(&self.facts());
        match step.kind {
            StepKind::Refuse | StepKind::WaitForUnlock => Launched::Refused(step),
            StepKind::Open => {
                let id = step.library_id.expect("an id to open");
                let opened = EncryptedStore::open(&self.folder(&id), &self.key(&id));
                match opened {
                    Ok(store) => {
                        if step.mark_created {
                            self.write_pointer(&id, PointerState::Created, step.started_again)
                                .expect("mark the pointer created");
                        }
                        Launched::Opened(store, step)
                    }
                    Err(failure) => Launched::Failed(failure, step),
                }
            }
            StepKind::CreateFirst | StepKind::StartAgain | StepKind::ContinueCreating => {
                match self.create(&step) {
                    Ok(store) => Launched::Opened(store, step),
                    Err(failure) => Launched::Failed(failure, step),
                }
            }
        }
    }

    /// Create steps 1 to 6 of contracts/launch.md § Steps.
    fn create(&self, step: &LaunchStep) -> Result<EncryptedStore, OpenFailure> {
        let failed = |_| OpenFailure::creation_failed(Refusal::Failed);
        let id = match step.kind {
            StepKind::ContinueCreating => step.library_id.expect("the pointer's id"),
            _ => {
                if step.remove_empty_folder
                    && let Some(old) = self.read_pointer().library_id
                {
                    fs::remove_dir(self.folder(&old)).map_err(failed)?;
                }
                point("kora.before-pointer");
                let id = new_library_id().map_err(OpenFailure::creation_failed)?;
                self.write_pointer(&id, PointerState::Creating, step.started_again)
                    .map_err(failed)?;
                id
            }
        };
        point("kora.pointer-creating");
        fs::create_dir_all(self.folder(&id)).map_err(failed)?;
        sync(&self.libraries()).map_err(failed)?;
        point("kora.folder-made");
        let key = if step.kind == StepKind::ContinueCreating && !step.make_key {
            self.key(&id)
        } else {
            let key = new_database_key().map_err(OpenFailure::creation_failed)?;
            self.save_key(&id, &key).map_err(|error| {
                OpenFailure::creation_failed(if error.kind() == io::ErrorKind::AlreadyExists {
                    Refusal::KeyExists
                } else {
                    Refusal::KeyNotSaved
                })
            })?;
            point("kora.key-saved");
            key
        };
        let store = EncryptedStore::create(&self.folder(&id), &key)?;
        self.write_pointer(&id, PointerState::Created, step.started_again)
            .map_err(failed)?;
        point("kora.pointer-created");
        Ok(store)
    }

    /// The one library's id, from a readable pointer.
    pub(crate) fn id(&self) -> [u8; 16] {
        let pointer = self.read_pointer();
        assert!(
            matches!(pointer.kind, PointerKind::Creating | PointerKind::Created),
            "{pointer:?}"
        );
        pointer.library_id.expect("an id")
    }
}

/// Names in `folder`, or `None` when it is missing.
fn list(folder: &Path) -> io::Result<Option<Vec<String>>> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    let mut names = Vec::new();
    for entry in entries {
        names.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    Ok(Some(names))
}

fn sync(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}
