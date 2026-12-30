# Contract: launch decisions

What kora does at each launch to find, create or open its one library
([research R6](../research.md#r6-finding-the-library-at-launch-and-when-to-create-one),
revised by [R13](../research.md#r13-fail-closed-discovery-and-serialized-creation-d1-d2-b2-b4),
[R17](../research.md#r17-one-interface-and-a-deterministic-planner-f5-f6-c4-c5-f12),
[R20](../research.md#r20-refusal-preflight-and-messages-f1-b3) and, in round 2,
[R21](../research.md#r21-classify-then-maintain-what-each-failure-may-change-round-2-items-1-and-2)
to [R24](../research.md#r24-owning-the-library-while-it-is-open-round-2-item-5)).
Rust decides every step with the pure `plan_launch`; Swift only takes the lock,
reads and writes the pointer, the folder and the Keychain. Names are those of
[library-boundary.md](library-boundary.md) and
[data-model.md](../data-model.md#values-that-cross-to-swift). Each row is a Rust
test, and each refusal row also a `KoraKit` test.

## The lock

Before reading anything, Swift takes the library lock (data-model.md
`Library lock`) and holds it for as long as this process has the library. It is
released when a refusal is shown, while waiting for unlock, when the library is
closed, or by the system when the process ends. A second process, such as a
second copy of kora on the Mac, waits up to 5 seconds and then shows `Busy`,
whether the first is idle or writing.

## Facts, in stages

1. Swift reads `kora/library-pointer`; Rust's `read_pointer` gives a
   `PointerRead` (`none`, `unreadable`, `newer`, `creating(id)`, `created(id)`).
2. Swift lists `libraries/` and, for a pointer with an id, the library's folder;
   runs `FolderProtection.check` on that folder (read-only); and reads the key
   item for that id. Nothing is written in this stage.
3. Rust's `plan_launch(LaunchFacts)` returns a `LaunchStep`.

A fact that can't be read is `unreadable`, never "absent". Rust classifies the
folder's names by data-model.md `Library folder.entries`: library files,
key-check leftover, scratch, creation marker, WAL evidence, unknown.

## Decisions

Checked in order; the first matching row decides. "Any" means any value; a
combination no row lists is refused as `Failed`. "No database" means no
`library.db`.

| # | Pointer | `libraries/` | Library folder | Protection | Key item | Step |
| --- | --- | --- | --- | --- | --- | --- |
| 1 | unreadable | any | – | – | – | Refuse `PointerUnreadable` |
| 2 | newer | any | – | – | – | Refuse `NewerKora` |
| 3 | any | unreadable | any | any | any | Refuse `Failed` |
| 4 | none | missing or empty | – | – | – | **Create first** |
| 5 | none | has entries | – | – | – | Refuse `LibraryWithoutPointer` |
| 6 | id | has entries other than the id's folder | any | any | any | Refuse `UnexpectedFiles` |
| 7 | id | any | unreadable, unknown names, or WAL evidence | any | any | Refuse `UnexpectedFiles` |
| 8 | id | any | has library files | not held, unreadable | any | Refuse `NotProtected` |
| 9 | id | any | any | any | not available now | **Wait for unlock**, then decide again |
| 10 | id | any | any | any | wrong length, failed | Refuse `KeyUnreadable` |
| 11 | `created` | – | has a database | held | found | **Open**, `ordinary`; remove the marker if present |
| 12 | `created` | – | has a database | held | missing | Refuse `KeyMissing` |
| 13 | `created` | – | no database, but library files, a key-check leftover, scratch or the marker | any | any | Refuse `LibraryMissing` |
| 14 | `created` | – | absent or empty | – | found | Refuse `LibraryMissing` |
| 15 | `created` | – | absent or empty | – | missing | **Start again**, with the notice |
| 16 | `creating` | – | has a database and the marker | held | found | **Open**, `resume_creation`, `mark_created`; then remove the marker |
| 16a | `creating` | – | has a database, no marker | any | any | Refuse `UnexpectedFiles` |
| 17 | `creating` | – | has a database | held | missing | Refuse `KeyMissing` |
| 18 | `creating` | – | no database, but library files or a key-check leftover | any | any | Refuse `LibraryMissing` |
| 19 | `creating` | – | the marker, with nothing else or scratch only | – | found | **Continue creating** with this key item (Q1) |
| 20 | `creating` | – | the marker only | – | missing | **Continue creating**, `make_key` |
| 21 | `creating` | – | the marker and scratch | – | missing | Refuse `KeyMissing` |
| 22 | `creating` | – | scratch without the marker | any | any | Refuse `LibraryMissing` |
| 23 | `creating` | – | absent or empty (no marker) | – | found | Refuse `LibraryMissing` |
| 24 | `creating` | – | absent or empty (no marker) | – | missing | **Start again**, keeping any notice the pointer has |

"Protection –" means `no_folder` or not consulted: a folder with no library file
gets its protection from the create step. Row 4 is the only first creation. Rows
15 and 24 replace a pointer only when no library file and no key item exist: a
new or restored device, or a creation that stopped before it saved anything
(FR-004). Row 19 is FR-004's one exception, as clarified by Q1, narrowed by R22:
the same id, a `creating` pointer, the creation marker that only this device can
have written (the folder is excluded from backups), the key that creation saved,
and no database, journal or key check. A restored `creating` pointer has no
marker: row 23 or 24. No refusal row writes anything (FR-008, SC-003).

## Steps

**Create first** (row 4), **Start again** (rows 15, 24) and **Continue creating**
(rows 19, 20), all under the lock:

1. Rows 4, 15, 24: Rust's `new_library_id()`; rows 15 and 24 first remove the old
   id's empty folder. Swift writes the pointer as `creating(id)` (row 15 with
   `notice started-again`; row 24 keeping any notice it had), synced.
2. Swift creates the folder if missing, runs `FolderProtection.apply`, then
   `check` must be `held` (or `NotProtected`); then writes and syncs the creation
   marker if it is missing.
3. Rows 4, 15, 20, 24: Rust's `new_database_key()`; Swift saves it with
   `replacing: false`. `alreadyExists` is `KeyExists`; another failure is
   `KeyNotSaved`. A failed `new_library_id()` or `new_database_key()` is
   `NoRandomness`.
4. Rust's `Library.create(folder, key)`: kafkade-store's `create`, which first
   removes any `library.db.creating-*` scratch files and their journals
   (`create.rs:38`), then the migration set. So a key reused under row 19 has
   encrypted at most that discarded scratch database (R28). The library isn't
   handed to the app yet.
5. Swift makes the pointer durably `created(id)`, keeping any notice: write
   beside, sync, rename, sync the folder. A failure before the rename leaves the
   pointer `creating`: the library closes, `creation_failed`, and the next launch
   resumes by row 16. After the rename, a failed folder sync is retried; if it
   still fails, the library closes the same way, with the marker kept (R40).
6. Only now is the library handed to the app. Swift removes the creation marker;
   a failure here doesn't fail startup and is retried at the next launch (row 11),
   because a durable `created` pointer makes row 19 impossible.

A failure in any create step is `OpenFailure.phase` `creation_failed`, and may
leave that step's own side effects, including a database or key check published
just before an error, and the partial or complete removal of the leftovers that
step clears first ([refusals](refusals.md#when-creating-fails), R36); a stop
after any step is a later launch's row 11, 16, 19, 20 or 24 (the full sequence
is in [shared-checks](shared-checks.md#first-creation-stop-by-stop)), never a
second library: the pointer names one id from step 1 on, the lock keeps a second
process out, and kafkade-store puts the database in place in one step.

**Open** (rows 11, 16): Rust's `Library.open(folder, key, mode)`, `mode` being
`ordinary` (row 11) or `resume_creation` (row 16), in two phases
([R21](../research.md#r21-classify-then-maintain-what-each-failure-may-change-round-2-items-1-and-2),
round 4: [R34](../research.md#r34-a-matching-key-check-before-any-write-round-4-item-1),
[R35](../research.md#r35-resuming-a-creation-is-its-own-mode-round-4-item-2)):

*Classify (writes nothing):*

1. kafkade-store's `open` with `Repair::Refuse`.
2. `PRAGMA journal_mode`: anything but the rollback journal is `NotKoraLibrary`;
   the connection closes without a write.
3. `MigrationSet::progress`: `Ahead` is `NewerKora`; another set or an unmarked
   file with tables or a number is `NotKoraLibrary`; `Empty` is accepted only in
   `resume_creation`, and in `ordinary` is `IncompleteLibrary`.
4. The key check's state: `Unsupported` (a newer key check, L11) is
   `NewerKora`; nothing is written and the library isn't used.
5. If step 1 said `NeedsRepair`: `open` again with
   `Repair::AllowIfKeyCheckMatches` (L13 rollback, notice `journal_repaired`),
   then classify steps 2 to 4. A refusal now follows the rollback: the one
   exception to no-write refusals (P9). It covers `NewerKora`, `NotKoraLibrary`
   and, in `ordinary` mode, `IncompleteLibrary` (a blank library whose first
   migration was interrupted), and the failure says so
   (`OpenFailure.rolled_back`, R42). In `resume_creation` the same blank library
   is accepted after the rollback and its creation resumes.

*Maintain (the library is accepted; may write):*

1. A matching key check, before any other write: `Matches` continues;
   `NeedsRepair` runs `repair_key_check`. `Ok(())` sets the notice
   `key_check_repaired`; `KeyCheckFine` (the reread key check already matches)
   continues without a notice; `KeyCheckNewer` (the reread key check is a newer
   version) closes the library as `NewerKora`; any other error closes it with its
   category. Each closing is `maintenance_failed`, before any migration or
   listener write (R41).
2. The connection's settings (foreign keys on, a 3-second busy timeout), the
   migration, and the folded-title fill; listener writes come only after.
3. `FolderProtection.check`; only if not `held`, `apply` and `check` again; still
   not `held` closes the library with `NotProtected`.
4. Row 16: Swift makes the pointer durably `created(id)` as create step 5 does;
   a failure closes the library as `maintenance_failed`, with the marker kept,
   and the next launch resumes by row 16 (R40).
5. Only now is the library handed to the app for listener writes. Rows 11 and
   16: Swift removes the creation marker if present; a failure doesn't fail
   startup and is retried at the next launch.

A failure in maintain steps 1 to 4 closes the library as `maintenance_failed`
with its category; a failure in classify is `refused`;
[refusals § After maintenance began](refusals.md#after-maintenance-began) lists
what may have changed.

**Retries**: Try again, and every launch, start from the lock and the facts
again; no step infers the disk's state from an earlier error (R36).

**Wait for unlock** (row 9): show the platform's message (iPhone "Unlock your
iPhone to open your library"; Mac "kora can't read its key yet. Try again after
you sign in."), release the lock, and decide again from the start when the
system reports protected data available, or on Try again.

## Busy

`Busy` (the lock not granted within 5 seconds, L15, or `SQLITE_BUSY` from the
runner) is retried once by `LibraryVault` after one second before it is shown.
