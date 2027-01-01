//! Table A of contracts/launch.md, row by row (FR-004, FR-009, FR-010):
//! `plan_launch` over made-up facts. It is pure, so no row writes anything; the
//! folder's names come only from kafkade-store's `LibraryPaths` and its
//! leftover prefixes, never spelled here (research R50).

use std::path::Path;

use kafkade_store::{CREATING, LibraryPaths, WRITING_KEY_CHECK};
use kora_store::{
    DATABASE, FolderEntries, KeyFact, LaunchFacts, LaunchStep, LibrariesEntries, PointerKind,
    PointerRead, Protection, Refusal, StepKind, library_folder_name, plan_launch,
};

const ID: [u8; 16] = [0x42; 16];

fn paths() -> LibraryPaths {
    LibraryPaths::new(Path::new(DATABASE)).unwrap()
}

fn name(path: &Path) -> String {
    path.file_name().unwrap().to_str().unwrap().to_owned()
}

fn database() -> String {
    name(paths().database())
}
fn journal() -> String {
    name(paths().journal())
}
fn log() -> String {
    name(paths().log())
}
fn log_index() -> String {
    name(paths().log_index())
}
fn key_check() -> String {
    name(paths().key_check())
}
fn creating_leftover() -> String {
    format!("{}{CREATING}0123456789abcdef", database())
}
fn creating_journal_leftover() -> String {
    format!(
        "{}{CREATING}0123456789abcdef{}",
        database(),
        &journal()[database().len()..]
    )
}
fn key_check_leftover() -> String {
    format!("{}{WRITING_KEY_CHECK}fedcba9876543210", database())
}

fn pointer(kind: PointerKind) -> PointerRead {
    PointerRead {
        kind,
        library_id: matches!(kind, PointerKind::Creating | PointerKind::Created).then_some(ID),
        started_again: false,
    }
}

fn own_folder() -> LibrariesEntries {
    LibrariesEntries::Names(vec![library_folder_name(&ID)])
}

fn folder(names: &[String]) -> FolderEntries {
    FolderEntries::Names(names.to_vec())
}

fn library() -> FolderEntries {
    folder(&[database(), key_check()])
}

fn facts(
    kind: PointerKind,
    libraries: LibrariesEntries,
    folder: FolderEntries,
    protection: Protection,
    key: KeyFact,
) -> LaunchFacts {
    LaunchFacts {
        pointer: pointer(kind),
        libraries_entries: libraries,
        folder_entries: folder,
        protection,
        key,
    }
}

fn refused(facts: &LaunchFacts) -> Refusal {
    let step = plan_launch(facts);
    assert_eq!(step.kind, StepKind::Refuse, "{facts:?}");
    assert_eq!(step.library_id, None);
    step.refusal.expect("a refusal names its category")
}

fn step(kind: StepKind) -> LaunchStep {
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

use KeyFact::{Failed, Found, Missing, NotAvailableNow, WrongLength};
use PointerKind::{Created, Creating};
use Protection::{Held, NoFolder, NotHeld, Unreadable};

fn empty() -> LibrariesEntries {
    LibrariesEntries::Names(Vec::new())
}

#[test]
fn creating_and_opening_rows() {
    // A4: nothing anywhere.
    let none = |libraries| {
        facts(
            PointerKind::None,
            libraries,
            FolderEntries::Absent,
            NoFolder,
            Missing,
        )
    };
    assert_eq!(plan_launch(&none(empty())), step(StepKind::CreateFirst));
    // A11: a created library with its key.
    let open = plan_launch(&facts(Created, own_folder(), library(), Held, Found));
    assert_eq!(
        open,
        LaunchStep {
            library_id: Some(ID),
            ..step(StepKind::Open)
        }
    );
    // A11 with the store's leftovers and a journal beside the library.
    let busy_folder = folder(&[database(), journal(), key_check(), key_check_leftover()]);
    assert_eq!(
        plan_launch(&facts(Created, own_folder(), busy_folder, Held, Found)),
        open
    );
    // A15: neither the library nor its key: start again, with the notice.
    for library_folder in [FolderEntries::Absent, folder(&[])] {
        let present = library_folder != FolderEntries::Absent;
        let libraries = if present { own_folder() } else { empty() };
        assert_eq!(
            plan_launch(&facts(
                Created,
                libraries,
                library_folder,
                NoFolder,
                Missing
            )),
            LaunchStep {
                remove_empty_folder: present,
                started_again: true,
                ..step(StepKind::StartAgain)
            }
        );
    }
    // A16: a creation that put the library in place: open, then mark created.
    assert_eq!(
        plan_launch(&facts(Creating, own_folder(), library(), Held, Found)),
        LaunchStep {
            library_id: Some(ID),
            mark_created: true,
            ..step(StepKind::Open)
        }
    );
    // A18: this device's unfinished creation, with the key it saved: reuse it.
    for names in [
        vec![],
        vec![creating_leftover(), creating_journal_leftover()],
    ] {
        assert_eq!(
            plan_launch(&facts(
                Creating,
                own_folder(),
                folder(&names),
                NoFolder,
                Found
            )),
            LaunchStep {
                library_id: Some(ID),
                ..step(StepKind::ContinueCreating)
            }
        );
        // A19: the same before a key was saved: make one.
        assert_eq!(
            plan_launch(&facts(
                Creating,
                own_folder(),
                folder(&names),
                NoFolder,
                Missing
            )),
            LaunchStep {
                library_id: Some(ID),
                make_key: true,
                ..step(StepKind::ContinueCreating)
            }
        );
    }
    // A21: a creating pointer with no folder and no key: start again, keeping
    // any notice.
    for notice in [false, true] {
        let mut restored = facts(Creating, empty(), FolderEntries::Absent, NoFolder, Missing);
        restored.pointer.started_again = notice;
        assert_eq!(
            plan_launch(&restored),
            LaunchStep {
                started_again: notice,
                ..step(StepKind::StartAgain)
            }
        );
    }
}

#[test]
fn a_kept_notice_survives_every_step() {
    let mut open = facts(Created, own_folder(), library(), Held, Found);
    open.pointer.started_again = true;
    assert!(plan_launch(&open).started_again);
    let mut resume = facts(Creating, own_folder(), folder(&[]), NoFolder, Found);
    resume.pointer.started_again = true;
    assert!(plan_launch(&resume).started_again);
}

#[test]
fn plan_launch_is_deterministic() {
    let all = [
        facts(
            PointerKind::None,
            empty(),
            FolderEntries::Absent,
            NoFolder,
            Missing,
        ),
        facts(Created, own_folder(), library(), Held, Found),
        facts(Creating, own_folder(), folder(&[]), NoFolder, Missing),
        facts(
            Created,
            own_folder(),
            FolderEntries::Absent,
            NoFolder,
            Missing,
        ),
        facts(Created, own_folder(), library(), NotHeld, Found),
    ];
    for facts in &all {
        let first = plan_launch(facts);
        for _ in 0..3 {
            assert_eq!(plan_launch(facts), first);
        }
        // It makes nothing: a new library's id and key are Swift's to ask for.
        if matches!(first.kind, StepKind::CreateFirst | StepKind::StartAgain) {
            assert_eq!(first.library_id, None);
        }
        assert!(!first.make_key || first.kind == StepKind::ContinueCreating);
    }
}

#[test]
fn refusal_rows() {
    let any_folder = || library();
    // A1, A2: the pointer decides alone.
    for libraries in [empty(), LibrariesEntries::Unreadable] {
        let mut unreadable = facts(Created, libraries.clone(), any_folder(), Held, Found);
        unreadable.pointer = PointerRead {
            kind: PointerKind::Unreadable,
            library_id: None,
            started_again: false,
        };
        assert_eq!(refused(&unreadable), Refusal::PointerUnreadable);
        let mut newer = unreadable.clone();
        newer.pointer.kind = PointerKind::Newer;
        assert_eq!(refused(&newer), Refusal::NewerKora);
    }
    // A3: libraries/ unreadable, whatever the pointer.
    for kind in [PointerKind::None, Created, Creating] {
        let facts = facts(
            kind,
            LibrariesEntries::Unreadable,
            any_folder(),
            Held,
            Found,
        );
        assert_eq!(refused(&facts), Refusal::Failed);
    }
    // A5: library files without a pointer.
    let orphan = LibrariesEntries::Names(vec![library_folder_name(&ID)]);
    assert_eq!(
        refused(&facts(
            PointerKind::None,
            orphan,
            FolderEntries::Absent,
            NoFolder,
            Missing
        )),
        Refusal::LibraryWithoutPointer
    );
    // A6: anything else in libraries/.
    for extra in [
        vec![library_folder_name(&[7; 16])],
        vec![library_folder_name(&ID), ".DS_Store".into()],
    ] {
        for kind in [Created, Creating] {
            let facts = facts(
                kind,
                LibrariesEntries::Names(extra.clone()),
                any_folder(),
                Held,
                Found,
            );
            assert_eq!(refused(&facts), Refusal::UnexpectedFiles);
        }
    }
    // A7: the folder unreadable, or with a name neither kora nor the store makes.
    for bad in [
        FolderEntries::Unreadable,
        folder(&[database(), "notes.txt".into()]),
        folder(&["kora-creating".into()]),
        folder(&[format!("{}{CREATING}0123", database())]),
        folder(&[format!("{}{CREATING}0123456789ABCDEF", database())]),
    ] {
        for kind in [Created, Creating] {
            assert_eq!(
                refused(&facts(kind, own_folder(), bad.clone(), Held, Found)),
                Refusal::UnexpectedFiles
            );
        }
    }
    // A8: library files whose protection doesn't read back.
    for protection in [NotHeld, Unreadable] {
        for kind in [Created, Creating] {
            assert_eq!(
                refused(&facts(kind, own_folder(), library(), protection, Found)),
                Refusal::NotProtected
            );
        }
    }
    // A9: the key isn't available yet: wait, never refuse.
    for kind in [Created, Creating] {
        for folder in [library(), FolderEntries::Absent, folder(&[])] {
            let waits = plan_launch(&facts(kind, own_folder(), folder, Held, NotAvailableNow));
            assert_eq!(waits, step(StepKind::WaitForUnlock));
        }
    }
    // A10: a key item that can't be read.
    for key in [WrongLength, Failed] {
        for kind in [Created, Creating] {
            assert_eq!(
                refused(&facts(kind, own_folder(), library(), Held, key)),
                Refusal::KeyUnreadable
            );
        }
    }
    // A12, A17: the library without its key.
    for kind in [Created, Creating] {
        assert_eq!(
            refused(&facts(kind, own_folder(), library(), Held, Missing)),
            Refusal::KeyMissing
        );
    }
    // A14: a created pointer and its key, but no library.
    for folder in [FolderEntries::Absent, folder(&[])] {
        assert_eq!(
            refused(&facts(Created, own_folder(), folder, NoFolder, Found)),
            Refusal::LibraryMissing
        );
    }
    // A20: a creating pointer and its key, but no folder: restored from a backup.
    assert_eq!(
        refused(&facts(
            Creating,
            empty(),
            FolderEntries::Absent,
            NoFolder,
            Found
        )),
        Refusal::LibraryMissing
    );
    // A22: combinations no row lists.
    assert_eq!(
        refused(&facts(Created, own_folder(), library(), NoFolder, Found)),
        Refusal::Failed
    );
    let mut idless = facts(Created, own_folder(), library(), Held, Found);
    idless.pointer.library_id = None;
    assert_eq!(refused(&idless), Refusal::Failed);
}

#[test]
fn fail_closed() {
    // A missing pointer beside a surviving library folder.
    let survivor = LibrariesEntries::Names(vec![library_folder_name(&ID)]);
    assert_eq!(
        refused(&facts(
            PointerKind::None,
            survivor,
            FolderEntries::Absent,
            NoFolder,
            Missing
        )),
        Refusal::LibraryWithoutPointer
    );
    // Library files without a database are a library's files: opened, and
    // table B refuses them as LibraryMissing (B5).
    for names in [vec![journal()], vec![key_check()], vec![log(), log_index()]] {
        let step = plan_launch(&facts(Created, own_folder(), folder(&names), Held, Found));
        assert_eq!(step.kind, StepKind::Open, "{names:?}");
    }
    // Other names, alone or beside a library.
    for names in [
        vec!["library.db.bak".to_string()],
        vec![database(), "Icon\r".into()],
    ] {
        assert_eq!(
            refused(&facts(Created, own_folder(), folder(&names), Held, Found)),
            Refusal::UnexpectedFiles
        );
    }
}

#[test]
fn restored_creating() {
    // A creating pointer whose folder never came back from the backup.
    assert_eq!(
        refused(&facts(
            Creating,
            empty(),
            FolderEntries::Absent,
            NoFolder,
            Found
        )),
        Refusal::LibraryMissing
    );
    assert_eq!(
        plan_launch(&facts(
            Creating,
            empty(),
            FolderEntries::Absent,
            NoFolder,
            Missing
        ))
        .kind,
        StepKind::StartAgain
    );
}

#[test]
fn leftovers_never_decide() {
    let leftovers = vec![
        creating_leftover(),
        creating_journal_leftover(),
        key_check_leftover(),
    ];
    let mut beside = leftovers.clone();
    beside.extend([database(), key_check()]);
    // Beside a library: it opens.
    assert_eq!(
        plan_launch(&facts(Created, own_folder(), folder(&beside), Held, Found)).kind,
        StepKind::Open
    );
    // Alone behind created: never start again over them (A13), key or not.
    for key in [Found, Missing] {
        for protection in [Held, NotHeld, Unreadable, NoFolder] {
            assert_eq!(
                refused(&facts(
                    Created,
                    own_folder(),
                    folder(&leftovers),
                    protection,
                    key
                )),
                Refusal::LibraryMissing
            );
        }
    }
    // Alone behind creating: continue with the saved key (A18) or a new one (A19).
    let resume = plan_launch(&facts(
        Creating,
        own_folder(),
        folder(&leftovers),
        NoFolder,
        Found,
    ));
    assert_eq!(
        (resume.kind, resume.make_key),
        (StepKind::ContinueCreating, false)
    );
    let fresh = plan_launch(&facts(
        Creating,
        own_folder(),
        folder(&leftovers),
        NoFolder,
        Missing,
    ));
    assert_eq!(
        (fresh.kind, fresh.make_key),
        (StepKind::ContinueCreating, true)
    );
}

#[test]
fn newer_library_is_refused() {
    let mut newer = facts(Created, own_folder(), library(), Held, Found);
    newer.pointer = PointerRead {
        kind: PointerKind::Newer,
        library_id: None,
        started_again: false,
    };
    assert_eq!(refused(&newer), Refusal::NewerKora);
}

/// Spec 008 FR-008: the lease's file, beside a library or alone, never
/// decides anything (vault format L35), while a look-alike name is still
/// unexpected (A7).
#[test]
fn the_lease_file_never_decides() {
    let lease = name(paths().lease());
    let leftovers = vec![creating_leftover(), key_check_leftover()];
    let library = vec![database(), key_check()];
    for names in [Vec::new(), leftovers, library] {
        let mut with_lease = names.clone();
        with_lease.push(lease.clone());
        for kind in [Created, Creating] {
            for protection in [Held, NotHeld, Unreadable, NoFolder] {
                for key in [Found, Missing, NotAvailableNow, WrongLength, Failed] {
                    assert_eq!(
                        plan_launch(&facts(
                            kind,
                            own_folder(),
                            folder(&with_lease),
                            protection,
                            key
                        )),
                        plan_launch(&facts(kind, own_folder(), folder(&names), protection, key)),
                        "{kind:?} {protection:?} {key:?} {names:?}"
                    );
                }
            }
        }
    }
    let look_alike = vec![database(), key_check(), format!("{lease}.x")];
    assert_eq!(
        refused(&facts(
            Created,
            own_folder(),
            folder(&look_alike),
            Held,
            Found
        )),
        Refusal::UnexpectedFiles
    );
}
