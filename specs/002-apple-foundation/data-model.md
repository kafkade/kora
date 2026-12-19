# Data model: Native Apple foundation

Nothing in this feature is persisted. These are the values that cross the
Swift/Rust boundary and the app-side states built on them. Field names are the
Rust names; UniFFI gives them lower camel case in Swift. The exact interface is
in [contracts/kora-ffi.md](contracts/kora-ffi.md).

## Boundary values (Rust, exported through UniFFI)

### `PreviewRequest` (record)

The result of checking an entered address for a preview.

| Field | Type | Rule |
| --- | --- | --- |
| `url` | `String` | Canonical `https` address from `FeedAddress::parse`, fragment removed. Secret: may carry a credential. |
| `is_private` | `bool` | `FeedAddress::is_private()`: user information or a credential-like query or path segment. |

Validation: empty, malformed, host-less and non-`http(s)` input are rejected as
in `kora-feed`; `http` is rejected here as `AddressNotHttps` (preview only, per
the spec's assumption). No other field derived from the address crosses the
boundary.

### `FeedPreview` (record)

| Field | Type | Rule |
| --- | --- | --- |
| `title` | `String` | `ParsedFeed.title`, as parsed (may be empty) |
| `episodes` | `Vec<EpisodePreview>` | Audio episodes in feed order, as returned by `parse_feed_bytes` |

### `EpisodePreview` (record)

| Field | Type | Rule |
| --- | --- | --- |
| `title` | `String` | `ParsedEpisode.title` |
| `published_utc_secs` | `Option<i64>` | `ParsedEpisode.published` |
| `duration_secs` | `Option<u64>` | `ParsedEpisode.duration_secs` |

Enclosure addresses, publisher IDs, chapters, descriptions and announced
addresses are not exported: the preview doesn't show them, and enclosure
addresses can carry credentials. No kora identity is allocated (ADR-009: IDs
are allocated only when the library stores a show).

### `KoraError` (error enum, no fields)

| Variant | Source | Swift category |
| --- | --- | --- |
| `AddressEmpty` | `AddressError::Empty` | `.invalidAddress(.empty)` |
| `AddressMalformed` | `AddressError::Malformed` | `.invalidAddress(.malformed)` |
| `AddressUnsupportedScheme` | `AddressError::UnsupportedScheme` | `.invalidAddress(.unsupportedScheme)` |
| `AddressMissingHost` | `AddressError::MissingHost` | `.invalidAddress(.missingHost)` |
| `AddressNotHttps` | `http` address in `prepare_preview` | `.invalidAddress(.notHttps)` |
| `FeedMalformed` | `FeedError::Malformed` | `.malformed` |
| `FeedEncoding` | `FeedError::Encoding` | `.malformed` |
| `FeedUnsupported` | `FeedError::Unsupported` | `.notAFeed` |

A Rust panic is not a `KoraError`. It reaches Swift as
`UniffiInternalError.rustPanic`, and the wrapper maps it to `.internalFault`
with the message discarded.

## App-side values (Swift, `KoraKit`)

### `FeedRequest`

Wraps `PreviewRequest`. Exposes `url: URL` to the preview service only
(`internal` to `KoraKit`) and `isPrivate`. Its `description`, `debugDescription`
and `customMirror` show `FeedRequest(private: true|false)`.

### `PreviewFailure` (enum)

| Case | Raised when | Message (English) |
| --- | --- | --- |
| `.invalidAddress(reason)` | `KoraError::Address*` | Reason-specific, for example "Enter a feed address that starts with https://." |
| `.offline` | `URLError` not connected, connection lost, data not allowed | "You're offline. Connect to the internet and try again." |
| `.timedOut` | No data for 30 s or 60 s total | "The server took too long to respond." |
| `.cannotReachServer` | Host not found, TLS failure, connection refused, disallowed redirect, more than 5 redirects | "kora couldn't reach this feed's server." |
| `.serverError(status)` | Non-2xx HTTP status | "The server returned an error (status N)." |
| `.tooLarge` | Body over 25 MiB | "This feed is larger than kora can preview (25 MB)." |
| `.notAFeed` | `FeedUnsupported` | "This address isn't a podcast feed kora can read." |
| `.malformed` | `FeedMalformed`, `FeedEncoding` | "This feed is damaged or incomplete." |
| `.internalFault` | Rust panic or unexpected error | "Something went wrong inside kora. Try again." |

Messages never contain the address, host, response body or system error text
(FR-010, FR-021). Final wording is checked in review; the categories are the
contract.

### `PreviewState` (view model state machine)

```text
idle ──submit──▶ checking ──ok──▶ loading ──ok──▶ loaded(FeedPreview)
  ▲                 │                │
  │                 └──invalid──▶ failed(PreviewFailure) ◀──error──┘
  └──────── edit address / cancel / leave screen (cancels loading) ─┘
```

- `checking` is synchronous (`prepare_preview`); an invalid address never
  reaches `loading`, so no request is made (FR-019).
- Submitting again while `loading` cancels the previous retrieval.
- No state is written anywhere; it lives in memory for the life of the scene.

### `AppIdentity` (build configuration, recorded in ADR-010)

| Item | Value |
| --- | --- |
| Bundle identifier | `com.kafkade.kora` (both apps); tests use children such as `com.kafkade.kora.uitests` |
| Development override | `KORA_BUNDLE_ID` in the ignored `apple/Config/Local.xcconfig`; must not start with `com.kafkade.` unless it is exactly `com.kafkade.kora` |
| Minimum OS | iOS 17.0, macOS 14.0 |
| Architectures | arm64 only |
| Signing | Maintainer's team, automatic, set locally; CI unsigned |
