# Contract: the shared checks

How kora passes kafkade-core's four Phase 1 checks
([kafkade-testkit](https://github.com/kafkade/kafkade-core/blob/main/crates/kafkade-testkit/README.md#shared-checks))
for FR-011, SC-002 and SC-004, as revised by plan Revision 1
([R15](../research.md#r15-interruption-oracles-stop-points-and-counting-f3-c1-f13-b5),
[R16](../research.md#r16-scan-scope-diagnostics-and-the-debug-fixture-f4-e3-f8)),
and by Revision 2 (proposed 2026-12-29; not yet accepted) for kafkade-core
v0.3.0 ([R47](../research.md#r47-creating-with-the-set-and-the-step)).
All data is made up; no check ever points at a real library, feed or key.

## Made-up data

| Item | Value | Used as |
| --- | --- | --- |
| Content markers | `KORAMARKER006` variants in every show and episode title, description, address (including a private one with a credential), chapter title, publisher id and search text | Scan markers; diagnostics secrets |
| Database key | The test's 32-byte key | The only scan secret; a diagnostics secret |
| Library id | The test's id | **Not** a scan secret: it is in the pointer and the folder name by design. Checked separately: the pointer must equal its exact format and folder names the expected ones; diagnostics must not contain it |
| Paths | The test's folder path | Diagnostics secret |

Folders scanned, whole, with nothing excluded: the library folder, the pointer's
folder and the process's temporary folder.

## In Rust: every PR, Linux and macOS

The module `crates/kora-store/src/tests/shared_checks.rs` (`cfg(test)`, so it can
reach the connection kora holds).

**Stop points** are kora's own, `cfg(test)` only: `kora:before-create`,
`kora:after-create`, `kora:before-open`, `kora:after-open`,
`kora:before-commit`, `kora:after-commit`, and the first-launch steps simulated
in Rust: `kora:before-pointer`, `kora:pointer-creating`, `kora:folder-made`,
`kora:key-saved`, `kora:pointer-created` (in order
[below](#first-creation-stop-by-stop)). Revision 2 drops `kora:after-migrate`,
`kora:marker-written` and `kora:marker-removed`: from v0.3.0 `create` migrates
inside the call, and there is no marker. **Ticks** come from SQLite's progress
handler on the connection kora holds (a `PartWay` migration, folded-title fill,
commits). Steps inside kafkade-store's `inspect`, `create` (including the
migrations it runs before the library appears), `open` and runner are its own
tests' (its `interrupted` modules); kora cites them and doesn't claim them.

| Check | Test | Passes when |
| --- | --- | --- |
| C1 | `c1_scripted_session_leaves_nothing_readable`: create, add shows, refresh, every listener operation, a 200-show import-sized batch, search, remove, close; then `scan::Scan` with the markers and the key | The report passes; the pointer and folder names are exactly as expected |
| C2 | `c2_no_key_in_files_or_text`: the same scan; then `secrecy::check` over every `Refusal`, `StoreError` and `Debug` text `kora-store` produces, with the key, the id, the content markers and the path as secrets (each at least 16 bytes) | Both pass |
| C3, C4 (changes) | `shared_checks::changes::*`: one `Interruption` per change to an existing library: add a show, refresh, an import-sized batch, advance, seek, played, unplayed, queue insert, move, remove, and remove a show; points `kora:before-commit` and `kora:after-commit`; ticks; a witness on `library.db`; marker and key | Every run: reopening opens, with or without `journal_repaired`, and holds exactly the state before or after the change. A refusal or a missing library fails the run. Every scan before reopening passes |
| C3, C4 (creation) | `shared_checks::creation`: the first launch simulated in Rust, stopped at each boundary [below](#first-creation-stop-by-stop) in order, `may_be_empty` until `create` puts the library in place | Every stop: the exact next step and final counts in the table; scans pass |
| C3, C4 (opening) | `shared_checks::opening`: open with a journal to repair, with its points and ticks | Every run: opens with the state before the interrupted write; scans pass |

**Counting (SC-002)**: only `shared_checks::changes::*` qualify. Each test's
`Summary` gives `points + runs` stops (`ticks` is only how many were reachable).
The evidence command, run once on macOS and once on Linux:

```sh
KAFKADE_TESTKIT_RUNS=128 cargo test -p kora-store --locked --lib shared_checks::changes -- --show-output
```

Each qualifying test prints `kora-shared-checks: <test> points=<n> runs=<n>`
from its `Summary` (round 3, R33). The run passes when every test passes and the
printed `points + runs` sum to at least 1,000 on each platform. Ordinary CI keeps 32 seeded runs per test; PR 1 records the measured
stops and wall time of both.

**Not covered here**: steps inside kafkade-store (its own tests); SQLite's
temporary files, which kafkade-store keeps in memory and no scan can see; loss
of power, which a stopped process doesn't imitate.

## First creation, stop by stop

Round 3, [R32](../research.md#r32-first-creation-stop-by-stop-round-3-item-6),
rebuilt in Revision 2 ([R47](../research.md#r47-creating-with-the-set-and-the-step)).
The protocol's boundaries in order, each a named `cfg(test)` point or a placed
state; after each stop the test runs the next launch and asserts its step and the
final counts: one library in `libraries/`, one key item for the pointer's id,
none for any other.

| Stop after (point) | Next launch's step ([launch](launch.md#table-a-what-to-do-before-any-key-is-used) row) | Final |
| --- | --- | --- |
| nothing (`kora:before-pointer`) | create first (A4) | 1 library, 1 key item |
| pointer `creating` (`kora:pointer-creating`) | start again (A21), new id | 1, 1 |
| folder made, protected and synced (`kora:folder-made`) | continue creating, make key (A19) | 1, 1 |
| key item saved (`kora:key-saved`) | continue with it (A18): inspection finds no library file | 1, 1, the same key |
| inside `create`, before the library appears (a real `Leftover::Creating`, made and migrated with the same key by the store itself, then placed; L23) | continue with it (A18); `create` removes the leftover | 1, 1, the same key |
| `create` put the library in place, before its key check (a real migrated library without `library.db.kchk`, placed; L24) | open, `mark_created` (A16): key check repaired first | 1, 1 |
| `create` returned (`kora:after-create`) | open, `mark_created` (A16) | 1, 1 |
| pointer `created` (`kora:pointer-created`) | open (A11) | 1, 1 |

kafkade-store's own tests stop inside `create`; kora places a real leftover, and
a real library without its key check, made with the same key, for the states it
can't stop at. Each `CreateError` variant is also tested as a failure in
`failure_phases`: `NotCreated` and `Migration` lead to A18 with the same key;
`PublishedWithoutKeyCheck` and `Published` are opened in the same call, and if
that fails, the next launch opens them by A16. A blank, unmigrated database at
the path (standing `NotStarted`), which kora's `create` never leaves, is refused
as `NotKoraLibrary`, byte for byte; behind a hot journal with a matching key
check it is refused after the rollback with `rolled_back` set (B11, B14). Making
the pointer durably `created` is stopped before its rename and after its rename
but before its folder sync: the library is never handed to the app, and the next
launch opens it by A16 (R40). Stops during maintenance: a stop during a
maintenance write after a key-check repair (a test set's later step, or the
fill) reopens with the journal rolled back (R34).

## In `kora-ffi` and KoraKit: PR 2

| Check | How | Passes when |
| --- | --- | --- |
| C2 (texts, Rust) | `cargo test -p kora-ffi --locked` `errors_carry_no_text`: every `KoraError` and `OpenFailure`, `Debug` and `Display`, with the key, id, content markers and path | Pass |
| C2 (texts, Swift) | `KoraKit` tests over every refusal and notice message, `LibraryFailure` description and mirror, with the same sentinels; Foundation and upstream errors never reach them | Pass |

## In the apps: `python3 scripts/apple.py test`

Revised in round 2 ([R27](../research.md#r27-app-interruption-evidence-round-2-item-9-f9)).

| Check | How | Passes when |
| --- | --- | --- |
| C1, C2 | After the UI tests, `kafkade-scan --markers sentinels.txt --secrets secrets.txt <simulator container>`, with `kafkade-scan` installed from the `v0.3.0` tag; `secrets.txt` holds only the fixture's key; `trust_scan.py` still runs | Exit 0. From PR 3, only after `apple.py` has found a non-empty `library.db` in the fixture's folder (PR 2's run is plumbing over an in-memory session) |
| C4 (apps): refresh | The ordered tests in `InterruptionTests`, skipped by the ordinary UI run (`-skip-testing`), run by `apple.py` one at a time: (1) `testBaseline`: reset, add the fixture's show titled `KORA-UITEST-PAUSE`, quit; then `apple.py` records a hash of the fixture's `library.db`; (2) `testRefreshPausesInWrite`: launch with `--kora-ui-test-arm-pause`, refresh, wait for the Debug label `ui_test_write_paused()` drives (armed once, after the baseline), terminate kora; (3) `apple.py` requires that kora's process has exited, that the fixture's folder holds a non-empty `library.db-journal`, and that `library.db`'s hash differs from the baseline's (proof the paused commit's pages reached the file through `cache_flush()`), then scans; (4) `testRecoverAfterPause`: relaunch without reset | The scan passes; the relaunch shows the `journal_repaired` notice and, show by show and episode by episode, exactly the state before the refresh (the rendezvous flushed pages to the database file, so the journal must be rolled back, R39, R44) |
| C4 (apps): import | The same sequence with its own trigger: `testImportPausesInWrite` imports the OPML fixture holding the show titled `KORA-UITEST-PAUSE` | Gated on spec 004 PR 3 (import); Blocked until it merges; then the same notice and the state before the import |

The rendezvous only pauses when armed, and fires once (data-model.md
`UI test fixture.rendezvous`).

The fixture's key and id come from the Debug UI test fixture (data-model.md
`UI test fixture`), reset only by a test's setup. The rendezvous exists only in
Debug builds; the Release check proves its code absent.

## Two processes on the Mac: `KoraKitTests`

`LibraryLockTests` runs `KoraKitProbe` as a second process: two first launches
at once give one library and one key item; two "start again" launches at once
give one new library; a second launch against an idle holder and against a
holder in a write gets `Busy`; a holder killed while holding the lock leaves it
free for the next launch (D2, R24). A last case checks R52: with the library
open in the first process and `FolderProtection.check` run there, the second
process, bypassing kora's lock in a test-only mode, still finds the library's
SQLite lock held (L28).

## Evidence for the pilot gate

The plan's Verification rows for FR-011, SC-002 and SC-004 link the runs. The
maintainer posts them with `pilot-report.md` to kafkade-core#25; SC-006 stays
pending until kafkade-core records kora as passing.
