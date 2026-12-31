# kora-store

kora's encrypted library store ([spec 006](../../specs/006-encrypted-library-storage/spec.md),
[ADR-018](../../docs/adr/018-encrypted-library-store.md)): spec 004's
`LibraryStore` kept on the device in the shared
[kafkade vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library),
always encrypted. The iPhone and Mac apps keep their library in it through
`kora-ffi` (spec 006 PR 3).

## What it owns

- **The encrypted store.** `EncryptedStore` implements `LibraryStore` over one
  SQLCipher connection, with `MemoryStore`'s exact checks and order, and passes
  spec 004's conformance suite
  ([contracts/storage.md](../../specs/006-encrypted-library-storage/contracts/storage.md)).
  kora's schema is one migration set, `kora-library`, whose step number is kora's
  data version (`migrations/001_initial_schema.sql`). Step 1 is frozen: its
  fingerprint is pinned in `tests/schema.rs`, so a change is a new step. It
  holds `identity_join`, every identity a cross-device join replaced (spec 007,
  ADR-019), and an episode's show changes only in such a join; applying a join
  comes with sync (#83).
- **Launch decisions.** `plan_launch` is table A of
  [contracts/launch.md](../../specs/006-encrypted-library-storage/contracts/launch.md):
  a pure function from facts that need no key to the next step, refusing any
  combination it doesn't list. `EncryptedStore::create` and
  `EncryptedStore::open` are table B: they inspect the library's path, then
  create, open, roll back or refuse. Every failure is a category
  ([contracts/refusals.md](../../specs/006-encrypted-library-storage/contracts/refusals.md))
  with a phase, and holds no text.
- **The pointer.** `read_pointer` and `pointer_bytes` read and write the plain
  file that names the device's one library
  ([data-model.md](../../specs/006-encrypted-library-storage/data-model.md#library-pointer)).
  Swift moves its bytes; Rust makes and reads them.
- **Ids and keys.** `new_library_id` and `new_database_key` come from
  `kafkade-crypt`; `database_key` takes key bytes read from the device into memory
  that is wiped on every path. kora makes no key itself and keeps none.

## Rules

- **Every file operation is kafkade-store's**: `inspect`, `create` and `open` read
  and make every file and connection. This crate's sources open no file and
  reach no network or process; `scripts/check-boundaries.py` rejects any such
  access outside the `cfg(test)` folder `src/tests/`, and any mention of
  `temp_store`, which stays in memory as kafkade-store sets it.
- **Names only through kafkade-store**: the library's files and the store's
  leftovers are sorted with `LibraryPaths` and `Leftover`, never spelled.
- **One at a time**: creating, inspecting and opening run only under the
  caller's library lock (contracts/launch.md § The lock).
- **Provider by target**: SQLCipher on CommonCrypto on Apple targets; the system
  OpenSSL elsewhere, which only Linux tests use.
- **No text**: nothing logs; errors and `Debug` hold no path, key, id or content.
- **The UI tests' stopped write** is the opt-in `write-rendezvous` feature,
  which only `kora-ffi`'s `fault-injection` enables (Debug builds): armed by a
  launch argument, it pauses one commit inside its transaction after its pages
  reach the file. No Release build contains it (`scripts/check-boundaries.py`,
  `scripts/apple.py`).

## Tests

`cargo test -p kora-store --locked` runs the conformance suite over the encrypted
store (`src/tests/conformance.rs`), parity with `MemoryStore`, round trips,
reopening, 1,000 generated sequences, the pointer format, table A, table B and
the refusal table from real libraries made with made-up keys, failure phases,
repairs, a busy library, two first launches at once, the scans (C1, C2) and the
interruption checks (C3, C4). The evidence run for SC-002:

```sh
KAFKADE_TESTKIT_RUNS=128 cargo test -p kora-store --locked --lib shared_checks::changes -- --show-output
```

Steps inside kafkade-store are its own tests'.
