# kora-ffi

The boundary between kora's shared Rust core and the native iPhone and Mac
apps, generated with [UniFFI](https://mozilla.github.io/uniffi-rs/)
([ADR-010](../../docs/adr/010-apple-app-foundation.md)). It maps types only;
podcast rules live in [`kora-feed`](../kora-feed/README.md) and
[`kora-library`](../kora-library/README.md), and the encrypted library in
[`kora-store`](../kora-store/README.md).

## Exports

| Function | Does |
| --- | --- |
| `prepare_preview(address)` | Checks an entered feed address with `kora-feed`; a plain `http` address is retrieved as its `https` form, with `was_insecure` set |
| `read_feed_preview(bytes)` | Reads RSS 2.0 or Atom bytes into a show title and episode titles, dates and durations |
| `Library` | The listener's library: add, list and remove shows, list episodes, and refresh |
| `Library.in_memory()` | A library held in memory only, forgotten when kora closes. The apps still start this way; removed when they open the encrypted library (spec 006 PR 3) |
| `Library.create(folder, key)`, `Library.open(folder, key)` | Make or open the encrypted library in a folder with its 32-byte key; a failure is an `OpenFailure`: its phase and category |
| `Library.notices()` | What opening did that the listener is told once (a repaired journal or key check); then cleared |
| `read_pointer(bytes)`, `pointer_bytes(id, state, started_again)` | Read and write the plain pointer that names the device's library |
| `plan_launch(facts)` | Table A of spec 006's launch: the step to take, from facts that need no key |
| `library_folder_name(id)` | A library folder's name, so Swift never spells it |
| `new_library_id()`, `new_database_key()` | 16 and 32 random bytes from `kafkade-crypt`; Rust keeps no copy of the key |

The contracts are
[specs/002-apple-foundation/contracts/kora-ffi.md](../../specs/002-apple-foundation/contracts/kora-ffi.md);
for `Library`,
[specs/004-podcast-library/contracts/library-boundary.md](../../specs/004-podcast-library/contracts/library-boundary.md);
and for the encrypted library,
[specs/006-encrypted-library-storage/contracts/library-boundary.md](../../specs/006-encrypted-library-storage/contracts/library-boundary.md).
Progress, seek, stop, finish and start are not exported until the player (#79)
calls them.

## Rules for every export

- It returns `Result<_, KoraError>` (`OpenFailure` for `Library.create` and
  `Library.open`), so its Swift form throws. UniFFI only turns
  a Rust panic into a Swift error for throwing calls; `scripts/apple.py build`
  rejects generated Swift with a non-throwing function, method or constructor.
- The free functions hold no state between calls. `Library`, the one stateful
  export, plans each change before committing it: a panic while planning
  changes nothing, and a panic while committing makes every later call return
  `LibraryUnavailable` ([ADR-017](../../docs/adr/017-library-core-and-storage-boundary.md)).
  Panics unwind; the boundary guard rejects `panic = "abort"`.
- Errors carry no text, and a silent panic hook keeps panic messages, which may
  quote input, out of standard error. No error or `Debug` text holds a key,
  library id or path.
- No I/O, logging or clock of its own. `Library.create` and `Library.open` hand
  a folder path to `kora-store`, whose files only kafkade-store opens. New show
  and episode IDs are 16 bytes from `getrandom`; if none is available, the call
  returns `RandomnessUnavailable` and changes nothing.
- A new export arrives with the app journey that calls it (ADR-007).

## Features

| Feature | Purpose |
| --- | --- |
| `bindgen` | Builds the `uniffi-bindgen` binary that generates the Swift bindings |
| `fault-injection` | Makes `read_feed_preview` panic on the bytes `kora:fault-injection:panic`, to prove panic safety. Debug libraries and tests only; never Release |

`kora-library`'s own `fault-injection` feature is enabled only for this crate's
tests, as a dev-dependency, so no app build contains it (spec 004 plan,
Revision 2); `scripts/check-boundaries.py` and `scripts/apple.py`'s Release
check enforce that.

## Swift bindings

`python3 scripts/apple.py build` generates the Swift bindings, C header and
module map into `apple/KoraKit` on every build. They are ignored by Git; never
edit or commit them.
