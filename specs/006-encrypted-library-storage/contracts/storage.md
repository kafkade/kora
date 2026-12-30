# Contract: the encrypted store on kafkade-store

`EncryptedStore`, in the new crate `kora-store`, is the second implementation of
spec 004's [storage boundary](../../004-podcast-library/contracts/storage.md) and
keeps every one of its seven guarantees. This contract adds only what saving
needs. Revised by plan Revision 1 (R14, R17, R20) and round 2 (R21, R25, R27). Names are planned; the guarantees and rules are the contract.

## Operations

| Operation | Does | Returns |
| --- | --- | --- |
| `EncryptedStore::create(folder, key)` | kafkade-store's `create` at `folder/library.db` (it returns `kafkade_store::Library`, no notices), then the migration set | The store, or `OpenFailure` `creation_failed` with a category |
| `EncryptedStore::open(folder, key, mode)` | [Launch](launch.md#steps) "Open", `mode` `ordinary` or `resume_creation` (round 4): classify (`open` with `Repair::Refuse`, the journal mode, `MigrationSet::progress`; the repair open only after `NeedsRepair`), then maintain (a matching key check first, then migration and folded-title fill) | The store and its `OpenNotices`, or `OpenFailure`: `refused` from classify (nothing written) or `maintenance_failed` from maintain ([what may have changed](refusals.md#after-maintenance-began)) |
| Every `LibraryStore` query and `commit` | As spec 004's contract | As spec 004's contract |

- **App id**: `kafkade_crypt::AppId::new("kora")`, used for the key check.
- **Provider**: `Provider::CommonCrypto` on Apple targets, `Provider::OpenSsl`
  elsewhere (Linux tests only; [research R3](../research.md#r3-sqlcipher-and-its-crypto-provider)).
- **Folder**: must exist, protected and excluded, before `create`; kafkade-store
  makes nothing outside it, and kora-store makes nothing at all itself.
- **Library id**: not needed here. Swift names the folder and the key item
  after it; the key check binds the key to the app.

## Guarantees, as kept here

| Spec 004 guarantee | How `EncryptedStore` keeps it |
| --- | --- |
| 1. All or nothing | One `IMMEDIATE` transaction per `commit`; any error rolls back. Across an abrupt stop, SQLite's rollback journal (C3) |
| 2. Readable at once | One connection; a commit is visible to the next query |
| 3. Counters only rise | Checked against `library.counter` inside the transaction |
| 4. Whole references | Foreign keys, and the same batch checks as `MemoryStore` ([data-model.md § Commit](../data-model.md#commit)): `Subscribe` needs its show afterwards, `Unsubscribe` needs nothing, episode operations need their episode afterwards |
| 5. Unique feeds | `feed_key`'s primary key, checked against the final state: writes reduced to the last per id, then every written show's keys removed before any is inserted |
| 6. Closed failure | Any SQLite error other than a constraint, any failed read, or a panic while the connection's mutex is held, closes the store: every later call is `Unavailable`. Reopening kora runs [launch](launch.md) again |
| 7. No text in errors | `StoreError` unchanged; SQLite's messages are never kept |

A failed check or constraint is `Rejected` and the store stays open. Disk full
during a commit rolls back and closes the store (Q8); the library opens again at
the next launch.

## Rules

- **Through kafkade-store only**: `kora-store` opens no connection and touches no
  file itself; `kafkade_store::create` and `open` make every connection, and
  `scripts/check-boundaries.py` rejects file, network and process access in its
  sources outside `src/tests/`.
- **Temporary storage**: never changed (FR-016). A test reads `PRAGMA temp_store`
  on the open store and expects memory.
- **Same rules as `MemoryStore`**: listener operations are applied with
  `kora_library::change::apply`; titles are folded with
  `kora_library::search::fold`; ordering of `queue()` and `search()` is the
  trait's.
- **No logs, no text**: nothing is logged; `Debug` for the store prints no path,
  key or content.
- **Test-only code**: the `cfg(test)` module `src/tests/` holds the conformance
  run, with the store's own fault for the closed-failure test, and the shared
  checks. One feature, `write-rendezvous`, exists for the Debug app's UI tests
  only: enabled only through `kora-ffi`'s `fault-injection`, and once armed, it
  pauses the next commit whose batch writes a show titled `KORA-UITEST-PAUSE`,
  once, inside its transaction
  (data-model.md `UI test fixture.rendezvous`); the guard rejects any other way
  to enable it, and the Release check proves its code absent. Nothing test-only is
  behind a feature, so no app build can enable it.

## Conformance

- The suite moves, unchanged, into `kora-library`'s opt-in `conformance` module
  ([research R1](../research.md#r1-where-the-encrypted-store-lives)).
  `kora-store` runs it with a fresh library in a new temporary folder per test,
  and a fault that panics inside `commit` while the connection's mutex is held.
- Beyond the suite: reopening after every kind of change compares contents
  before and after (SC-001); the refusal table; the shared checks
  ([shared-checks.md](shared-checks.md)); a round-trip of every address form and
  every stored code; `mixed_batch_matches_memory_store` (an `Unsubscribe` with its
  show's deletion and other operations) and `feed_key_reassignment_in_any_order`
  (an address moved between two shows, written in both orders) and
  `repeated_show_write_uses_the_last` (show A written twice, its first address
  claimed by show B), each compared with `MemoryStore` on the same batch;
  `incoming_wal_vault_is_refused_unchanged`; the maintenance fault tests of
  [refusals](refusals.md#after-maintenance-began); and spec 004's generated sequences, whose generator and model
  move into the same `conformance` module, with 1,000 seeds instead of
  `MemoryStore`'s 10,000, compared after every action and after reopening.
