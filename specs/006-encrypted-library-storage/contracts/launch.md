# Contract: launch decisions

What kora does at each launch to find, create or open its one library, on
kafkade-core v0.3.0. Rebuilt in plan Revision 2 (proposed 2026-12-29; not yet
accepted) on `kafkade_store::inspect` and the vault format's rule for reusing a
saved key ([research R45 to R53](../research.md#revision-2-proposed-2026-12-29-not-yet-accepted)).
Rust decides every step: the pure `plan_launch` decides from facts that need no
key (table A), and `Library.create` and `Library.open` decide from an inspection
of the library's path (table B). Swift only takes the lock, reads and writes the
pointer, the folder and the Keychain. Names are those of
[library-boundary.md](library-boundary.md) and
[data-model.md](../data-model.md#values-that-cross-to-swift). Each row is a Rust
test, and each refusal row also a `KoraKit` test.

> **Spec 008 (kafkade-core v0.4.0).** kora's lock below stays, and inside it
> `kora-store` now holds the library's lease: exclusive while it inspects,
> creates, rolls back, repairs and migrates, then shared while the library is
> open ([lease.md](../../008-kafkade-core-v0-4/contracts/lease.md)). The lease's
> empty file, `library.db.lease`, is neither a library file, a leftover nor an
> unexpected name in table A. Row B11 decides B12 to B16 from the header the
> rollback restored, in the same open, and keeps an accepted library open.
> Outcomes are unchanged
> ([what changes](../../008-kafkade-core-v0-4/contracts/spec-006-changes.md)).

## The lock

Before reading anything, Swift takes the library lock (data-model.md
`Library lock`) and holds it for as long as this process has the library. It is
released when a refusal is shown, while waiting for unlock, when the library is
closed, or by the system when the process ends. A second process, such as a
second copy of kora on the Mac, waits up to 5 seconds and then shows `Busy`,
whether the first is idle or writing.

The vault format makes serializing the launch the app's duty: inspecting and
opening rely on nothing else touching the library during the call, and an app
creates at one path one at a time. This lock is how kora does it. It is a
`flock` on a separate file, so it never depended on SQLite's own locks; those
still matter for L15 and L28, and kora never opens a library file outside SQLite
(R52).

## Facts, in stages

1. Swift reads `kora/library-pointer`; Rust's `read_pointer` gives a
   `PointerRead` (`none`, `unreadable`, `newer`, `creating(id)`, `created(id)`).
2. Swift lists the names in `libraries/` and, for a pointer with an id, the
   names in the library's folder (directory entries only; no file is opened);
   runs `FolderProtection.check` on that folder (read-only); and reads the key
   item for that id. Nothing is written in this stage, and no connection to the
   library is open.
3. Rust's `plan_launch(LaunchFacts)` returns a `LaunchStep`.

A fact that can't be read is `unreadable`, never "absent". Rust sorts the
folder's names with kafkade-store's `LibraryPaths` for `library.db`: a name is a
**library file** when it is the file name of `database()`, `journal()`, `log()`,
`log_index()` or `key_check()`; a **leftover** when `leftover(name)` is `Some`;
and **other** otherwise (data-model.md `Library folder.entries`). kora never
matches the store's names itself.

## Table A: what to do, before any key is used

Checked in order; the first matching row decides. "Any" means any value; a
combination no row lists is row A22. "Present" means the library's folder exists
and is readable; "empty" means it holds no name.

| # | Pointer | `libraries/` | Library folder | Protection | Key item | Step |
| --- | --- | --- | --- | --- | --- | --- |
| A1 | unreadable | any | – | – | – | Refuse `PointerUnreadable` |
| A2 | newer | any | – | – | – | Refuse `NewerKora` |
| A3 | any | unreadable | any | any | any | Refuse `Failed` |
| A4 | none | missing or empty | – | – | – | **Create first** |
| A5 | none | has entries | – | – | – | Refuse `LibraryWithoutPointer` |
| A6 | id | has entries other than the id's folder | any | any | any | Refuse `UnexpectedFiles` |
| A7 | id | any | unreadable, or has other names | any | any | Refuse `UnexpectedFiles` |
| A8 | id | any | has library files | not held, unreadable | any | Refuse `NotProtected` |
| A9 | id | any | any | any | not available now | **Wait for unlock**, then decide again |
| A10 | id | any | any | any | wrong length, failed | Refuse `KeyUnreadable` |
| A11 | `created` | – | has library files | held | found | **Open** (table B) |
| A12 | `created` | – | has library files | held | missing | Refuse `KeyMissing` |
| A13 | `created` | – | leftovers, no library file | any | any | Refuse `LibraryMissing` |
| A14 | `created` | – | absent or empty | – | found | Refuse `LibraryMissing` |
| A15 | `created` | – | absent or empty | – | missing | **Start again**, with the notice |
| A16 | `creating` | – | has library files | held | found | **Open** (table B), `mark_created` |
| A17 | `creating` | – | has library files | held | missing | Refuse `KeyMissing` |
| A18 | `creating` | – | present, no library file | – | found | **Continue creating** with this key item (FR-004, Q1) |
| A19 | `creating` | – | present, no library file | – | missing | **Continue creating**, `make_key` |
| A20 | `creating` | – | absent | – | found | Refuse `LibraryMissing` |
| A21 | `creating` | – | absent | – | missing | **Start again**, keeping any notice the pointer has |
| A22 | any other combination | | | | | Refuse `Failed` |

"Protection –" means `no_folder` or not consulted: a folder with no library file
gets its protection from create step 2. Row A4 is the only first creation. Rows
A15 and A21 replace a pointer only when no library file and no key item exist: a
new or restored device, or a creation that stopped before it saved a key
(FR-004). Leftovers never decide whether a library exists (vault format); they
matter only in row A13, where kora won't start again over a folder it would have
to empty.

Row A18 is FR-004's one exception, as clarified by Q1 and restated in Revision 2
(proposed spec change 6): kora's own record on this device says the first
creation is unfinished (a `creating` pointer for the same id, and that id's
library folder, which this device made before it saved the key and which device
backups exclude, Q9), and `Library.create` reuses the key only after its own
inspection finds none of the library's files. A pointer restored from a backup
has no folder: row A20 or A21. A `creating` pointer never has listener data behind
it, because the library reaches the app only after the pointer is durably
`created` (R40). No refusal row writes anything (FR-008, SC-003).

## Table B: what is at the path

`Library.create` and `Library.open` start with `kafkade_store::inspect` on
`folder/library.db` with the key, and reduce its `Inspection` to a decision.
Checked in order; the first matching row decides. B3 and B4 apply only to
`Library.create`, which always stops at one of them; B5 onwards only to
`Library.open`.

| # | Inspection | Decision |
| --- | --- | --- |
| B1 | `inspect` fails: `UnsafeEngine(…)`; `Busy`; anything else | Refuse `UnsafeDatabaseCode`; `Busy`; `Failed` |
| B2 | `present.log` or `present.log_index` | Refuse `NotKoraLibrary`: kora's libraries always use the rollback journal |
| B3 | `Library.create`: `present.any_library_file()` is `false` and `database` is `Absent` | **Create** (create steps 4 to 6) |
| B4 | `Library.create`: anything else | Refuse `AlreadyExists`; nothing is created |
| B5 | `database` `Absent`, with other library files | Refuse `LibraryMissing` (L4) |
| B6 | `NotAFile` | Refuse `UnexpectedFiles` |
| B7 | `NotEncrypted` | Refuse `NotEncrypted` (L5, L6) |
| B8 | `DoesntOpen(ProbablyWrongKey)`, `DoesntOpen(ProbablyDamaged)`, `DoesntOpen(WrongKeyOrDamaged)`; any other `DoesntOpen` | Refuse `WrongKey` (L7), `Damaged` (L8), `WrongKeyOrDamaged` (L9); `Failed` |
| B9 | `NeedsRepair(LogIndex)` | Refuse `NotKoraLibrary` |
| B10 | `NeedsRepair(RollbackJournal)`, key check not `Some(Matches)` | Refuse `NeedsRepair` (L12, L14) |
| B11 | `NeedsRepair(RollbackJournal)`, key check `Some(Matches)` | **Roll back**: `open` with `Repair::AllowIfKeyCheckMatches` (L13, notice `journal_repaired`), close, `inspect` again, and decide from B12 to B16 with `rolled_back` set. A second inspection that isn't `Readable` is `Failed` |
| B12 | `Readable`, `header.journal` `WriteAhead` | Refuse `NotKoraLibrary` |
| B13 | `Readable`, `header.standing(&SET)`: `Newer` | Refuse `NewerKora` |
| B14 | `Readable`, standing `NotStarted`, `AnotherSet`, `UnmarkedNotEmpty` or `UnmarkedNumbered`; a standing this build doesn't know | Refuse `NotKoraLibrary`; `Failed` |
| B15 | `Readable`, standing `Complete` or `PartWay`, key check `Some(Unsupported)` | Refuse `NewerKora` (L11; proposed spec change 7) |
| B16 | `Readable`, standing `Complete` or `PartWay`, key check `Some(Matches)`, `Some(NeedsRepair)` or `None` | **Accept**: open and maintain |

`NotStarted` is refused because kora's `create` never puts an unmigrated
database at the path: a library there has always reached kora's creation step
(L23, L24). A refusal in B12 to B16 after B11 is the rollback exception (FR-008,
proposed spec change 1): it follows SQLite's rollback, which loses no committed
data, and the failure carries `OpenFailure.rolled_back`. Every other table B
refusal writes nothing: `inspect` creates, changes and removes no file (L21,
L22).

## Steps

**Create first** (row A4), **Start again** (rows A15, A21) and **Continue creating**
(rows A18, A19), all under the lock:

1. Rows A4, A15, A21: Rust's `new_library_id()`; rows A15 and A21 first remove the
   old id's folder if it is empty. Swift writes the pointer as `creating(id)`
   (row A15 with `notice started-again`; row A21 keeping any notice it had),
   durably: write beside, sync, rename, sync the folder.
2. Swift creates `libraries/<id>/` if missing, runs `FolderProtection.apply`,
   then `check` must be `held` (or `NotProtected`); then syncs `libraries/`, so
   the folder is on disk before any key is saved (Q9).
3. Rows A4, A15, A19, A21: Rust's `new_database_key()`; Swift saves it with
   `replacing: false`. `alreadyExists` is `KeyExists`; another failure is
   `KeyNotSaved`. A failed `new_library_id()` or `new_database_key()` is
   `NoRandomness`. Row A18 skips this step and reads the saved key.
4. Rust's `Library.create(folder, key)`: table B, which must say B3; then
   kafkade-store's `create(path, key, app, provider, &SET, SET.last_step())`.
   It builds and migrates the database under a temporary name and puts it at
   the path only once migrated, then writes the key check; it removes its own
   earlier leftovers first. Its `CreateError`:
   - `NotCreated(_)` or `Migration(_)`: this call put nothing at the path.
     `creation_failed` with its category; the next launch inspects again and,
     finding no library file, reuses the key (row A18).
   - `PublishedWithoutKeyCheck(_)` or `Published(_)`: the library is at the path,
     migrated. The same call runs **Open** on it, table B included, which
     repairs the key check first; a failure there is `creation_failed`, and the
     next launch opens it (row A16).
   - Any variant this build doesn't know: `creation_failed`, `Failed`.
   The library isn't handed to the app yet.
5. Swift makes the pointer durably `created(id)`, keeping any notice. A failure
   before the rename leaves the pointer `creating`: the library closes,
   `creation_failed`, and the next launch opens it (row A16). After the rename, a
   failed folder sync is retried; if it still fails, the library closes the same
   way (R40).
6. Only now is the library handed to the app.

A failure in any create step is `OpenFailure.phase` `creation_failed`, and may
leave that step's own effects ([refusals](refusals.md#when-creating-fails)); a
stop after any step is a later launch's row A11, A16, A18, A19 or A21 (the sequence is
in [shared-checks](shared-checks.md#first-creation-stop-by-stop)), never a second
library: the pointer names one id from step 1 on, the lock keeps a second process
out, and kafkade-store puts the database in place, already migrated, in one step.

**Open** (rows A11, A16): Rust's `Library.open(folder, key)`.

*Classify (writes nothing, except B11's rollback):* table B. Only B16 goes on.

*Maintain (the library is accepted; may write):*

1. `open` with `Repair::Refuse`, or the connection B11 left if it is still
   open; any result other than `Opened` is `maintenance_failed`, `Failed`.
2. A matching key check, before any other write: `Matches` continues;
   `NeedsRepair` runs `repair_key_check`. `Ok(())` sets the notice
   `key_check_repaired`; `KeyCheckFine` continues without a notice;
   `KeyCheckNewer` closes the library as `NewerKora`; any other error closes it
   with its category. Each closing is `maintenance_failed`, before any migration
   or listener write (R34, R41).
3. The connection's settings (foreign keys on, a 3-second busy timeout), the
   migration of a `PartWay` library to the last step, and the folded-title fill;
   listener writes come only after.
4. Row A16: Swift makes the pointer durably `created(id)`, as create step 5
   does; a failure closes the library as `maintenance_failed`, and the next
   launch opens it again by row A16 (R40).
5. Only now is the library handed to the app.

Protection is read and applied only in the facts stage and create step 2, while
this process holds no connection to the library (R52): new files take the
folder's class on iOS, and backup exclusion is set on the folder. The next
launch reads both back (FR-013).

A failure in maintain steps 1 to 4 closes the library as `maintenance_failed`
with its category; a failure in classify is `refused`;
[refusals § After maintenance began](refusals.md#after-maintenance-began) lists
what may have changed.

**Retries**: Try again, and every launch, start from the lock and the facts
again; no step infers the disk's state from an earlier error. A `CreateError`
says what that call left, but only a fresh inspection says what is at the path
(vault format, R47).

**Wait for unlock** (row A9): show the platform's message (iPhone "Unlock your
iPhone to open your library"; Mac "kora can't read its key yet. Try again after
you sign in."), release the lock, and decide again from the start when the
system reports protected data available, or on Try again.

## Busy

`Busy` (the lock not granted within 5 seconds; `inspect` or `open` returning
`Busy`, L15; or `SQLITE_BUSY` from the runner) is retried once by
`LibraryVault` after one second before it is shown.

## From Revision 1's rows

| Revision 1 row | Revision 2 row | Why |
| --- | --- | --- |
| 1–6 | A1–A6 | Unchanged |
| 7 | A7; WAL files are library files now, refused by B2 as `NotKoraLibrary` | `LibraryPaths` names `-wal` and `-shm` as library files |
| 8–10 | A8–A10 | Unchanged |
| 11 | A11 | No marker to remove; classification by table B |
| 12 | A12 | Unchanged |
| 13 | A13 (leftovers only); library files without a database go to B5 | Leftovers never mean a library; `inspect` reports the rest |
| 14, 15 | A14, A15 | Unchanged |
| 16 | A16 | No marker and no `resume_creation` mode: a library at the path is always migrated (R47) |
| 16a | Removed | No creation marker (Q9) |
| 17 | A17 | Unchanged |
| 18 | Removed: B5 (`LibraryMissing`) or row A18 | A key check or journal without a database is a library file, so the path is opened and B5 refuses it; a key-check leftover alone is a leftover |
| 19 | A18 | The folder, not the marker, is the local record; the store's rule, not kora's list of names, decides reuse |
| 20 | A19 | The same |
| 21 | A19 | Leftovers don't count; the lost key encrypted no library, and no key is beside it |
| 22 | A18 or A19 | Leftovers imply the folder, which is the local record |
| 23 | A20 | The same rule, keyed on the folder |
| 24 | A21 | The same |
| (a combination no row lists) | A22 | Now a numbered row |
| Classify steps 1–5 | B1–B16 | `inspect` and `Header::standing` replace the writable-connection probe, `PRAGMA journal_mode` and `MigrationSet::progress` |
| Maintain steps 1–5 | Maintain steps 1–5 | The open moves into step 1; the protection step is removed (R52); no marker removal |
