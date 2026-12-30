# Contract: refusals and notices

Every way opening or creating the library can stop, the category Rust reports,
and what the listener sees (FR-008 to FR-010, D3 A), as revised by plan
Revision 1 ([R20](../research.md#r20-refusal-preflight-and-messages-f1-b3)) and
round 2 ([R21](../research.md#r21-classify-then-maintain-what-each-failure-may-change-round-2-items-1-and-2)).
Rust maps; Swift words. Messages are drafts, settled in PR 2's review; the
categories, sources and actions are the contract.

## Rules

- **Nothing changes.** A refusal, decided before any write (the facts, and the
  classify phase of [launch](launch.md#steps) "Open"), writes nothing in the
  library's folder, the pointer or the Keychain (SC-003). The test for each row builds the case from
  made-up data and compares all three byte for byte before and after. The one
  exception, which kafkade-core v0.2.2 can't avoid, is a library that needs
  journal repair and is then found newer, not kora's, or, in an ordinary open,
  never finished (`IncompleteLibrary`): SQLite's rollback (L13, no committed data
  lost) runs before kora can read its header. It is refused after the rollback,
  with data-model.md `OpenFailure.rolled_back` set so the message says so ("kora
  first finished rolling back an unfinished save, which loses nothing that was
  saved."), tested as such, and reported upstream (P9, R42). Whenever
  `rolled_back` is set, that sentence replaces any "nothing was changed" or
  "left it as it is" in the category's message. Whether
  a WAL-mode library with no sidecar files, which kora never makes, also stays
  byte-identical is decided by `incoming_wal_vault_is_refused_unchanged`; if not,
  it joins this exception (P14, proposed spec change 5).
- **Failures while creating or after maintenance began aren't refusals**: they
  close the library and say what may have changed
  ([when creating fails](#when-creating-fails),
  [after maintenance began](#after-maintenance-began)). A failing step may leave
  its own side effects, not only those of earlier steps: a file it published
  just before an error, and the partial or complete removal of the recognized
  leftovers it clears before writing (R36, R43).
- **Three phases** (round 3, R29): every failure carries data-model.md
  `OpenFailure.phase`. `refused`: nothing changed, except the rollback case
  above. `creation_failed`: a create step stopped; what may exist is what the
  steps before it made and what the failing step itself may leave
  ([below](#when-creating-fails)), and the next launch resumes
  ([launch](launch.md#steps)). `maintenance_failed`: the changes
  below. Each phase frames its category's message: refused "kora didn't open
  your library: …"; creation failed "kora couldn't finish making your library:
  …"; maintenance failed "kora opened your library but couldn't finish
  preparing it: …". Tests assert the state before and after for each phase.
- **Actions.** Get help is always offered. Try again is offered only where
  trying again can change the result. Nothing else is ever offered: no erase,
  reset or new library (D3 A).
- **Messages.** Each category has its own message (FR-008). Vault-format rows
  share a category only where the listener can do the same thing about them,
  as the table shows.
- **No content.** No message holds a path, file name, key, library id, title,
  address or count. Diagnostics tests check every message and `Debug` text with
  content and path sentinels as well as the key and id
  ([R16](../research.md#r16-scan-scope-diagnostics-and-the-debug-fixture-f4-e3-f8)).

## From the vault format's local library table

Exact upstream types: `create` returns `kafkade_store::Library`; `open` returns
`Opened { key_check, repaired }`; runner errors are matched by variant, and for
`StepFailed` and `Database` only the SQLite extended code is read.

| Rows | kafkade-store result | Category | Message (draft) | Actions |
| --- | --- | --- | --- | --- |
| L1, L2, L3, L19, L20 | `OpenError::UnsafeEngine(…)` | `UnsafeDatabaseCode` | "This copy of kora can't open its library safely, so it hasn't tried." | Get help |
| L4 | `NotFound` | `LibraryMissing` | "kora's library isn't on this device, but signs of it are. kora won't start a new library in its place." | Try again, Get help |
| L5, L6 | `NotEncrypted` | `NotEncrypted` | "kora's library file isn't encrypted, so it isn't one kora made. kora left it as it is." | Get help |
| L7 | `ProbablyWrongKey` | `WrongKey` | "kora's key doesn't match its library. Nothing was changed." | Try again, Get help |
| L8 | `ProbablyDamaged` | `Damaged` | "kora's library looks damaged. kora left it as it is, so nothing more is lost." | Get help |
| L9 | `WrongKeyOrDamaged` | `WrongKeyOrDamaged` | "kora's library doesn't open: either its key doesn't match or the file is damaged. Nothing was changed." | Try again, Get help |
| L10 | `Opened`, key check `NeedsRepair`, then `repair_key_check` → `Ok(())` | none: opens | Notice `OpenNotices.key_check_repaired` | – |
| L10 | The same, repair → `Err(_)` | `maintenance_failed`, `Failed` (or `CantWrite`) | The library closes before any other write: without a matching key check, a later interrupted write couldn't be repaired (kafkade-store repairs a journal only with a matching key check). Tried again at the next launch | Try again, Get help |
| L11 | `Opened`, key check `Unsupported` | `NewerKora` (refused, round 4, R34) | As `NewerKora`: kafkade-store leaves a newer key check alone and can't repair a journal without a matching one, so kora doesn't write to the library; nothing was changed | Get help |
| L12, L14 | `NeedsRepair` | `NeedsRepair` | "kora stopped while saving, and can't safely finish the repair. Nothing was changed." | Try again, Get help |
| L13 | `Opened { repaired: true }` | none: opens | Notice `OpenNotices.journal_repaired` | – |
| L15 | `Busy`; or runner `StepFailed`/`Database` with `SQLITE_BUSY`; or the library lock held by another process | `Busy` | "Another copy of kora is using the library. Close it, then try again." | Try again, Get help |
| L16 | `AlreadyExists` from `create` | `AlreadyExists` | "kora found library files where it expected none, and left them alone." | Get help |
| L17 | `KeyCheckNewer` from `repair_key_check` (the key check reread during the repair is a newer version) | `maintenance_failed`, `NewerKora` (round 5) | As `NewerKora`; the library closes before any migration or listener write | Get help |
| L18 | `KeyCheckFine` from `repair_key_check` (the key check reread during the repair already matches) | none: a matching key check is established; opens, no notice | – | – |
| – | `CantWrite` | `CantWrite` | "kora can open its library but can't save to it. Check the free space on this device, then try again." | Try again, Get help |
| – | `File(kind)`, `Database(code)`, runner errors other than above | `Failed` | "kora couldn't open its library. Nothing was deleted or replaced." | Try again, Get help |

## After maintenance began

Once classification has accepted a library, opening maintains it
([launch](launch.md#steps) "Open", maintain steps). A failure there closes the
library with its category and these possible changes; none deletes or replaces
library data. Each is a fault test.

All rows here are `maintenance_failed`.

| Failure | Category | What may have changed |
| --- | --- | --- |
| `repair_key_check` fails (maintain step 1, before any other write) | `Failed` or `CantWrite` | The key check is the old one, the new one (renamed into place before a failed folder sync), or the old one beside a `library.db.kchk.tmp-` leftover; any earlier `library.db.kchk.tmp-` leftovers removed in part or whole; the next launch re-reads which |
| `repair_key_check` returns `KeyCheckNewer` (L17) | `NewerKora` | The same as the row above may have left; nothing else. No migration or listener write (R41) |
| A migration step fails | `Failed` (or `Busy` for `SQLITE_BUSY`) | The key-check repair above; steps before it are applied and kept; the failed step is rolled back |
| The folded-title fill fails | `Failed` | The above; nothing from the fill, which is one transaction |
| Protection still not held after `apply` | `NotProtected` | The above; protection or backup exclusion set on some entries, only toward the required values |
| Finishing a resumed creation: making the pointer durably `created` fails (row 16) | `Failed` or `CantWrite`; the library closes before the app gets it | The above; the pointer still says `creating`, or says `created` with its folder sync not done; the marker stays; the next launch resumes (R40) |
| Removing the creation marker fails, after a durable `created` pointer | none: the library stays open | The marker stays; the next launch removes it (row 11) |
| No disk space in any of these | `CantWrite` or `Failed` | As the row it happened in |

## When creating fails

`creation_failed`, with the category of the step that failed. Round 4,
[R36](../research.md#r36-what-a-failing-step-itself-may-leave-round-4-item-3):
each step may leave its own side effects as well as those of the steps before
it; the next launch re-reads the disk under the lock and decides from that.

| Failing step | What may exist afterwards |
| --- | --- |
| Writing the pointer | The old pointer, or the new `creating` one |
| Folder, protection or marker | The pointer; the folder, possibly with some entries protected; possibly the marker |
| Saving the key item | All of the above; the key item may or may not be saved |
| kafkade-store's `create`, before publication | All of the above; earlier scratch leftovers removed in part or whole by `create`'s own cleanup (`create.rs:38`); a new scratch database, which the next `create` removes |
| `create`, after publication (removing the scratch name, the folder sync, the key-check write or the final open failed) | A published `library.db`, with or without its scratch name, with or without `library.db.kchk`; earlier `.kchk.tmp-` leftovers removed in part or whole, and possibly a new one; the next launch resumes it as row 16 |
| The migration | A published, partly or wholly unmigrated library; row 16 resumes it |
| Making the pointer durably `created` (step 5) | All of the above; the pointer `creating`, or `created` with its folder sync not done; the marker kept; the library never handed to the app (R40) |

## kora's own cases

| Case ([launch](launch.md) row) | Category | Message (draft) | Actions |
| --- | --- | --- | --- |
| Pointer unreadable (1) | `PointerUnreadable` | "kora can't read the note that says which library is yours, so it hasn't opened or made one." | Get help |
| Newer pointer (2), runner `Ahead`, a newer key check (L11; L17 during repair) | `NewerKora` | "This library was saved by a newer version of kora. Update kora to open it." | Get help |
| `libraries/` unreadable (3), a combination no row lists | `Failed` | As above | Try again, Get help |
| Library files without a pointer (5) | `LibraryWithoutPointer` | "kora found library files but not the note that says which is yours, so it hasn't opened or made one." | Get help |
| Unknown or extra files, or WAL files kora never makes (6, 7) | `UnexpectedFiles` | "kora found files it doesn't recognise beside its library, and left them alone." | Get help |
| Protection doesn't read back (8), or not held after applying | `NotProtected` | "kora couldn't confirm its library's files are protected on this device, so it hasn't opened them." | Try again, Get help |
| Key item failed or wrong length (10) | `KeyUnreadable` | "kora couldn't read its key from this device's keychain. Nothing was changed." | Try again, Get help |
| Key item missing, library or scratch present (12, 17, 21) | `KeyMissing` | "kora's library is here, but its key isn't on this device. kora won't start a new library in its place." | Get help |
| Library missing, or only part of it, with or without its key; a restored `creating` pointer with a key (13, 14, 18, 22, 23) | `LibraryMissing` | As L4 | Try again, Get help |
| Runner `AnotherSet`, `UnmarkedNotEmpty`, `UnmarkedNumbered`; a journal mode other than rollback | `NotKoraLibrary` | "kora's library file belongs to something else. kora left it as it is." | Get help |
| Runner `Empty` in an ordinary open: a blank library behind a `created` pointer (round 4, R35) | `IncompleteLibrary` | "kora's library was never finished being made, and kora won't finish it in place of the one you had." Without a rollback: "Nothing was changed."; after one (`rolled_back`, R42): the rollback sentence above | Get help |
| A `creating` pointer with a database but no creation marker (row 16a) | `UnexpectedFiles` | As above | Get help |
| Key save `alreadyExists` (create steps) | `KeyExists` | "kora found a key it didn't expect, and left it alone." | Get help |
| Key save failed (create steps) | `KeyNotSaved` | "kora couldn't keep a key for a new library on this device, so it didn't make one." | Try again, Get help |
| No random id or key could be made | `NoRandomness` | "kora couldn't make a new key on this device just now." | Try again, Get help |
| No Keychain access group in the build | `NoAccessGroup` | "This copy of kora is missing a setting it needs to keep its key. Nothing was changed." | Get help |

## Waiting, not refusing

| Case | State | Message (draft) |
| --- | --- | --- |
| Key item not available now (row 9) | `waiting_for_unlock` | iPhone: "Unlock your iPhone to open your library." Mac: "kora can't read its key yet. Try again after you sign in." Retries when protected data becomes available, and on Try again |

## Notices

Shown once, after the library opens. Never block use.

| Notice | When | Message (draft) |
| --- | --- | --- |
| `OpenNotices.journal_repaired` | L13 (FR-007) | "kora stopped while saving last time. It finished the repair safely; anything saved before then is here." |
| `OpenNotices.key_check_repaired` | L10, repair succeeded | "kora repaired a small file it uses to check its key. Your library is unchanged." |
| `StartupNotice.started_again` | [Launch](launch.md) row 15; kept in the pointer until dismissed | "This device had a kora library before, but neither it nor its key is here now, as after setting up a new device from a backup. kora has started a new, empty library." |
| Where the library lives (FR-005) | On the Library screen, always, until backups (#84) | "Your library is kept only on this iPhone [this Mac]. Backups come later." Whichever of spec 004 PR 3 and spec 006 PR 3 merges second adds: "Until then, export your subscriptions to keep a copy." |

## Get help (Q5)

A page inside kora: kora hasn't deleted or replaced anything while trying to
open the library; deleting kora removes what kora keeps on this device; and a
link to kora's wiki at `https://kora.kafkade.com` (built in kafkade/app-sites).
Nothing is sent unless the listener follows the link. It doesn't claim the
library is present or unchanged, and names no file, key or content.
