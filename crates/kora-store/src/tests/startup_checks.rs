// Included into `shared_checks.rs`, so its tests are named
// `shared_checks::creation` and `shared_checks::opening`.

/// The first launch, simulated in Rust (`launcher::Root`) and stopped at each
/// boundary of contracts/shared-checks.md § First creation, in order; after
/// every stop the next launch takes the row's step and ends with one library
/// and one key item (Story 2 scenario 3; research R40, R47, R48).
mod creation {
    use super::*;

    use std::fs;

    use kafkade_testkit::interrupt::Stop;

    use crate::tests::launcher::Root;
    use crate::tests::{creating_leftovers, finished_library, paths};
    use crate::tests::support::TempFolder;
    use crate::{PointerKind, StepKind, library_folder_name};

    /// The step the next launch must take after a stop at `stop`, and whether it
    /// keeps the key item already saved.
    fn next(stop: &Stop) -> Option<(StepKind, bool, bool)> {
        let label = match stop {
            Stop::Point(label) => label.as_str(),
            Stop::Finished => return Some((StepKind::Open, false, true)),
            Stop::Tick(_) => return None,
        };
        // (step, mark_created, same key item as before the launch)
        Some(match label {
            "kora.before-pointer#1" => (StepKind::CreateFirst, false, false),
            "kora.pointer-creating#1" => (StepKind::StartAgain, false, false),
            "kora.folder-made#1" => (StepKind::ContinueCreating, false, false),
            "kora.key-saved#1" | "kora.before-create#1" => {
                (StepKind::ContinueCreating, false, true)
            }
            "kora.after-create#1" => (StepKind::Open, true, true),
            "kora.pointer-created#1" => (StepKind::Open, false, true),
            _ => return None,
        })
    }

    fn one_library_and_one_key(root: &Root) -> Result<[u8; 16], &'static str> {
        let pointer = root.read_pointer();
        if pointer.kind != PointerKind::Created {
            return Err("pointer-not-created");
        }
        let id = pointer.library_id.ok_or("no-id")?;
        if root.library_folders() != vec![library_folder_name(&id)] {
            return Err("not-one-library");
        }
        if root.key_items() != vec![format!("database.{}", library_folder_name(&id))] {
            return Err("not-one-key-item");
        }
        Ok(id)
    }

    #[test]
    fn first_launch_stop_by_stop() {
        let test = this_test!();
        let summary = Interruption::new()
            .operation(|dir| {
                Root(dir.to_path_buf()).launch().store();
            })
            .check(|dir, stop| {
                let root = Root(dir.to_path_buf());
                let (kind, mark_created, same_key) = next(stop).ok_or("unexpected-stop")?;
                let before = root.read_pointer().library_id.map(|id| {
                    fs::read(root.0.join("keychain").join(format!(
                        "database.{}",
                        library_folder_name(&id)
                    )))
                    .ok()
                });
                let launched = root.launch();
                let step = launched.step();
                if (step.kind, step.mark_created) != (kind, mark_created) {
                    return Err("wrong-next-step");
                }
                let crate::tests::launcher::Launched::Opened(store, _) = launched else {
                    return Err("didnt-open");
                };
                drop(store);
                let id = one_library_and_one_key(&root)?;
                if same_key {
                    let now = fs::read(root.0.join("keychain").join(format!(
                        "database.{}",
                        library_folder_name(&id)
                    )))
                    .ok();
                    if before != Some(now) {
                        return Err("key-item-changed");
                    }
                }
                Ok(())
            })
            .marker(MARKER)
            .may_be_empty()
            .expect_points(&[
                "kora.before-pointer",
                "kora.pointer-creating",
                "kora.folder-made",
                "kora.key-saved",
                "kora.before-create",
                "kora.after-create",
                "kora.pointer-created",
            ])
            .run(&test);
        report(&test, summary);
    }

    /// A stop inside `create` before the library appears leaves only the store's
    /// own leftovers, made and migrated with the saved key (L23). They never
    /// block reusing that key, and the next `create` removes them.
    #[test]
    fn leftover_does_not_block_key_reuse() {
        let folder = TempFolder::new();
        let root = Root(folder.path().to_path_buf());
        // The first launch stopped just after the key was saved.
        let id = [0x5e; 16];
        root.write_pointer(&id, crate::PointerState::Creating, false).unwrap();
        fs::create_dir_all(root.folder(&id)).unwrap();
        let key = crate::new_database_key().unwrap();
        fs::create_dir_all(root.0.join("keychain")).unwrap();
        fs::write(
            root.0.join("keychain").join(format!("database.{}", library_folder_name(&id))),
            key.expose(),
        )
        .unwrap();
        // The store's own leftover: a library the store made and migrated with
        // the same key, put where an interrupted `create` leaves one.
        let elsewhere = TempFolder::new();
        drop(EncryptedStore::create(elsewhere.path(), &key).unwrap());
        let (leftover, journal) = creating_leftovers(&root.folder(&id), "00112233aabbccdd");
        fs::copy(
            paths(elsewhere.path()).database(),
            root.folder(&id).join(leftover),
        )
        .unwrap();
        fs::write(root.folder(&id).join(journal), b"journal").unwrap();

        let launched = root.launch();
        let step = launched.step();
        assert_eq!((step.kind, step.make_key), (StepKind::ContinueCreating, false));
        drop(launched.store());
        assert_eq!(one_library_and_one_key(&root), Ok(id));
        let names = crate::tests::support::names_but_lease(&root.folder(&id));
        assert_eq!(names, finished_library(&root.folder(&id)));
        assert_eq!(root.key(&id).expose(), key.expose(), "the same key");
    }

    /// `create` put the library in place, migrated, but stopped before its key
    /// check (L24): the next launch opens it, repairing the key check first,
    /// and marks the pointer created.
    #[test]
    fn library_without_its_key_check_is_opened() {
        let folder = TempFolder::new();
        let root = Root(folder.path().to_path_buf());
        let id = [0x6f; 16];
        root.write_pointer(&id, crate::PointerState::Creating, false).unwrap();
        fs::create_dir_all(root.folder(&id)).unwrap();
        let key = crate::new_database_key().unwrap();
        fs::create_dir_all(root.0.join("keychain")).unwrap();
        fs::write(
            root.0.join("keychain").join(format!("database.{}", library_folder_name(&id))),
            key.expose(),
        )
        .unwrap();
        drop(EncryptedStore::create(&root.folder(&id), &key).unwrap());
        fs::remove_file(paths(&root.folder(&id)).key_check()).unwrap();

        let launched = root.launch();
        let step = launched.step();
        assert_eq!((step.kind, step.mark_created), (StepKind::Open, true));
        let store = launched.store();
        assert!(store.notices().key_check_repaired);
        assert_eq!(one_library_and_one_key(&root), Ok(id));
    }

    /// Making the pointer `created` stopped before its rename leaves it
    /// `creating`: the next launch opens the library by A16 (R40). A stop after
    /// the rename, which a process stop can't undo, is A11.
    #[test]
    fn stops_while_marking_created() {
        let folder = TempFolder::new();
        let root = Root(folder.path().to_path_buf());
        drop(root.launch().store());
        let id = root.id();
        // Before the rename: the new pointer was only written beside.
        root.write_pointer(&id, crate::PointerState::Creating, false).unwrap();
        fs::write(
            root.0.join("library-pointer.new"),
            crate::pointer_bytes(&id, crate::PointerState::Created, false),
        )
        .unwrap();
        let launched = root.launch();
        assert_eq!(
            (launched.step().kind, launched.step().mark_created),
            (StepKind::Open, true)
        );
        drop(launched);
        // After the rename.
        let launched = root.launch();
        assert_eq!(
            (launched.step().kind, launched.step().mark_created),
            (StepKind::Open, false)
        );
        drop(launched);
        assert_eq!(one_library_and_one_key(&root), Ok(id));
    }

    /// An unmigrated database at the path, which kora's `create` never leaves, is
    /// refused (`NotKoraLibrary`) byte for byte.
    #[test]
    fn blank_database_is_not_a_kora_library() {
        let folder = TempFolder::new();
        crate::tests::blank_database(paths(folder.path()).database(), &crate::tests::support::KEY);
        crate::tests::write_key_check(folder.path(), &crate::tests::support::KEY);
        let before = crate::tests::support::files_but_lease(folder.path());
        let failure = EncryptedStore::open(folder.path(), &key()).unwrap_err();
        assert_eq!(failure, crate::OpenFailure::refused(crate::Refusal::NotKoraLibrary));
        assert_eq!(crate::tests::support::files_but_lease(folder.path()), before);
    }
}

/// Opening a library with a journal to repair, stopped at kora's points and
/// ticks: every run opens with the state before the interrupted write.
mod opening {
    use super::*;

    use crate::tests::interrupt_a_write;

    #[test]
    fn interrupted_write_is_rolled_back() {
        let test = this_test!();
        let summary = Interruption::new()
            .setup(|dir| {
                std::fs::create_dir(library(dir)).unwrap();
                let store = EncryptedStore::create(&library(dir), &key()).unwrap();
                store.commit(seed_batch()).unwrap();
                drop(store);
                interrupt_a_write(&library(dir), &KEY);
            })
            .operation(|dir| {
                let store = EncryptedStore::open(&library(dir), &key()).unwrap();
                assert!(store.notices().journal_repaired);
            })
            .check(|dir, _stop| {
                let Ok(store) = EncryptedStore::open(&library(dir), &key()) else {
                    return Err("refused");
                };
                let memory = MemoryStore::new();
                memory.commit(seed_batch()).unwrap();
                if contents(&store) == contents(&memory) {
                    Ok(())
                } else {
                    Err("not-the-state-before")
                }
            })
            .marker(MARKER)
            .secret(&KEY)
            .witness(crate::tests::witness())
            .expect_points(&["kora.before-open", "kora.after-open"])
            .run(&test);
        report(&test, summary);
    }
}
