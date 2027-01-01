# Contract: the library's lease

How kora holds kafkade-core's lease (vault format "Inspecting", rows L32–L38;
D1 A). It amends spec 006's
[contracts/launch.md](../../006-encrypted-library-storage/contracts/launch.md);
everything there not named here stays.

## Order

1. Swift takes kora's own lock, as now ("The lock"), before reading anything.
2. Swift reads the facts and Rust plans the launch (tables A), as now.
3. For **create** or **open**, `kora-store` takes the library's lease
   exclusively, waiting up to 5 seconds, before its first inspection.
4. Holding it, `kora-store` inspects, creates or opens, rolls back if table B
   says so, repairs the key check, migrates and fills folded titles.
5. It drops the exclusive lease and takes it shared, waiting up to 5 seconds.
   Nothing is written between the two.
6. `EncryptedStore` keeps the shared lease until it is dropped. Swift keeps its
   lock for as long as the process has the library, as now.

## Results

| Case | Result | Files |
| --- | --- | --- |
| Another holder keeps it past the wait, at step 3 | `Busy` (creation: `CreationFailed` phase, as today's busy) | At most the empty lease file is created |
| Another holder keeps it past the wait, at step 5 | `Busy` in the maintenance phase; the library is closed | Whatever step 4 already did (a completed repair or migration), as a stop there would |
| The folder is missing (L36) | As before the lease: opening is `LibraryMissing`, creating `Failed` | Nothing |
| The lease's file can't be created: full disk or read-only | `CantWrite` | Nothing |
| Any other file error | `Failed` | Nothing |
| Any refusal after the lease is taken | That refusal | At most the empty lease file is created; nothing else changes |
| The process ends while holding it (L34) | The lease is free at the next launch | Nothing to clean up |

## Names

The lease's file, `library.db.lease`, is the store's name (L35, L37). kora's
launch never counts it as a library file, a leftover or an unexpected file, and
never removes it. It holds nothing and is protected and excluded from backups
like the folder's other files.

## Removing a library's folder

When kora starts again (launch rows A15 and A21) over an old library folder that
holds nothing but the lease's file, Swift takes `hold_library_folder(folder)`,
which holds the lease exclusively, removes `lease_file_name()` and the empty
folder, then drops the hold (plan Revision 2). A hold that isn't taken, or a
removal that fails, is `CreationFailed`; nothing else changes.

## Never

- Two leases on one path in one process (the second would wait for the first).
- Taking the lease instead of kora's own lock.
- Writing to the library without holding the lease.
