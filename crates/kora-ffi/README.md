# kora-ffi

The boundary between kora's shared Rust core and the native iPhone and Mac
apps, generated with [UniFFI](https://mozilla.github.io/uniffi-rs/)
([ADR-010](../../docs/adr/010-apple-app-foundation.md)). It maps types only;
podcast rules live in [`kora-feed`](../kora-feed/README.md).

## Exports

| Function | Does |
| --- | --- |
| `prepare_preview(address)` | Checks an entered feed address with `kora-feed` and requires `https` |
| `read_feed_preview(bytes)` | Reads RSS 2.0 or Atom bytes into a show title and episode titles, dates and durations |

The full contract is
[specs/002-apple-foundation/contracts/kora-ffi.md](../../specs/002-apple-foundation/contracts/kora-ffi.md).

## Rules for every export

- It returns `Result<_, KoraError>`, so its Swift form throws. UniFFI only turns
  a Rust panic into a Swift error for throwing calls; `scripts/apple.py build`
  rejects generated Swift with a non-throwing export.
- It holds no state between calls, so a panic cannot leave anything broken for
  the next call. Panics unwind; the boundary guard rejects `panic = "abort"`.
- Errors carry no text, and a silent panic hook keeps panic messages, which may
  quote input, out of standard error.
- No I/O, logging, clock or randomness.
- A new export arrives with the app journey that calls it (ADR-007).

## Features

| Feature | Purpose |
| --- | --- |
| `bindgen` | Builds the `uniffi-bindgen` binary that generates the Swift bindings |
| `fault-injection` | Makes `read_feed_preview` panic on the bytes `kora:fault-injection:panic`, to prove panic safety. Debug libraries and tests only; never Release |

## Swift bindings

`python3 scripts/apple.py build` generates the Swift bindings, C header and
module map into `apple/KoraKit` on every build. They are ignored by Git; never
edit or commit them.
