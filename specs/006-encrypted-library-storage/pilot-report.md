# Pilot report: kora on kafkade-core v0.3.0

For [kafkade-core#25](https://github.com/kafkade/kafkade-core/issues/25), the
pilot gate (spec 006 FR-018, SC-006). Each entry is a case kafkade-core didn't
cover when kora adopted it, what kora did instead, and its status in `v0.3.0`
(tag commit `b8be654`), as [research R53](research.md#r53-the-pilot-report-against-v030)
checked it against the tag's source. The maintainer posts this report, with the
evidence runs, to kafkade-core#25; agents don't. SC-006 stays Pending until
kafkade-core records kora as passing.

## Entries

| # | Case | What kora did instead | Status in v0.3.0 |
| --- | --- | --- | --- |
| P1 | No shared way to find a library's id at launch, or to tell a restored device from an interrupted creation | A plain pointer naming the library, and the library's folder, excluded from backups, as the local record of an unfinished creation (R6, R49) | Unchanged; the vault format now says it is the app's rule |
| P2 | Keys cross Swift and Rust in a `RustBuffer` and a `Data`, which aren't zeroed | Rust wraps inbound key bytes in a zeroizing owner before checking their length; Swift keeps key `Data` only for one call (R5, R17) | Unchanged |
| P3 | `KafkadeKeychain` can't list items, so an orphaned key item can't be found | Launch decisions never need to list items: one key item per library id, and a second key is never made beside an existing one (R6) | Unchanged |
| P4 | A journal is repaired before the runner can say whether it accepts the library | Inspect first; roll back only with a matching key check, then inspect again (table B row B11) | Partly: `inspect` reports the repair before any write, but not the header behind it (as P9) |
| P5 | Busy after the read-only check surfaces as a runner error | The runner's `StepFailed` and `Database` errors are read by SQLite extended code only; `SQLITE_BUSY` is `Busy` | Unchanged for the runner; `inspect` and `open` report `Busy` |
| P6 | `KafkadeProtection` reports nothing on the Mac but backup exclusion; whether macOS needs more isn't stated | On the Mac, a missing class passes and a missing exclusion fails (spec 006 PR 2) | Unchanged |
| P7 | How an app reads its Keychain access group at runtime isn't in the conventions | An Info.plist key, `KoraKeychainAccessGroup` (spec 006 PR 2) | Unchanged |
| P8 | kafkade-store's `rusqlite` uses its default features | The trust lab already locked them, so kora needed no new allowance | Unchanged |
| P9 | A library that needs its journal rolled back can't be classified (newer, another set) before SQLite's rollback | Refused after the rollback, with `rolled_back` set so the message says so: the one exception to refusals that change nothing (FR-008) | Partly: `NeedsRepair(RollbackJournal)` is reported, not classified |
| P10 | Errors carry raw SQLite errors; apps must reduce them to categories themselves | kora maps every result by variant to a category and drops the error | Partly: `CreateError` says what the call left; `Migration` and the runner still carry SQLite's error |
| P11 | Nothing shared serializes discovery and creation across processes | kora's own lock file, held while a process has the library | Answered as a documented rule: apps serialize their launch and create one at a time; no shared lock is provided, so kora keeps its own |
| P12 | `FileProtector.inspect` returns `[:]` for an unreadable folder, which looks like an empty one; the Simulator reports no class | An empty or rootless inspection is `unreadable`; the Simulator's result is recorded apart (spec 006 PR 2) | Unchanged |
| P13 | The scanner treats every secret in all encodings, so a library id that appears in file names can't be a secret | The key is the only scan secret; the pointer and folder names are checked exactly, and diagnostics are checked for the id | Unchanged |
| P14 | No read-only way to classify a library, and no public list of a library's files and temporary names | Revision 1 had a writable probe and its own list of names | Fixed: `inspect`, `LibraryPaths` and `Leftover`; kora uses them only |
| P15 | No shared way to resume an interrupted creation: after `create` published, an unmigrated library looked like a blank one | Revision 1 had a creation marker and an open mode | Fixed: `create` puts only a migrated library at the path |

## Found while implementing PR 1

Candidates for kafkade-core#25; T097 confirms them with PR 3's evidence.

| # | Case | What kora did instead |
| --- | --- | --- |
| P16 | `kafkade_testkit::interrupt::point` accepts only letters, digits, spaces, `-`, `_` and `.`, so the stop points spec 006's contracts named `kora:before-commit` and so on can't be used as written | kora's points are named `kora.before-commit` and so on |
| P17 | SQLite's progress handler counts instructions per statement, so a handler set to fire every N instructions never fires for short statements, and an interruption check finds no tick | kora's test builds fire the handler on every instruction |
| P18 | `Inspection`, `Present`, `Header` and `Database` are `#[non_exhaustive]`, so an app can't build one to test its own decision table without real files | kora tests table B with real libraries made with made-up keys, which the plan asked for anyway |
| P19 | A rollback restores a library's pages with new IVs, so a library refused after its rollback can't be compared byte for byte with its committed state | kora's test reads the restored header and schema through SQLite instead |

## Found while implementing PR 2

| # | Case | What kora did instead |
| --- | --- | --- |
| P20 | While another process writes to a library, `inspect` or `open` from a process that bypasses the app's lock sometimes reports a category other than `Busy` (kora sees `Failed`), from SQLite's error during the read. kafkade-store doesn't hold an exclusive lock on an idle connection, so an app's own lock is what keeps a second process out (P11) | kora never opens the library outside its lock. Its two-process test accepts `Busy` or `Failed` there, never a damage category, and checks the holder's library reopens intact |
| P21 | `KafkadeTestSupport`'s `KeychainDouble` lives in one process, so two processes can't share it for a launch test | kora's test-only `KoraKitProbe` keeps its key items as files, saved with `O_EXCL` |

## Found while implementing PR 3

P16 to P21 still hold in v0.3.0 with PR 3's evidence: the apps save through
the same store, and nothing in PR 3 changed how kora reaches kafkade-store.

| # | Case | What kora did instead |
| --- | --- | --- |
| P22 | `kafkade_testkit::interrupt::point` exists only in test builds, so an app's UI tests can't stop the real app part way through a write with it, and kafkade-store offers no hook that pauses a commit once its pages reach the file | kora's own Debug-only `write-rendezvous` feature: armed by a launch argument, one commit writes its pages (`cache_flush`) and pauses inside its transaction; `scripts/apple.py` then stops kora, checks the journal and the changed database, scans, and relaunches |
| P23 | `MigrationSet` gives each step's fingerprint but not its SQL, so an app's own schema tests that run a step on a plain connection must include the step's file a second time | kora's `tests/schema.rs` includes `migrations/001_initial_schema.sql` directly and pins step 1's fingerprint |

## Status in v0.4.0 (spec 008)

kora moved to kafkade-core v0.4.0 (tag commit `cc5f892`) in
[spec 008](../008-kafkade-core-v0-4/spec.md). Each status was checked against the
tag's source. The tables above stay as the pilot's v0.3.0 baseline (spec 008 D5).

| # | Status in v0.4.0 | kora after spec 008 |
| --- | --- | --- |
| P1 | Unchanged | Unchanged |
| P2 | Unchanged | Unchanged |
| P3 | Fixed: `KeychainStore.exists` and `list` | Its stores conform; launch uses neither (spec 008 D3); orphaned key items stay with erasing (#85) |
| P4 | Partly: as P9 | As P9 |
| P5 | Fixed: the runner reports `StoreError::Busy` | Read as `Busy` |
| P6 | Unchanged | Unchanged |
| P7 | Unchanged | Unchanged |
| P8 | Fixed: kafkade-store turns on none of `rusqlite`'s default features | kora's own `rusqlite` dependency keeps them, so its statement cache stays |
| P9 | Partly: `Opened::header` is the header the rollback restored, so an app classifies it in the same open; the rollback still comes first | Decides B11 in one open (spec 008 D2); the rollback is still the one change a refusal makes |
| P10 | Fixed: `SqliteFailure`, with SQLite's code and a category, never SQL text | Reads the code, so every category stays as before (spec 008 research R2) |
| P11 | Fixed: `Lease`, the vault format's hold on a library's path | Holds it inside its own lock, which stays because it guards launch before a library is known (spec 008 D1) |
| P12 | Fixed: `FolderInspection.unreadable` | Uses it; the Simulator still reports no class |
| P13 | Unchanged | Unchanged |
| P14 | Fixed in v0.3.0; v0.4.0 adds `folder`, `LibraryPaths::kind` and `NameKind` | Sorts a library folder's names with `kind` |
| P15 | Fixed in v0.3.0 | Unchanged |
| P16 | Unchanged | Unchanged |
| P17 | Unchanged | Unchanged |
| P18 | Fixed: `test-support` constructors for `Inspection`, `Present` and `Header` | Table B's readable-header rows also run on built headers, beside the real-library tests |
| P19 | Unchanged | Unchanged |
| P20 | Fixed for lease holders | A process that bypasses kora's lock now waits for kora's shared lease and is `Busy` every time |
| P21 | Partly: `kafkade_testkit::child` runs a second process, but `KeychainDouble` still lives in one | Keeps the probe's file-backed Keychain, which now answers `exists` and `list` |
| P22 | Unchanged | Unchanged |
| P23 | Unchanged | Unchanged |

## Found while adopting v0.4.0 (spec 008)

| # | Case | What kora did instead |
| --- | --- | --- |
| P24 | A lease is a system lock on an open file. A process that starts another shares every open file with the new process until it runs its own program, so for that moment a lease the first process dropped can still look held, and a taking with no wait can fail | kora's library always waits for the lease (5 seconds). Its tests, which start child processes, wait too, rather than taking a lease with no wait |
| P25 | The lease's file is a new store name. An app built on v0.3.0 sorts it as one of its own, unknown names, so a library a v0.4.0 build has opened looks foreign to an earlier build | kora's v0.3.0 builds refuse such a folder as unexpected files, changing nothing; going back from v0.4.0 isn't supported (spec 008 D1) |
| P26 | Nothing in the store removes the lease's file, and the format lets nothing remove it while another process may hold the lease, so an app removing a library's folder (starting again, erasing) must take the lease and remove the file itself; there is no shared removal | kora exports a hold on the lease, and Swift removes the file and the empty folder while holding it (spec 008 plan Revision 2) |
