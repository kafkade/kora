# Data model: Encrypted library storage on kafkade-core

The library's contents are spec 004's
([data model](../004-podcast-library/data-model.md)); this feature adds how they
are kept. Everything here is kora's own, inside the shared
[vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library),
which kora links to and doesn't restate. Decisions are in [research.md](research.md).

## Files on the device

Revised by plan Revision 1 (R13, R16, R18) and its round 2 (R21–R24), and by
Revision 2 (proposed 2026-12-29; not yet accepted; R45–R52): kafkade-core
v0.3.0, no creation marker.

```text
Application Support/kora/
├── library.lock                  # empty; held exclusively while kora has the library (R24)
├── library-pointer               # plain; names the library; in device backups
└── libraries/                    # excluded from device backups; protected
    └── <library_id hex>/         # one per library; one library per device here
        ├── library.db            # SQLCipher 4, raw 32-byte key (kafkade-store)
        ├── library.db-journal    # SQLite's rollback journal, while a write runs
        └── library.db.kchk       # the shared key check (kafkade-store)
```

SQLite's temporary storage stays in memory on every connection (kafkade-store,
since v0.2.2; FR-016). kora writes nothing inside the library's folder itself:
every name there is kafkade-store's, including the leftovers it may leave while
creating or writing a key check, which it removes itself (vault format). kora
knows those names only through `LibraryPaths` (R50).

### Library folder

| Field | Rule |
| --- | --- |
| `path` | `Application Support/kora/libraries/<library_id hex>/`; created only by a create step, under the library lock, and synced into `libraries/` before any key item is saved |
| `entries` | Each name is sorted by kafkade-store's `LibraryPaths` for `path/library.db` (R50): a **library file** is the file name of `database()`, `journal()`, `log()`, `log_index()` or `key_check()`; a **leftover** is a name for which `leftover(name)` is `Some`; anything else is **other**, refused as `UnexpectedFiles`. kora's libraries never have a log or an index; table B refuses them (`NotKoraLibrary`) |
| `local_record` | The folder itself, beside a `creating` pointer, is kora's record that this device began a creation and hasn't finished it: it is made before the key item is saved and device backups exclude it, so a pointer restored from a backup never has it (Q9, R49). Revision 1's creation marker file, `kora-creating`, is withdrawn |
| `protection` | `completeUntilFirstUserAuthentication` on every entry on an iOS device (ADR-014); unreported and accepted on the Mac; unreported on the Simulator, accepted there and recorded as "class unreported", never device evidence |
| `excluded_from_backup` | True for the folder and every entry, on every platform; checked at every launch |

### Library pointer

A UTF-8 text file, written beside, synced, renamed into place and its folder
synced, always under the library lock. Rust makes and reads its bytes; Swift
only moves them.

```text
kora-library-pointer 1
<library_id as 32 lowercase hexadecimal characters>
creating | created
[notice started-again]
```

| Field | Rule |
| --- | --- |
| `marker` | `kora-library-pointer`; anything else is unreadable |
| `version` | `1`. A higher version is "made by a newer kora" (FR-010) |
| `library_id` | From `kafkade_crypt::LibraryId::generate`; never reused for another library. Not a secret, but correlatable (R13) |
| `state` | `creating` from the first create step, synced before the folder is made and the key item is saved; `created` once the library is at its path, migrated and its key check matching, made durable (written beside, synced, renamed, folder synced) before the library is handed to the app (R40) |
| `notice` | Optional fourth line `notice started-again`, written when starting again and removed only after the listener dismisses the notice |
| `backup` | Deliberately in device backups, so a new device can say why it starts again |

Anything else, including extra or missing lines, is unreadable and refused;
kora never rewrites a pointer it can't read.

### Library lock

| Field | Rule |
| --- | --- |
| `path` | `Application Support/kora/library.lock`, empty, created if missing |
| `mode` | `flock(LOCK_EX)`; not granted within 5 seconds is `Busy` |
| `held_until` | From before the first fact is read for as long as this process has the library: released when a refusal is shown, when waiting for unlock, when the library is closed, or by the system when the process ends (R24) |

### Database key item

| Field | Rule |
| --- | --- |
| `name` | `database.<library_id hex>` (vault format) |
| `service` | `kora.library`; the Debug UI test fixture uses `kora.library.uitest` only |
| `access_group` | From the Info.plist key `KoraKeychainAccessGroup`; missing or empty is `NoAccessGroup` |
| `availability` | `.afterFirstUnlock`, that is `AfterFirstUnlockThisDeviceOnly` (ADR-014) |
| `face_id` | `.none` (D2 A) |
| `synchronizable` | Never (FR-014); a device-only item, restored by the system only to the same device |
| `length` | Exactly 32 bytes; anything else is `KeyUnreadable` |
| `replacing` | Always `false` when saving; `alreadyExists` is `KeyExists` |

### UI test fixture (Debug only)

| Field | Rule |
| --- | --- |
| `folder` | `Application Support/kora-uitest/`, laid out like `kora/` |
| `service` | `kora.library.uitest` |
| `reset` | Only with the launch argument `--kora-ui-test-reset`, and only after checking `folder` and `service` are the test ones; relaunches keep the fixture (R16) |
| `rendezvous` | Only in builds with `kora-store`'s `write-rendezvous` feature (Debug, through `kora-ffi`'s `fault-injection`), and only when armed by the launch argument `--kora-ui-test-arm-pause`: the next commit whose batch writes a show titled `KORA-UITEST-PAUSE` (a refresh of that show, or an import of the OPML fixture holding it) first finalizes its statements and calls rusqlite's `Connection::cache_flush()` so SQLite writes the changed pages to the database file, then pauses inside its transaction, once; `ui_test_write_paused()` then returns `Ok(true)`. The journal must then be rolled back at the next open (R27, R31, R39) |

## Database schema, migration set `kora-library`

Step 1, `initial_schema`, creates the tables below. The step number is kora's
data version. Spec 004's names are used where they exist. IDs are 16-byte
`BLOB`s with `CHECK (length(id) = 16)`; counters, positions and durations are
`INTEGER`s checked to be at least 0, and values above `i64::MAX` are refused as
`Rejected` before writing. Foreign keys are on for the connection.

### `library`

| Column | Rule |
| --- | --- |
| `id` | Primary key, `CHECK (id = 1)`: exactly one row, made by step 1 |
| `counter` | The last committed counter, 0 at first; set by every change, including `Subscribe` and `Unsubscribe` |

### `show`

| Column | From `Show` | Rule |
| --- | --- | --- |
| `id` | `id` | Primary key |
| `title`, `folded_title` | `title`; `fold(title)` | `folded_title` may be `NULL` only after a migration clears it; opening fills it |
| `description` | `description` | |
| `address` | `address`, its canonical text | Parsed back with `FeedAddress::parse`, which must round-trip (tested) |
| `podcast_guid` | `podcast_guid` | Nullable |
| `refresh_state`, `refresh_reason`, `refresh_status` | `last_refresh` | Codes below; reason and status only for a failure |

### `show_address`

`show` (references `show`, `ON DELETE CASCADE`), `position` (0 for the current
address, then 1, 2 … for `previous_addresses` in order), `address`. Primary key
`(show, position)`.

### `feed_key`

`key` (the address's `equivalence_key`, primary key), `show` (references `show`,
`ON DELETE CASCADE`). One row per distinct key per show, so two shows can't share
an equivalent current or previous address (guarantee 5), while one show may hold
equivalent ones.

### `episode`

| Column | From `Episode` | Rule |
| --- | --- | --- |
| `id` | `id` | Primary key |
| `show` | `show` | References `show`, `ON DELETE RESTRICT`; never changes (checked). *Proposed in Revision 5*: changes only when a show join moves the absorbed show's episodes to the survivor, in the same transaction (spec 007) |
| `title`, `folded_title` | `title`; `fold(title)` | As for shows |
| `published`, `duration_secs` | the same | Nullable |
| `audio` | `audio`, canonical text | |
| `publisher_id`, `enclosure`, `normalized_title`, `published_day` | `keys` (ADR-009) | `enclosure` as canonical text |
| `in_feed`, `feed_order` | the same | |

Index on `(show)`.

### `chapter`

| Column | From `Chapter` (`kora-feed`) | Rule |
| --- | --- | --- |
| `episode` | the episode | References `episode`, `ON DELETE CASCADE` |
| `position` | index in `Episode.chapters` | From 0, in order; primary key `(episode, position)` |
| `title` | `title` | `TEXT NOT NULL`, may be empty |
| `start_ms` | `start_ms` (`u64`) | `NOT NULL`, from 0 to `i64::MAX`; larger is `Rejected` |
| `end_ms` | `end_ms` (`Option<u64>`) | Nullable; from 0 to `i64::MAX` when set |
| `url` | `url` (`Option<String>`) | Nullable text, stored as given |

Replaced whole when its episode is written.

### `listening`

`episode` (primary key, references `episode`, `ON DELETE CASCADE`), then
`seek_counter`, `seek_ms`, `furthest_counter`, `furthest_ms`, `played_counter`,
`played`. Each counter and its value are both set or both `NULL` (checked). An
absent row is the default state.

### `queue_entry`

`episode` (primary key, references `episode`, `ON DELETE CASCADE`), then
`member_counter`, `member`, `index_counter`, `index_text`, paired the same way.
As in `MemoryStore`, any operation on an episode leaves a row, possibly with
both pairs `NULL`. Index on `(member, index_text, episode)` for `queue()`.

### `identity_join` (proposed in Revision 5)

From spec 007 ([data-model.md § Saved library](../007-cross-device-identity/data-model.md#saved-library-spec-006-migration-step-1-r7)):
every identity a join replaced, and its survivor.

| Column | Rule |
| --- | --- |
| `replaced` | Primary key, 16 bytes; never the id of a row in `show` or `episode` |
| `survivor` | 16 bytes; lowered when a later join lowers it, so a lookup is one step |
| `kind` | `1` show, `2` episode; never changes meaning |

Applying a join is one transaction: the absorbed show's `show_address` and
`feed_key` rows and its episodes move to the survivor; an absorbed episode's
`listening` and `queue_entry` rows combine with the survivor's by ADR-013's
rules; `identity_join` rows are added or lowered; the absorbed row is deleted.

### Codes

Stored numbers never change meaning; a new one takes the next free number.

| `refresh_state` | Meaning |
| --- | --- |
| 0 | `NeverRead` |
| 1 | `Succeeded` |
| 2 | `Failed(reason)` |

| `refresh_reason` | `FailureReason` |
| --- | --- |
| 1 | `Offline` |
| 2 | `Unreachable` |
| 3 | `TimedOut` |
| 4 | `HttpStatus` (status in `refresh_status`) |
| 5 | `TooLarge` |
| 6 | `TooManyRedirects` |
| 7 | `Malformed` |
| 8 | `Unsupported` |
| 9 | `Encoding` |

### Not stored in this feature

The operation log and the unsubscribe marker that sync needs (ADR-013) come with
sync (#83), as a later migration step ([research R4](research.md#r4-koras-schema-and-the-seven-guarantees)).

## Commit

Revised by plan Revision 1 (R14, R25): the same checks and order as
`MemoryStore`. `commit(batch)` runs in one `IMMEDIATE` transaction:

0. **Normalize**: reduce `write_shows` and `write_episodes` to the last write per
   id, as `MemoryStore` does; everything below uses the reduced lists.
1. **Check, before writing**: each change's counter follows `library.counter`
   in order; every show and episode to delete exists; nothing is both written and
   deleted; no written episode changes show; a written episode's show exists
   after the batch and isn't deleted; a deleted show keeps no episode that isn't
   also deleted. `Subscribe` needs its show after the batch; `Unsubscribe`
   needs nothing; an episode operation needs its episode after the batch.
   Any failure is `Rejected`.
2. **Delete** episodes (cascading their `chapter`, `listening` and
   `queue_entry` rows), then shows (cascading `show_address` and `feed_key`).
3. **Write shows**: remove the `feed_key` rows of every written show, then write
   each show, its `show_address` rows, and one `feed_key` row per distinct key
   per show. Because every replaced key is removed before any is inserted, a
   primary-key conflict means two shows share an equivalent address in the final
   state: `Rejected`, in any write order.
4. **Write episodes** with their chapters replaced whole.
5. **Apply changes in order**: an episode operation reads that episode's
   `listening` and `queue_entry` rows (defaults when absent), applies
   `kora_library::change::apply`, and writes both back, so an operation on an
   episode always leaves a `queue_entry` row, as in `MemoryStore`.
   `Subscribe` and `Unsubscribe` change no row but the counter. Every change
   sets `library.counter`.
6. **Commit**. A constraint failure anywhere is `Rejected`, rolled back, and the
   store stays open; any other SQLite error, or a panic while the mutex is held,
   rolls back and closes the store.

## Values that cross to Swift

Revised by plan Revision 1 (R17). The authoritative interface is
[contracts/library-boundary.md](contracts/library-boundary.md); these are its
constrained values. None holds a key, path or content, except where a field says
so.

### PointerRead

| Field | Rule |
| --- | --- |
| `kind` | `none`, `unreadable`, `newer`, `creating` or `created`, from `read_pointer(bytes)`; a read error from Swift is `unreadable` |
| `library_id` | 16 bytes, only for `creating` and `created` |
| `started_again` | True when the pointer carries `notice started-again` |

### LaunchFacts

Revised in Revision 2: no key is needed for any fact; the names are sorted in
Rust through `LibraryPaths` (R50).

| Field | Rule |
| --- | --- |
| `pointer` | A `PointerRead` |
| `libraries_entries` | Names in `libraries/`, or `unreadable`; missing folder is an empty list |
| `folder_entries` | Names in the library's folder, `absent`, or `unreadable`; Swift lists directory entries and opens no file. Rust sorts them into library files, leftovers and other (`Library folder.entries`) |
| `protection` | `held`, `not_held`, `unreadable` or `no_folder`, from `FolderProtection.check` (read-only) |
| `key` | `found`, `wrong_length`, `missing`, `not_available_now`, `failed`; never the key itself |

### LaunchStep

| Field | Rule |
| --- | --- |
| `kind` | `create_first`, `continue_creating`, `start_again`, `open`, `wait_for_unlock` or `refuse` (contracts/launch.md table A) |
| `library_id` | For `continue_creating` and `open`: the pointer's id. `create_first` and `start_again` carry none; Swift asks `new_library_id()` |
| `make_key` | For `continue_creating`: true only when `LaunchFacts.key` is `missing` (row 19); false means reuse the saved key (row 18) |
| `mark_created` | For `open`: true when the pointer says `creating` (row 16) |
| `remove_empty_folder` | For `start_again`: the old id's folder, removed under the lock only if it is empty |
| `refusal` | For `refuse`: a `Refusal.category` |

`plan_launch` is pure: the same facts give the same step. Revision 1's `mode`
(`ordinary` or `resume_creation`) and `remove_creation_marker` are withdrawn in
Revision 2: a library at the path is always migrated, and there is no marker
(R47, R49).

### Inspection, as kora reads it

Not a value that crosses to Swift: `Library.create` and `Library.open` reduce
`kafkade_store::inspect`'s `Inspection` to table B of
[launch](contracts/launch.md#table-b-what-is-at-the-path) inside Rust and drop it
(R46).

| Field read | Used for |
| --- | --- |
| `present.any_library_file()` | B3 and B4: may `Library.create` create, including when it reuses a saved key (vault format; FR-004) |
| `present.log`, `present.log_index` | B2: refused; kora never makes them |
| `database` | B5 to B11: `Absent`, `NotAFile`, `NotEncrypted`, `DoesntOpen(…)`, `NeedsRepair(reason)` or `Readable(header)` |
| `header.journal` | B12: `WriteAhead` is refused |
| `header.standing(&SET)` | B13 to B16: only `Complete` and `PartWay` are kora's libraries |
| `key_check` | B10, B11, B15, B16: `Some(Matches)` allows a rollback; `Some(Unsupported)` is refused |

`Inspection`, `Database`, `Standing`, `RepairReason` and `CreateError` are
`#[non_exhaustive]`: a value this build doesn't know is `Failed`.

### Refusal

| Field | Rule |
| --- | --- |
| `category` | One of the categories in [contracts/refusals.md](contracts/refusals.md); carries no data |

### OpenFailure

Revised in round 3 (R29). What `Library.create`, `Library.open` and Swift's
create steps report.

| Field | Rule |
| --- | --- |
| `phase` | `refused` (decided before any write; nothing changed, except when `rolled_back`), `creation_failed` (a create step stopped, including opening a library `create` had just put at the path; the next launch decides again from the disk), or `maintenance_failed` (an accepted library; only the changes contracts/refusals.md § After maintenance began lists) |
| `category` | A `Refusal.category` |
| `rolled_back` | True only for a `refused` failure that came after SQLite's rollback of an interrupted write (table B row B11; the one exception to no-write refusals: `NewerKora`, `NotKoraLibrary` or `Failed`); the message then says the rollback happened (R42, R51) |

### OpenNotices

Returned by `Library.notices()`, then cleared.

| Field | Rule |
| --- | --- |
| `journal_repaired` | True only when `open` returned `repaired` (L13) |
| `key_check_repaired` | True only when `repair_key_check` returned `Ok(())`, after table B accepted the library (L10) |

### StartupNotice

| Field | Rule |
| --- | --- |
| `started_again` | From `PointerRead.started_again`; shown after the library opens, until dismissed; dismissal rewrites the pointer without the notice |

### StartupState

`KoraKit`'s `LibraryModel.startup`.

| Field | Rule |
| --- | --- |
| `phase` | `opening`, `waiting_for_unlock`, `failed(OpenFailure.phase, OpenFailure.category)` or `open` |
| `notices` | The `OpenNotices` and `StartupNotice` to show, once each |

```text
            ┌──────────── waiting for unlock ◀─┐
            ▼                                  │ key not available now
 launching ──▶ opening ──▶ open (with notices, if any)
                   │
                   └──▶ failed(phase, category) ── Try again ──▶ opening
```

`failed` never leads to an empty library: the only ways out are "Try again",
where offered, and closing kora (D3 A).
