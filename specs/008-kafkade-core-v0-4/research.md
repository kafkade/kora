# Research: Adopt kafkade-core v0.4.0

Every v0.4.0 claim here was checked against the `v0.4.0` tag's source
(kafkade-core, released 2026-12-31), not only its release notes. kora's side was
read from `main` at `734bce1`.

## R1: The move itself

- **Decision**: Move all three Rust packages (`kafkade-crypt`, `kafkade-store`,
  `kafkade-testkit`) to tag `v0.4.0`, version `0.4.0`, in `Cargo.toml`'s
  workspace dependencies, and the Swift package to `exact: "0.4.0"` in
  `apple/KoraKit/Package.swift`, updating `Cargo.lock` and `Package.resolved`
  in the same change (FR-001). `scripts/apple.py` reads kafkade-scan's tag from
  `Cargo.toml`, so it follows; its test that names the tag
  (`scripts/test_apple.py` `test_tag_comes_from_the_workspace`) changes with it.
- **Rationale**: ADR-016 and ADR-018 require one tag for every package; a build
  that mixed releases could disagree about the vault format.
- **Compatibility**: no vault format byte changes (CHANGELOG, "Vault format,
  version 0 … No byte changes"); SQLCipher stays at least 4.21.0; kafkade-core's
  minimum Rust is 1.91 (kora pins 1.100.1); its Swift package declares
  `swift-tools-version: 6.0`, iOS 17 and macOS 14, as kora's do.
- **Alternatives considered**: moving Rust first and Swift later; rejected (the
  spec's assumption: one build never mixes releases).

## R2: Store errors keep today's categories (FR-003)

- **Decision**: Keep kora's mapping by SQLite's extended code, now read from
  `SqliteFailure::code()`: busy or locked is `Busy`, full or read-only is
  `CantWrite`, anything else `Failed`. `StoreError::Busy { .. }` (new) and
  `OpenError::Busy` are `Busy`. `OpenError::Database(failure)` and
  `StoreError::StepFailed { cause, .. }` / `Database(cause)` all go through the
  same function. kora's own connection keeps reading `rusqlite::Error` as now.
- **Rationale**: v0.4.0's `ErrorCategory` (read-only, out of space, damaged, I/O,
  other) is coarser in one place kora cares about, `SQLITE_LOCKED`, and would
  move SQLite's corrupt codes from `Failed` to a damaged category kora reports
  differently. Reading the code keeps every listener-facing category identical,
  which is what FR-003 and SC-002 require. `ErrorCategory` stays available for a
  later spec that chooses to change messages.
- **Alternatives considered**: mapping `ErrorCategory` to kora's categories;
  rejected for now because it changes what a corrupt database says during
  migration, a behaviour change this spec doesn't ask for.

## R3: Lease (D1 A, FR-008)

- **Decision**: `kora-store` takes the lease; Swift keeps its own lock, taken
  first, around everything.
  - `create_in` and `open_in` take `Lease::exclusive(db, 5 s)` before inspecting
    and hold it through inspection, creation, any rollback, the key check's
    repair, migration and filling folded titles.
  - Once the library is ready, kora drops the exclusive lease and takes
    `Lease::shared(db, 5 s)`, which `EncryptedStore` keeps for its life.
  - `after_create`'s reopen of a published library runs under the lease
    `create_in` already holds (an inner function that assumes it), never a
    second lease in the same process, which would wait for the first
    (`lease.rs`: "a second one in the same process waits for the first").
  - `LeaseError::Busy` is `Refusal::Busy`; `LeaseError::File(kind)` goes through
    the same `file_error` as other file failures (full or read-only is
    `CantWrite`, else `Failed`). A refusal there changes nothing; at most the
    empty lease file exists (L36: no folder, nothing created).
- **Rationale**: the vault format now says "An app serializes it by holding the
  library's lease: exclusively while it inspects, creates, repairs or removes
  the library, and shared while it has the library open". The lease has no
  downgrade, and one process can't hold two on one path, so the switch is drop,
  then take shared. Between the two, kora writes nothing: its first write
  follows `open` returning to Swift. A shared or exclusive taker meeting kora in
  that gap is ordered by the system's lock, and kora waits for it like any
  holder.
- **Why kora's lock stays**: it is taken "Before reading anything", including
  the pointer that names which library exists and which folder to use; the
  lease belongs to one library's path and needs its folder to exist (L36).
- **Wait**: 5 s, kora's lock's wait (spec 006 contracts/launch.md "The lock"),
  so the listener's longest wait doesn't double in practice: kora processes are
  already serialized by the lock, so the lease only ever waits for another
  kafkade tool.
- **Alternatives considered**: holding the exclusive lease while open
  (rejected: a shared backup or sync tool could never read the library while
  kora runs); taking only a shared lease while open and none while deciding
  (rejected: the format asks for exclusive while inspecting and repairing).

## R4: The lease's file in kora's folder checks

- **Decision**: Sort the library folder's names with `LibraryPaths::kind`
  (`crates/kora-store/src/launch.rs` `sort`): `LibraryFile` and `Leftover` as
  now, `Lease` counted as neither (it never decides whether a library exists),
  and only `Other` is an unexpected file (row A7). No change in Swift's listing.
- **Protection**: the lease's file is created by `kafkade-store` inside the
  library's folder, as `library.db` is. kora applies the protection class and
  backup exclusion to the folder at creation (spec 006 create step 2), and the
  facts stage checks every entry at each launch (`FolderProtection.evaluate`).
  The lease's file therefore gets the same check as the library's files on
  every launch after the first; the UI tests' relaunches and the storage scans
  prove it. If a device ever reports it unprotected, launch refuses as it would
  for `library.db`; nothing is weakened.
- **Going back**: a v0.3.0 build sorts `library.db.lease` as another name and
  refuses the folder (`UnexpectedFiles`, row A7), changing nothing. The spec
  accepts this (D1 trade-off).

## R5: Deciding after a rollback in one open (D2 A, FR-009)

- **Decision**: In `open_in`'s rollback branch, keep the `Opened` from
  `open(…, Repair::AllowIfKeyCheckMatches)` and decide from `opened.header` and
  `opened.key_check` with the same rules table B uses for a readable header
  (B12–B16), factored out of `decide_open` into one function both call. If it
  accepts, continue with that same `Opened` into the key check's repair,
  migration and folded titles, instead of opening again with `Repair::Refuse`.
  If it refuses, drop it and refuse with `rolled_back` set, as now.
- **Rationale**: vault format row L30 and "Opening after a rollback": the header
  is read with the key's proof, after the repair, "the header the repair
  restored", so no second inspection is needed. It also removes the window
  between kora's two opens. FR-008's exception remains: "If it refuses, the
  rollback is the only change".
- **Checks**: the second inspection also looked at the log files; after a
  rollback in a rollback-journal library, the header's journal format is what
  decides a write-ahead-log library (`header.journal`), so nothing is lost.

## R6: Keychain stores (D3 A, FR-004, FR-005, FR-010)

- **Decision**: Rename `faceID: .none` to `.notRequired` in
  `LibraryItems.databaseKey`, and its test. Add `exists` and `list` to the two
  stores kora defines: `KoraKitProbe`'s `FileKeychain` (a file per item:
  `exists` checks the file, `list` sorts the item files' names for one service
  and access group) and the tests' `LoggingKeychain` (logs, then delegates).
  `LibraryVault` uses neither; launch keeps reading the one key item it needs
  (`LibraryVault.swift`'s stage 2 `keychain.read`), since it needs the key's
  length and bytes anyway.
- **Rationale**: D3 A. `exists` wouldn't save a read: the facts stage needs the
  key's length (row A13 `wrongLength`).

## R7: Folder inspection (FR-006)

- **Decision**: `FolderProtection.evaluate` takes `FolderInspection`:
  `.unreadable` is `Protection.unreadable`; `.inspected(report)` applies today's
  rules, and a report without the folder itself stays `unreadable` (a folder
  the inspector read must include itself; the guard costs nothing).
- **Rationale**: retires P12's inference: unreadable comes from the inspector,
  not from an empty report.

## R8: The shared cover (D4 A, FR-011)

- **Decision**: On iPhone, apply `coverScenesWhenInactive { KoraCover() }` once
  to the scene's root view (`KoraApp.swift`), through a KoraKit wrapper as
  today's `coveredWhenInactive`. Drop the per-sheet cover from `koraSheet`, and
  drop `LibraryPresentations`'s `scenePhase` handler that closes the removal
  confirmation. On the Mac nothing changes: kora doesn't cover there (FR-015
  covers the iPhone switcher; the Mac window isn't restored).
- **`koraSheet` and its check**: `scripts/apple.py` rejects a raw `.sheet` or
  `.fullScreenCover` in `apple/Shared` because each had to be covered. With one
  window above every sheet, that reason is gone: retire the wrapper's cover,
  keep `koraSheet` as a plain alias so call sites don't churn, and retire the
  raw-presentation check and its test, saying why in the change.
- **Rationale**: `CoverWindow.swift`: "One window above everything in a scene,
  sheets and alerts included … It never becomes the key window, and while it
  shows, VoiceOver reads only the cover." It answers the reason kora closes the
  confirmation today ("no cover can sit above an alert").
- **Alternatives considered**: keeping the per-sheet covers too (rejected:
  two covers to keep in step for no gain).

## R9: SQLite features (P8)

- **Decision**: No change. `kafkade-store` now depends on `rusqlite` with
  `default-features = false`, but `kora-store` depends on it directly with its
  defaults (`crates/kora-store/Cargo.toml`), so Cargo's feature unification
  keeps the statement cache kora's `prepare_cached` calls use. The build
  proves it.

## R10: Test support (FR-012, P18)

- **Decision**: Turn on `kafkade-store`'s `test-support` feature in
  `kora-store`'s dev-dependencies, and add table B cases built from
  `Inspection::new`, `Present::new` and `Header::new` for rows the real-file
  tests reach only slowly (a newer, another-set and unmarked header after a
  rollback). The real-library tests stay. `scripts/check-boundaries.py` must
  keep `test-support` out of every non-test build, as it does the in-memory
  backend.
- **Rationale**: cheap, exact coverage of the D2 decision function.

## R11: The pilot record (FR-013, D5 A)

- **Decision**: Add a "v0.4.0" column to the pilot report's entry tables, with
  each status checked against the tag's source, and a short "Adopted in spec
  008" note on P9, P11, P12, P18 and P20. New cases found while implementing are
  new entries (P24 on). The report keeps its v0.3.0 status and evidence as the
  pilot's baseline (D5 A); the maintainer posts both.

| Entry | v0.4.0 (checked) | kora after spec 008 |
| --- | --- | --- |
| P3 | Fixed: `KeychainStore.list` | Conforms; doesn't use it at launch (D3) |
| P5 | Fixed: `StoreError::Busy` | Read as `Busy` |
| P8 | Fixed: no default `rusqlite` features | kora's own dependency keeps the cache |
| P9 | Partly: `Opened::header` classifies after the rollback; the rollback still comes first | Decides in one open (D2); FR-008's exception stays |
| P10 | Fixed: `SqliteFailure` with code and category | Reads the code, as before (R2) |
| P11 | Fixed: `Lease` | Holds it inside its own lock (D1) |
| P12 | Fixed: `FolderInspection.unreadable` | Uses it (R7) |
| P18 | Fixed: `test-support` | Adds constructed table B cases (R10) |
| P20 | Fixed for lease holders | Holds the lease (D1) |
| P21 | Partly: `Interruption::child` | Keeps its file-backed probe Keychain |

The other entries are unchanged in v0.4.0.
