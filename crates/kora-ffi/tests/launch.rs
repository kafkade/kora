//! The launch exports (spec 006 contracts/library-boundary.md): the pointer,
//! table A through the boundary, and new ids and keys.

use kora_ffi::KoraError;
use kora_ffi::launch::{
    FolderEntries, KeyFact, LaunchFacts, LibrariesEntries, PointerKind, PointerRead, PointerState,
    Protection, Refusal, StepKind, library_folder_name, new_database_key, new_library_id,
    plan_launch, pointer_bytes, read_pointer,
};

const ID: [u8; 16] = [0xa5; 16];

fn facts(pointer: PointerRead, libraries: Vec<String>, folder: FolderEntries) -> LaunchFacts {
    LaunchFacts {
        pointer,
        libraries_entries: LibrariesEntries::Names { names: libraries },
        folder_entries: folder,
        protection: Protection::Held,
        key: KeyFact::Found,
    }
}

fn created() -> PointerRead {
    read_pointer(Some(
        pointer_bytes(ID.to_vec(), PointerState::Created, false).expect("bytes"),
    ))
    .expect("read")
}

#[test]
fn pointer_round_trips() {
    for state in [PointerState::Creating, PointerState::Created] {
        for started_again in [false, true] {
            let bytes = pointer_bytes(ID.to_vec(), state, started_again).expect("bytes");
            let read = read_pointer(Some(bytes)).expect("read");
            assert_eq!(
                read.kind,
                match state {
                    PointerState::Creating => PointerKind::Creating,
                    PointerState::Created => PointerKind::Created,
                }
            );
            assert_eq!(read.library_id, Some(ID.to_vec()));
            assert_eq!(read.started_again, started_again);
        }
    }
}

#[test]
fn pointer_reads_none_unreadable_and_newer() {
    assert_eq!(read_pointer(None).expect("read").kind, PointerKind::None);
    let unreadable = read_pointer(Some(b"not a pointer\n".to_vec())).expect("read");
    assert_eq!(unreadable.kind, PointerKind::Unreadable);
    assert_eq!(unreadable.library_id, None);
    let newer = read_pointer(Some(b"kora-library-pointer 2\nanything\n".to_vec())).expect("read");
    assert_eq!(newer.kind, PointerKind::Newer);
}

#[test]
fn pointer_bytes_need_a_16_byte_id() {
    for id in [Vec::new(), vec![1; 15], vec![1; 17]] {
        assert_eq!(
            pointer_bytes(id.clone(), PointerState::Created, false),
            Err(KoraError::NotFound)
        );
        assert_eq!(library_folder_name(id), Err(KoraError::NotFound));
    }
}

#[test]
fn plan_launch_decides_through_the_boundary() {
    // A4: nothing yet.
    let first = plan_launch(facts(
        read_pointer(None).expect("read"),
        Vec::new(),
        FolderEntries::Absent,
    ))
    .expect("plan");
    assert_eq!(first.kind, StepKind::CreateFirst);
    assert_eq!(first.library_id, None);

    // A11: a created library with its files and key.
    let folder = library_folder_name(ID.to_vec()).expect("name");
    assert_eq!(folder, "a5".repeat(16));
    let open = plan_launch(facts(
        created(),
        vec![folder.clone()],
        FolderEntries::Names {
            names: vec!["library.db".to_string()],
        },
    ))
    .expect("plan");
    assert_eq!(open.kind, StepKind::Open);
    assert_eq!(open.library_id, Some(ID.to_vec()));
    assert!(!open.mark_created);

    // A12: the same without its key.
    let mut missing = facts(
        created(),
        vec![folder],
        FolderEntries::Names {
            names: vec!["library.db".to_string()],
        },
    );
    missing.key = KeyFact::Missing;
    let refused = plan_launch(missing.clone()).expect("plan");
    assert_eq!(refused.kind, StepKind::Refuse);
    assert_eq!(refused.refusal, Some(Refusal::KeyMissing));
    // Pure: the same facts give the same step.
    assert_eq!(plan_launch(missing).expect("plan"), refused);

    // A1.
    let unreadable = plan_launch(facts(
        read_pointer(Some(b"x".to_vec())).expect("read"),
        Vec::new(),
        FolderEntries::Absent,
    ))
    .expect("plan");
    assert_eq!(unreadable.refusal, Some(Refusal::PointerUnreadable));
}

#[test]
fn a_malformed_pointer_id_is_refused() {
    let pointer = PointerRead {
        kind: PointerKind::Created,
        library_id: Some(vec![1; 3]),
        started_again: false,
    };
    let step = plan_launch(facts(pointer, Vec::new(), FolderEntries::Absent)).expect("plan");
    assert_eq!(step.kind, StepKind::Refuse);
    assert_eq!(step.refusal, Some(Refusal::Failed));
}

#[test]
fn new_ids_and_keys_have_their_lengths() {
    let id = new_library_id().expect("id");
    assert_eq!(id.len(), 16);
    assert_ne!(id, new_library_id().expect("id"));
    let key = new_database_key().expect("key");
    assert_eq!(key.len(), 32);
    assert_ne!(key, new_database_key().expect("key"));
}
