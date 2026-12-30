# Quickstart: validating encrypted library storage

How to show spec 006 works, end to end, as revised by plan Revision 1 and its
round 2.
Contracts: [storage](contracts/storage.md), [launch](contracts/launch.md),
[refusals](contracts/refusals.md), [boundary](contracts/library-boundary.md),
[shared checks](contracts/shared-checks.md). Every library, feed and key here is
made up; never use a real one.

## Prerequisites

- `main`, with spec 004 PR 2 (#121) merged, merged into this branch.
- For PR 3 and the manual checks: #105 closed with its ADR accepted (FR-017).
- Apple Silicon Mac with Xcode 26 or later; the pinned Rust toolchain.
- For device checks: the maintainer's iPhone and Mac and a Debug build. The
  signed Mac Keychain path also needs a team in the ignored
  `apple/Config/Local.xcconfig`; until the maintainer has one, it stays Blocked
  (Q4). Unsigned builds cover everything else.

## Evidence gates

Some app evidence waits for other work; until then its row stays Blocked, never
Pass.

| Evidence | Needs |
| --- | --- |
| Imported shows survive (Manual 1); the import interruption (`testImportPausesInWrite`) | Spec 004 PR 3 (import) |
| Up Next and played state survive (Manual 1) | Spec 004 PR 4 (Up Next, played) |
| Positions survive in the apps (Manual 1) | The player (#79); Rust's `reopening_keeps_everything` proves positions meanwhile |
| Signed Mac Keychain access group (Manual 2, 7) | The maintainer's team ID (Q4) |
| Locked opening before and after first unlock (Manual 8) | #79 |

## Automated checks

```sh
cargo fmt --all -- --check
cargo test --workspace --no-default-features --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --workspace --all-features --locked
python3 scripts/check-boundaries.py
python3 -m unittest discover -s scripts
cargo deny check
python3 scripts/apple.py test        # Apple Silicon Mac, Xcode 26+
npx --no-install markdownlint-cli2@0.24.2
```

| Run | Expected |
| --- | --- |
| `cargo test -p kora-store --locked` | The conformance suite over `EncryptedStore`; parity, reopening, round-trip, sequence, launch and refusal tests; the shared checks at CI's default count |
| `cargo test -p kora-library --all-features --locked` | The suite over `MemoryStore` and the wrapper, from its new module, with the same results as before |
| `KAFKADE_TESTKIT_RUNS=128 cargo test -p kora-store --locked --lib shared_checks::changes -- --show-output` | Every run passes; the printed `kora-shared-checks: … points=… runs=…` lines sum to at least 1,000; once on macOS, once on Linux (SC-002) |
| `cargo test -p kora-store --locked --lib provider_is_commoncrypto` (macOS) | The accepted provider is CommonCrypto |
| `cargo test -p kora-ffi --all-features --locked` | The exports, `errors_carry_no_text`, and the memory backend only with `memory-backend` |
| `python3 scripts/check-boundaries.py` | Passes with `kora-store` approved; fails on `std::fs` in `kora-store`'s sources outside `src/tests/`, on `conformance`, `kafkade-testkit` or `memory-backend` outside tests, and on `temp_store` |
| `python3 scripts/apple.py test` | `KoraKit` tests pass with the Keychain double; UI tests pass; scans find nothing (from PR 3 only after a non-empty `library.db` is seen); Release checks pass on linked inputs and both final apps |

## Negative checks

Each is an automated test; run one by name, one filter per command.

| Case | Test | Expected |
| --- | --- | --- |
| Every refusing L-row | `cargo test -p kora-store --locked --lib refusal_table` | Its category; folder, pointer and key item byte-for-byte unchanged |
| A newer or foreign library that needs journal repair | `cargo test -p kora-store --locked --lib refused_after_rollback` | Refused after the rollback only (P9); committed data intact |
| Every [launch](contracts/launch.md#decisions) row | `cargo test -p kora-store --locked --test launch` | The listed step; no refusal row writes |
| A missing pointer beside a surviving library folder; a missing database with surviving sidecars | `cargo test -p kora-store --locked --test launch fail_closed` | `LibraryWithoutPointer`; `LibraryMissing` |
| Two processes at first launch, and a process killed holding the lock | `cargo test -p kora-store --locked --lib concurrent_first_launch` (child processes with a lock file) | One library, one key; the lock is released on death |
| Restore interrupted before its notice was seen | `LibraryVaultTests.startedAgainSurvivesAStop` | The notice is shown on the next open |
| An `Unsubscribe` batch; an address moved between shows | `cargo test -p kora-store --locked --test parity` | The same result as `MemoryStore` |
| Disk full during a commit | `cargo test -p kora-store --locked --lib full_disk_rolls_back_and_closes` | The change is absent; `Unavailable`; reopening opens |
| Two processes on an open library | `cargo test -p kora-store --locked --test busy` (the output must report at least one test run) | `Busy`; neither damages it |
| A second copy of kora, against an idle and a writing holder, and after the holder dies | `LibraryLockTests` in `KoraKitTests` (runs `KoraKitProbe`) | `Busy` while held; free after death; concurrent first launches and restarts make one library |
| `Busy` retried once | `LibraryVaultTests.busyIsRetriedOnce` | One retry, then the message |
| A WAL-mode library kora didn't make | `cargo test -p kora-store --locked --lib incoming_wal_vault_is_refused_unchanged` | Refused; no sidecar at any checkpoint between classify steps; final bytes identical; otherwise recorded as FR-008's exception. Files made and removed inside one kafkade-store call can't be seen and stay unverified (P14) |
| A newer key check (L11) | `cargo test -p kora-store --locked --lib newer_key_check_is_refused` | `NewerKora`; byte-identical |
| A stop during migration after a key-check repair | `cargo test -p kora-store --locked --lib shared_checks::opening` | Reopens with the journal rolled back |
| A published database with no key check behind `creating` and the marker; the same blank database behind `created` | `cargo test -p kora-store --locked --lib shared_checks::creation`; `--test launch incomplete_library` | Resumed; `IncompleteLibrary`, byte-identical |
| Each post-failure state of a create or key-check repair step | `cargo test -p kora-store --locked --lib failure_phases` | The next launch's step from the disk, before and after publication |
| Making the pointer durably `created` failing before its rename, and after its rename but before its folder sync | `LibraryVaultTests.finalizationFailureClosesBeforeHandOff` | The library is never handed to the app; the marker stays; the next launch resumes (row 16), and only then is it used |
| Removing the creation marker failing after a durable `created` pointer | `LibraryVaultTests.markerRemovalIsRetried` | The library stays open; the next launch removes the marker |
| A newer key check found during the key-check repair (L17) | `cargo test -p kora-store --locked --lib key_check_newer_during_repair` | `maintenance_failed`, `NewerKora`; no migration or listener write |
| A failure after a step's cleanup, with leftovers already present | `cargo test -p kora-store --locked --lib failure_phases` | The leftovers removed in part or whole; the next launch decides from the disk |
| A blank library with a matching key check and a hot journal from an interrupted first migration | `cargo test -p kora-store --locked --lib blank_library_hot_journal` | `resume_creation`: rolled back and resumed; `ordinary`: refused `IncompleteLibrary` after the rollback, `rolled_back` set |
| A real scratch database from an interrupted creation | `cargo test -p kora-store --locked --lib scratch_is_discarded_before_retry` | Creation continues with the same key; the scratch and its journal are gone |
| Every failure phase | `cargo test -p kora-store --locked --lib failure_phases`; `LibraryVaultTests.failurePhases` | `refused` changes nothing; `creation_failed` and `maintenance_failed` change only what their contracts list |
| A key-check leftover beside a library, and without one | `cargo test -p kora-store --locked --test launch kchk_leftover` | Opens; `LibraryMissing` |
| A restored `creating` pointer (no marker), with and without a key item; scratch without a key item | `cargo test -p kora-store --locked --test launch restored_creating` | `LibraryMissing`; start again; `KeyMissing` |
| Show written twice in one batch, its first address claimed by another | `cargo test -p kora-store --locked --test parity repeated_show_write_uses_the_last` | The same result as `MemoryStore` |
| Failures after maintenance began | `cargo test -p kora-store --locked --lib maintenance_faults`; `FolderProtectionTests.partialApplyFails` | The library closes; only the changes listed in refusals.md § After maintenance began |

## Manual checks

Device-only items are marked **device**. Record each in the plan's Verification
table with the date and build, or as Blocked with its gate.

1. **Survives reopening** (SC-001, Story 1; each step only once its gate is
   open): on iPhone and Mac, add three shows by address, one of them private;
   import two more from an OPML file (spec 004 PR 3); queue four episodes and
   move one (spec 004 PR 4); mark two played and one unplayed (spec 004 PR 4);
   give one a position by playing it (#79). Before closing, record for every
   show its title, whether it is private and its episode count, and for every
   episode its title, status, position, Up Next membership and order. Close
   kora, turn networking off, reopen, and record the same list. The two lists
   are identical; any difference fails. Each sub-case (shows by address,
   imported shows, Up Next, played state, positions) is recorded on its own:
   Pass, or Blocked by its gate.
2. **Survives a restart** (SC-001, **device**): repeat 1's record and compare
   across a restart of the iPhone and one unlock, then of the Mac and one
   sign-in. On each device, confirm networking is still off before the first
   launch after the restart. Nothing asks for more than the unlock or sign-in
   (D2). Record each sub-case (shows by address, imported shows, Up Next,
   played state, positions) with its own result: Pass, or Blocked by its gate.
3. **Removed stays removed** (Story 1, scenario 3): remove a show, reopen, refresh
   everything. It doesn't return.
4. **Wording** (FR-005): no screen says nothing is saved; the Library screen says
   the library lives only on this device until backups.
5. **First launch** (FR-004): delete kora, install, open: one library is created.
   Reopen: no new one. The pointer is `created` and names the same id.
6. **Refusals on a device** (FR-008, **device**): with the Debug fixture, remove
   its key item (fixture only), then reopen without reset: `KeyMissing`, with
   Get help only; the folder is unchanged.
7. **Protection** (SC-005, FR-013, **device**): on the iPhone, the Debug fixture's
   read-back shows `completeUntilFirstUserAuthentication` and backup exclusion
   for every file; on the Mac, exclusion. The Simulator's "class unreported" is
   recorded but isn't device evidence. Record against ADR-014.
8. **After a restart, before unlocking** (ADR-014, **device**): Blocked until #79
   can wake kora while locked.
9. **App switcher** (FR-015, **device** and simulator): with a library open, and
   with each sheet and the remove alert showing, open the iPhone app switcher:
   the cover only. On the Mac, quit and reopen: no window restores content.
10. **Restores** (edge cases, **device**): (a) restore a second iPhone from a
    backup of one with a library: kora starts a new, empty library and says why;
    (b) restore the same iPhone from its own encrypted computer backup: the key
    returns without the folder, and kora refuses with `LibraryMissing`. Record
    real restores apart from the Debug simulation.
11. **Baseline** (SC-007, N-02, **device**): open the Debug synthetic library of
    200 shows and 50,000 episodes, close kora, and time the next launch to the
    Library screen on the maintainer's iPhone and Mac, five times each. Record the
    median; no budget is claimed.
12. **Pilot gate** (SC-006, FR-018): the maintainer posts `pilot-report.md` and the
    evidence runs to kafkade-core#25. SC-006 passes only when kafkade-core records
    kora as passing.
