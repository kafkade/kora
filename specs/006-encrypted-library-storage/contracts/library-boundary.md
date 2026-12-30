# Contract: Rust ↔ Swift for keys and opening

The one authoritative interface between `kora-ffi` and `KoraKit` for this feature
(plan Revision 1, [R17](../research.md#r17-one-interface-and-a-deterministic-planner-f5-f6-c4-c5-f12)).
It adds to spec 004's
[library boundary](../../004-podcast-library/contracts/library-boundary.md).
[launch.md](launch.md) and [data-model.md](../data-model.md#values-that-cross-to-swift)
use these names. Every export returns `Result`, as `apple.py`'s export check
requires of every generated function, method and constructor (round 3, R31).
Revision 2 (proposed 2026-12-29; not yet accepted) moves it to kafkade-core
v0.3.0: `Library.open` loses its mode, and both constructors inspect first
(R46, R47).

## Rust exports (`kora-ffi`)

| Export | Kind | Returns | Rules |
| --- | --- | --- | --- |
| `read_pointer(bytes)` | function | `Result<PointerRead, KoraError>` | Pure: bad bytes are `Ok` with `unreadable`; `Err` only from a caught panic |
| `pointer_bytes(library_id, state, started_again)` | function | `Result<Vec<u8>, KoraError>` | The only writer of the format; a wrong-length id is `Err` |
| `plan_launch(facts)` | function | `Result<LaunchStep, KoraError>` | Pure and deterministic over data-model.md `LaunchFacts`; makes no id or key; `Err` only from a caught panic |
| `new_library_id()` | function | 16 bytes | `kafkade_crypt::LibraryId::generate`; failure is `KoraError::RandomnessUnavailable`, shown as `NoRandomness` |
| `new_database_key()` | function | 32 bytes | `kafkade_crypt::DatabaseKey::generate`; the same failure. Rust keeps no copy |
| `Library.create(folder, key)` | constructor | `Library` | [Launch](launch.md#steps) create step 4: inspect, create with kora's set at its last step, and open a library `create` put at the path. data-model.md `OpenFailure`: `CreationFailed { category }` |
| `Library.open(folder, key)` | constructor | `Library` | [Launch](launch.md#steps) "Open": table B, then maintain. data-model.md `OpenFailure`: `Refused { category, rolled_back }` from the classify phase, `MaintenanceFailed { category }` from the maintain phase |
| `Library.notices()` | method | data-model.md `OpenNotices` | Then cleared |
| `Library.in_memory()` | constructor | `Library` | PR 2 only; removed in PR 3 |
| `ui_test_write_paused()` | function | `Result<bool, KoraError>` | Introduced in PR 3 with its Swift caller, which treats `Err` as not paused. Always exported so the bindings match in every build; constant `Ok(false)` unless `kora-store`'s `write-rendezvous` is built in (Debug only, through `fault-injection`), where it reports a commit paused at the rendezvous (data-model.md `UI test fixture.rendezvous`; R27) |

`OpenFailure` holds a phase, a category and `rolled_back` (R42), `KoraError` a
category only; neither holds text. Swift's create steps (pointer, folder, key save) report
`creation_failed` with their category, so every failure reaches `LibraryModel`
as data-model.md `OpenFailure.phase` and `OpenFailure.category`.

## The `Library` object's store

`Library` holds `Store`, an enum in `kora-ffi` that implements `LibraryStore` by
delegation: `Encrypted(EncryptedStore)` and `Memory(MemoryStore)`. In PR 2 both
are built, so `in_memory()` and the existing tests keep working; PR 2 also adds
`kora-store` to `kora-ffi`'s allow-list in `scripts/check-boundaries.py`, with
its regression test. From PR 3, `Memory` compiles only with `kora-ffi`'s
`memory-backend` feature: `kora-ffi`'s tests move to the encrypted backend in
temporary folders, which both workspace test runs build, and only the tests
needing `MemoryStore`'s fault stay, in `tests/memory_backend.rs`, behind
`memory-backend` (the all-features run). Two Rust-only constructors, never
exported: `Library::open_with_ids(folder, key, ids)` over the encrypted store in
every build, and `Library::memory_with_ids(ids)` only with `memory-backend`
(round 3, R30). The tests each Cargo run must run:

| Run | Tests |
| --- | --- |
| `cargo test --workspace --no-default-features --locked` and `--all-features` | `tests/library.rs`, all over the encrypted store: `preview_allocates_nothing` and `missing_randomness_changes_nothing` through `open_with_ids`; `add_list_and_remove`, `equivalent_address_is_already_present`, `ids_of_the_wrong_length_are_not_found`, `bad_input_changes_nothing`, the refresh tests, `private_addresses_are_marked`, `errors_carry_no_text`; `tests/launch.rs`; `tests/diagnostics.rs` |
| `--all-features` only | `tests/memory_backend.rs`: `a_fault_while_committing_closes_the_library`, through `memory_with_ids` and `fault-injection` |

`apple.py` builds neither Debug nor Release with `memory-backend`, and the check
of both final apps proves no `MemoryStore` is linked (round 2, R26;
[R19](../research.md#r19-backends-release-checks-and-evidence-gates-c2-f11-f9-b1-f10)).

## Keys across the boundary

- A key crosses as exactly 32 bytes: from `new_database_key()` to Swift, to be
  saved; and from Swift to `Library.create` or `Library.open`, once per attempt.
  The inspection that needs the key runs inside those calls, so it adds no
  crossing; `plan_launch` needs no key.
- Rust wraps the received bytes in a zeroizing owner before checking their
  length, so they are wiped on every path, error included; then copies them into
  a `DatabaseKey`. Each attempt still leaves one unzeroed `RustBuffer` and one
  Swift `Data` copy (pilot report P2).
- Swift keeps key `Data` only for the call that uses it: never in a property, a
  model, a retry or UI state.
- No key, id or path is in an error, `Debug`, `Display`, Swift `description`,
  mirror or log. Upstream and Foundation errors are reduced to categories at
  once and dropped.
- The folder path crosses as a `String`; Rust passes it to kafkade-store and
  keeps it only inside the store.

## KoraKit

| Type | Role |
| --- | --- |
| `LibraryLock` | Takes the library lock (data-model.md `Library lock`) and holds it while the process has the library; not granted in 5 seconds is `Busy` (R24) |
| `LibraryVault` | Runs [launch](launch.md) at startup and on Try again, under `LibraryLock`: gathers data-model.md `LaunchFacts` in stages (listing names, never opening a library file), follows each `LaunchStep`, writes the pointer (write beside, sync, rename, sync the folder), creates the folder and syncs `libraries/` before saving a key, retries `Busy` once, and hands the library to `LibraryModel` only after the pointer is durably `created` (R40). Holds no key after a call returns |
| `FolderProtection` | `check(folder)` read-only and `apply(folder)` over `FileProtector`, with the rules of data-model.md `Library folder.protection` and `Library folder.excluded_from_backup`; an empty or rootless inspection is `unreadable` (R18). Called only while this process holds no connection to the library: in the facts stage and create step 2 (R52). A protocol, so tests can fake it |
| `KeychainStore` | `SystemKeychain()` in the apps; `KafkadeTestSupport`'s double in `KoraKitTests` only |
| `KoraKitProbe` | A test-only executable target in `apple/KoraKit/Package.swift`, never a product: runs the real `LibraryLock` and `LibraryVault` against a given folder with a file-backed test Keychain, so `KoraKitTests` on the Mac can run two processes: first launch, start again and an idle or writing holder, and a holder that dies (D2, R24) |
| `LibraryItems` | Builds the item from data-model.md `Database key item` |
| `LibraryService` | Gains `init(library:)`; loses its in-memory `init()` in PR 3 |
| `LibraryModel` | Gains `startup`, a data-model.md `StartupState` |
| `KoraSheet`, `KoraCover` | Every sheet in `apple/Shared` goes through `KoraSheet`; on iPhone the root and every sheet use `coverWhenInactive { KoraCover() }`, and alerts that name library content are dismissed when the scene stops being active (FR-015, R18) |

Rules for Swift:

- Every Keychain save uses `replacing: false`. Outside the Debug UI test fixture
  (data-model.md `UI test fixture`), `KoraKit` deletes no key item or library file;
  erasing is #85's. Starting again removes only an empty folder, as
  `LaunchStep.remove_empty_folder` says.
- The only files written are the lock file, the pointer and the folder; kora
  writes nothing inside the folder itself (Revision 2, Q9);
  `apple.py`'s source check keeps forbidding preferences and other stores.
- No Face ID prompt (D2 A).

## Package and build changes

- `KoraKit/Package.swift`: `.package(url: "https://github.com/kafkade/kafkade-core", exact: "0.3.0")`;
  the Swift modules are unchanged from 0.2.2, but Rust and Swift take the same
  release;
  `KoraKit` depends on `KafkadeKeychain` and `KafkadeProtection`;
  `KoraKitTests` also on `KafkadeTestSupport`; `linkerSettings` add `Security` and
  `CoreFoundation`. `apple/KoraKit/Package.resolved` is tracked.
- `apple/project.yml`: both apps get `keychain-access-groups:
  $(AppIdentifierPrefix)$(KORA_BUNDLE_ID)` and the Info.plist key
  `KoraKeychainAccessGroup`. Unsigned builds are what CI and local checks use;
  the signed Mac path waits for the maintainer's team ID (Q4).
- `scripts/apple.py`: the export check covers the new exports; the Release check
  follows R19 as narrowed in round 2: for each Apple target and variant, the
  resolved features (`cargo tree -e features`) show no
  `bundled-sqlcipher-vendored-openssl`, `memory-backend` or (Release)
  `write-rendezvous`, and no `openssl-sys`, `openssl-src` or `kafkade-testkit`;
  the native link inputs reported by the build (`cargo build
  --message-format=json`, build-script `linked_libs`) name the `Security`
  framework and no `ssl` or `crypto` library; symbols in both final apps; Debug
  presence only for deliberate Debug hooks; positive fixtures for each forbidden
  feature, crate, link input and symbol; `test` runs `kafkade-scan`
  ([shared-checks.md](shared-checks.md)); the source check rejects raw
  `.sheet(` and `.fullScreenCover(` in `apple/Shared` outside `KoraSheet`.
