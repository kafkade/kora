//! C1 and C2 (FR-011, FR-012, SC-004): a scripted session leaves nothing
//! readable in the library's folder, the pointer's folder or the process's
//! temporary folder, and no text kora-store produces holds the key, the id, a
//! path or any content (contracts/shared-checks.md § Made-up data; research R16).
//! The key is the only scan secret: the id is in the pointer and the folder's
//! name by design, so those are checked exactly instead.

use std::fs;
use std::path::Path;

use kafkade_testkit::interrupt::{Interruption, Stop};
use kafkade_testkit::secrecy;
use kafkade_testkit::this_test;
use kora_library::change::{Batch, Op};
use kora_library::model::{FailureReason, LastRefresh};
use kora_library::store::{LibraryStore, StoreError};

use crate::tests::paths;
use crate::tests::support::{
    KEY, LIBRARY_ID, MARKER, address, changes, episode, episode_id, key, other_key, private_show,
    seed_batch, show, show_id,
};
use crate::{
    EncryptedStore, FolderEntries, KeyFact, LaunchFacts, LibrariesEntries, OpenFailure, Phase,
    PointerState, Protection, Refusal, library_folder_name, plan_launch, pointer_bytes,
    read_pointer,
};

const POINTER: &str = "library-pointer";

fn folder(root: &Path) -> std::path::PathBuf {
    root.join("libraries")
        .join(library_folder_name(&LIBRARY_ID))
}

/// Create, add shows, refresh, every listener operation, an import-sized batch,
/// search, remove, close.
fn session(root: &Path) {
    fs::write(
        root.join(POINTER),
        pointer_bytes(&LIBRARY_ID, PointerState::Created, false),
    )
    .unwrap();
    fs::create_dir_all(folder(root)).unwrap();
    let store = EncryptedStore::create(&folder(root), &key()).unwrap();
    store.commit(seed_batch()).unwrap();
    let mut refreshed = private_show(1);
    refreshed.previous_addresses = vec![address(&format!(
        "https://listener:{MARKER}OLDSECRET@private.example.com/{MARKER}OLD/rss"
    ))];
    refreshed.last_refresh = LastRefresh::Failed(FailureReason::Unreachable);
    store
        .commit(Batch {
            write_shows: vec![refreshed],
            write_episodes: vec![episode(9, 1)],
            ..Batch::default()
        })
        .unwrap();
    let ops = vec![
        Op::Advance {
            episode: episode_id(2),
            position_ms: 400_000,
        },
        Op::Seek {
            episode: episode_id(3),
            position_ms: 10_000,
        },
        Op::MarkPlayed {
            episode: episode_id(3),
        },
        Op::MarkUnplayed {
            episode: episode_id(1),
        },
        Op::QueueInsert {
            episode: episode_id(4),
            index: "a".into(),
        },
        Op::QueueMove {
            episode: episode_id(4),
            index: "B".into(),
        },
        Op::QueueRemove {
            episode: episode_id(1),
        },
    ];
    store
        .commit(Batch {
            changes: changes(6, ops),
            ..Batch::default()
        })
        .unwrap();
    let imported: Vec<u8> = (10..210).map(|n| n as u8).collect();
    store
        .commit(Batch {
            changes: changes(
                13,
                imported
                    .iter()
                    .map(|n| Op::Subscribe { show: show_id(*n) })
                    .collect(),
            ),
            write_shows: imported.iter().map(|n| show(*n)).collect(),
            write_episodes: imported.iter().map(|n| episode(*n, *n)).collect(),
            ..Batch::default()
        })
        .unwrap();
    assert!(
        !store
            .search(&MARKER.to_lowercase(), 50)
            .unwrap()
            .shows
            .is_empty()
    );
    store
        .commit(Batch {
            changes: changes(213, vec![Op::Unsubscribe { show: show_id(2) }]),
            delete_shows: vec![show_id(2)],
            delete_episodes: vec![episode_id(4)],
            ..Batch::default()
        })
        .unwrap();
}

/// The pointer is exactly its format, and every name is one the protocol makes.
fn names_are_exact(root: &Path) -> Result<(), &'static str> {
    let mut names: Vec<String> = fs::read_dir(root)
        .map_err(|_| "unreadable")?
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    if names != ["libraries", POINTER, "tmp"] {
        return Err("unexpected-names");
    }
    if fs::read(root.join(POINTER)).map_err(|_| "no-pointer")?
        != pointer_bytes(&LIBRARY_ID, PointerState::Created, false)
    {
        return Err("pointer-not-exact");
    }
    let libraries: Vec<String> = fs::read_dir(root.join("libraries"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    if libraries != [library_folder_name(&LIBRARY_ID)] {
        return Err("unexpected-library-folders");
    }
    let files = paths(&folder(root));
    let mut inside: Vec<String> = fs::read_dir(folder(root))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    inside.sort();
    let expected: Vec<String> = [files.database(), files.key_check()]
        .iter()
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    if inside != expected {
        return Err("unexpected-library-files");
    }
    Ok(())
}

/// The session runs in a child process whose temporary folder is the run's
/// `tmp`; the run's folder is scanned whole, nothing excluded.
fn scripted_session(test: &str) {
    Interruption::new()
        .operation(session)
        .check(|root, _| names_are_exact(root))
        .marker(MARKER)
        .secret(&KEY)
        .try_run_stop(test, &Stop::Finished)
        .unwrap_or_else(|failure| panic!("{failure}"));
}

#[test]
fn c1_scripted_session_leaves_nothing_readable() {
    scripted_session(&this_test!());
}

const ALL: [Refusal; 23] = [
    Refusal::UnsafeDatabaseCode,
    Refusal::LibraryMissing,
    Refusal::NotEncrypted,
    Refusal::WrongKey,
    Refusal::Damaged,
    Refusal::WrongKeyOrDamaged,
    Refusal::NeedsRepair,
    Refusal::Busy,
    Refusal::AlreadyExists,
    Refusal::CantWrite,
    Refusal::Failed,
    Refusal::PointerUnreadable,
    Refusal::NewerKora,
    Refusal::LibraryWithoutPointer,
    Refusal::UnexpectedFiles,
    Refusal::NotProtected,
    Refusal::KeyUnreadable,
    Refusal::KeyMissing,
    Refusal::NotKoraLibrary,
    Refusal::KeyExists,
    Refusal::KeyNotSaved,
    Refusal::NoRandomness,
    Refusal::NoAccessGroup,
];

#[test]
fn c2_no_key_in_files_or_text() {
    scripted_session(&this_test!());

    // Every text kora-store produces, from real calls on a made-up library.
    let root = crate::tests::support::TempFolder::new();
    session(root.path());
    let library = folder(root.path());
    let mut texts: Vec<String> = Vec::new();
    for refusal in ALL {
        texts.push(format!("{refusal:?}"));
        texts.push(refusal.to_string());
        for phase in [
            Phase::Refused,
            Phase::CreationFailed,
            Phase::MaintenanceFailed,
        ] {
            let failure = OpenFailure {
                phase,
                category: refusal,
                rolled_back: true,
            };
            texts.push(format!("{failure:?}"));
            texts.push(failure.to_string());
        }
    }
    for error in [StoreError::Rejected, StoreError::Unavailable] {
        texts.push(format!("{error:?}"));
    }
    let wrong = EncryptedStore::open(&library, &other_key()).unwrap_err();
    texts.push(format!("{wrong:?}"));
    let again = EncryptedStore::create(&library, &key()).unwrap_err();
    texts.push(format!("{again:?}"));
    let store = EncryptedStore::open(&library, &key()).unwrap();
    texts.push(format!("{store:?}"));
    texts.push(format!("{:?}", store.notices()));
    let clash = Batch {
        write_shows: vec![{
            let mut clash = show(250);
            clash.address = private_show(1).address;
            clash
        }],
        ..Batch::default()
    };
    texts.push(format!("{:?}", store.commit(clash).unwrap_err()));
    texts.push(format!(
        "{:?}",
        store.show(show_id(1)).unwrap().unwrap().address
    ));
    let pointer = read_pointer(Some(&fs::read(root.path().join(POINTER)).unwrap()));
    texts.push(format!("{pointer:?}"));
    let facts = LaunchFacts {
        pointer,
        libraries_entries: LibrariesEntries::Names(vec![library_folder_name(&LIBRARY_ID)]),
        folder_entries: FolderEntries::Names(crate::tests::finished_library(&library)),
        protection: Protection::Held,
        key: KeyFact::Found,
    };
    texts.push(format!("{facts:?}"));
    texts.push(format!("{:?}", plan_launch(&facts)));
    texts.push(format!("{:?}", crate::database_key(KEY.to_vec()).unwrap()));
    texts.push(format!(
        "{:?}",
        crate::database_key(vec![7; 31]).unwrap_err()
    ));

    let path = library.to_string_lossy().into_owned();
    let sentinels = [
        format!("{MARKER}SHOWTITLE001"),
        format!("{MARKER}EPISODE001"),
        format!("{MARKER}CHAPTER001A"),
        format!("{MARKER}SECRET"),
        format!("{MARKER}PUBLISHER001"),
        format!("{MARKER}TOKEN001/rss"),
    ];
    let mut secrets: Vec<&[u8]> = vec![&KEY, &LIBRARY_ID, path.as_bytes()];
    secrets.extend(sentinels.iter().map(|sentinel| sentinel.as_bytes()));
    let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
    secrecy::check(&texts, &secrets).unwrap_or_else(|leak| panic!("{leak}"));
}
