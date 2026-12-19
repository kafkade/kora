# Contract: show preview retrieval

How `KoraKit`'s preview service retrieves a feed
([research R6](../research.md#r6-retrieving-a-feed-for-the-preview-fr-019-to-fr-023)).
The Swift transport owns everything here; Rust only checks the address before
and reads the bytes after.

## Sequence

1. `KoraBoundary.prepare(address:)`. On failure, show the message and stop. No
   request is made.
2. `GET` the request's URL with the session below. Headers: `Accept:
   application/rss+xml, application/atom+xml, application/xml, text/xml, */*`.
   The `User-Agent` is the system default; no kora identifier is added.
3. On a 2xx response, read the body up to the limit, then call
   `KoraBoundary.readPreview(_:)`.
4. Show the result or the failure. Store nothing.

## Session

| Setting | Value |
| --- | --- |
| Configuration | `URLSessionConfiguration.ephemeral` |
| `urlCache`, `httpCookieStorage`, `urlCredentialStorage` | `nil` |
| `requestCachePolicy` | `.reloadIgnoringLocalCacheData` |
| `waitsForConnectivity` | `false` |
| `timeoutIntervalForRequest` | 30 s (idle between data) |
| `timeoutIntervalForResource` | 60 s (whole retrieval) |
| Redirects | Never followed by the session; the service follows each `3xx` itself, at most 5, every target `https`, otherwise `.cannotReachServer` |
| Authentication challenges | System default handling: server trust is evaluated normally, and credentials embedded in the entered address are used. There is no credential storage and no prompt (revised during implementation; see the plan's Revisions) |
| Body limit | 25 MiB (26,214,400 bytes). A `Content-Length` above it fails before reading; otherwise reading stops at the limit and reports `.tooLarge` |
| App Transport Security | Default; no exceptions |

## Failure mapping

| Condition | `PreviewFailure` |
| --- | --- |
| `URLError.notConnectedToInternet`, `.networkConnectionLost`, `.dataNotAllowed`, `.internationalRoamingOff` | `.offline` |
| `URLError.timedOut` | `.timedOut` |
| `URLError.cannotFindHost`, `.cannotConnectToHost`, `.dnsLookupFailed`, `.secureConnectionFailed`, `.serverCertificate*`, `.appTransportSecurityRequiresSecureConnection`, `.httpTooManyRedirects`, disallowed redirect | `.cannotReachServer` |
| `URLError.cancelled` caused by the user (new preview, leaving the screen) | No failure shown |
| HTTP status outside 200-299 | `.serverError(status)` |
| Body over the limit | `.tooLarge` |
| Boundary error after reading | As in [data-model.md](../data-model.md#koraerror-error-enum-no-fields) |
| Anything else | `.internalFault` |

## Privacy

- The only hosts contacted are the entered one and its `https` redirects
  (spec "Privacy").
- No logging. Failure values carry categories and an HTTP status only.
- The session is invalidated when the preview screen goes away.
