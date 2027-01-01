# Data model: Adopt kafkade-core v0.4.0

Nothing saved changes: the vault format stays version 0, kora's schema and data
version 1 stay, and so do the pointer, the key item and the library's files
([spec 006 data-model.md](../006-encrypted-library-storage/data-model.md)). This
file lists only what this feature adds or changes around them.

## Lease (D1 A)

The vault format's hold on one library's path, across processes on one device
([contracts/lease.md](contracts/lease.md)).

| Field | Value |
| --- | --- |
| `file` | `library.db.lease`, beside `library.db` in the library's folder; empty; created by the first taker, never removed |
| `mode` | `exclusive` while kora inspects, creates, rolls back, repairs the key check, migrates or fills folded titles; `shared` while `EncryptedStore` is open |
| `wait` | 5 seconds for each taking, as kora's own lock |
| `holder` | `kora-store`; held by `EncryptedStore` for its life once open |
| `released` | when `EncryptedStore` is dropped, or the process ends for any reason |

**Rules**:

- Taken only inside kora's own lock (spec 006 contracts/launch.md "The lock"),
  never instead of it.
- One lease per path per process: the switch from exclusive to shared is drop,
  then take; nothing is written in between.
- A taking that fails changes nothing but, at most, creating the empty file.

## Library folder entries (changed)

Spec 006's `Library folder.entries`, sorted by `LibraryPaths::kind`:

| Kind | Counts as |
| --- | --- |
| `LibraryFile` | a library file (as now) |
| `Leftover` | a leftover (as now) |
| `Lease` | nothing: never a library file, a leftover or an unexpected file |
| `Other` | an unexpected file: row A7 refuses `UnexpectedFiles` (as now) |

The lease's file is checked for protection and backup exclusion like every other
entry (`FolderProtection.evaluate`), on every launch.

## Storage failure category (changed source, same categories)

| From | Category |
| --- | --- |
| `OpenError::Busy`, `StoreError::Busy { .. }`, `LeaseError::Busy` | `Busy` |
| `SqliteFailure::code()` busy or locked | `Busy` |
| `SqliteFailure::code()` full or read-only; `StoreError::ReadOnly` | `CantWrite` |
| `LeaseError::File(kind)` | as `file_error(kind)`: full or read-only filesystem is `CantWrite`, else `Failed`; except a missing folder when opening, `LibraryMissing`, as before the lease |
| any other code, or a variant this build doesn't know | `Failed` |

Unchanged rows of spec 006's mapping (`OpenError` variants such as
`ProbablyDamaged`, `NotEncrypted`) stay as they are.

## Decision after a rollback (D2 A)

Table B's B11 row changes how, not what:

| Step | Today | After |
| --- | --- | --- |
| Roll back | `open(…, AllowIfKeyCheckMatches)`, then drop | the same `open`, kept |
| Decide | inspect again; B12–B16 over the new inspection | B12–B16 over `opened.header` and `opened.key_check` |
| Accept | open again with `Repair::Refuse`, then maintain | maintain the kept `Opened` |
| Refuse | `rolled_back` set; the rollback is the only change | the same |

## Keychain store (changed interface)

Every `KeychainStore` kora defines answers `exists(item)` (`exists`, `missing`,
`notAvailableNow`, `failed`) and `list(service:accessGroup:)` (sorted names,
`notAvailableNow`, `failed`), reading no item bytes and never prompting. kora's
launch uses neither (D3 A). The key item's settings are unchanged; `FaceID.none`
is now `FaceID.notRequired`.

## Pilot entry (changed record)

Each entry in `specs/006-encrypted-library-storage/pilot-report.md` gains a
v0.4.0 status and, where this feature retires it, what replaced kora's own way
round (research R11).
