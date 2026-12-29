# Contract: `kora-ffi` boundary

The interface the Apple apps call. It is declared in Rust with UniFFI
procedural macros (namespace `kora_ffi`), and the Swift side is generated from
it ([research R1](../research.md#r1-binding-generation-d1)). Types are defined
in [data-model.md](../data-model.md).

> **Amended by spec 004** ([ADR-017](../../../docs/adr/017-library-core-and-storage-boundary.md),
> D7): one export, the `Library` object, now holds state, under the rules in
> [spec 004's library boundary](../../004-podcast-library/contracts/library-boundary.md);
> and `prepare_preview` now accepts plain `http` addresses, retrieving their
> `https` form with `was_insecure` set, so `AddressNotHttps` is gone. The rules
> and table below are kept as spec 002 accepted them.

## Rules for every export

1. Every exported function returns `Result<T, KoraError>`, so its Swift form
   `throws`. `scripts/apple.py` rejects generated Swift that has a
   non-throwing exported function or method.
2. Exports are stateless: no globals besides the one-time silent panic hook,
   no handles, no callbacks, no async. A fault cannot corrupt state for the
   next call.
3. Errors and records never contain source text except the preview fields
   listed in the data model. Addresses cross only in `PreviewRequest.url`.
4. No I/O, logging, clock or randomness, as in `kora-feed`. `kora-ffi` maps
   types only; podcast rules stay in `kora-feed`.
5. A new export needs a calling journey in the same change (ADR-007: no
   unused FFI). OPML and reconciliation are exported when #86 and #78 use them.

## Functions

### `prepare_preview(address: String) -> Result<PreviewRequest, KoraError>`

Trims and checks an entered address with `FeedAddress::parse`, then requires
the `https` scheme.

| Input | Result |
| --- | --- |
| `https://example.com/feed.xml` | `Ok { url: "https://example.com/feed.xml", is_private: false }` |
| `https://example.com/feed` with leading and trailing spaces | `Ok`, trimmed |
| `feed://example.com/rss` | `Err(AddressNotHttps)`: `kora-feed` maps `feed://` to `http://` |
| `http://example.com/feed` | `Err(AddressNotHttps)` |
| `https://example.com/feed?token=abc123def456ghi789` | `Ok { is_private: true }` |
| `""` or spaces | `Err(AddressEmpty)` |
| `not a url` | `Err(AddressMalformed)` |
| `ftp://example.com/feed` | `Err(AddressUnsupportedScheme)` |
| `https://` | `Err(AddressMissingHost)` |

Links with a podcast scheme (`feed://`, `itpc://`, `pcast://`, `podcast://`)
become `http` in `kora-feed`, so the preview refuses them with
`AddressNotHttps`; its message asks for an `https://` address. Upgrading them
to `https` automatically belongs with the plain-`http` decision (#78, #80).

### `read_feed_preview(bytes: Vec<u8>) -> Result<FeedPreview, KoraError>`

Parses RSS 2.0 or Atom with `parse_feed_bytes` and keeps the preview fields.

- Every `kora-feed` fixture that parses there gives the same title, episode
  count and per-episode title, date and duration here.
- `FeedError` variants map as in the data model.
- With the `fault-injection` feature, exactly the bytes
  `kora:fault-injection:panic` cause a panic before parsing. Without the
  feature, the same bytes are just malformed input.

## Swift wrapper (`KoraKit`)

App code uses these instead of the generated functions:

```swift
public enum KoraBoundary {
    public static func prepare(address: String) -> Result<FeedRequest, PreviewFailure>
    public static func readPreview(_ data: Data) -> Result<FeedPreview, PreviewFailure>
}
```

- Both catch every error the generated functions throw and map them to
  `PreviewFailure` as in the data model. A `rustPanic` becomes
  `.internalFault`; its message is dropped.
- They never trap: there is no `try!` or forced unwrap on boundary results.

## Build features

| Feature | Purpose | Used by |
| --- | --- | --- |
| `bindgen` | Enables `uniffi/cli` for the `uniffi-bindgen` binary | `scripts/apple.py` binding generation |
| `fault-injection` | Compiles the panic sentinel (R3) | Debug libraries and all tests; never Release |

`cargo test --workspace --all-features` enables both; that only affects Rust
tests on the host.
