# Research: Feed and subscription portability

Phase 0 for [plan.md](plan.md). Every Technical Context unknown is resolved
here. Facts were checked on 2026-12-14 against `Cargo.lock` at `776992d` and the
registry sources of the resolved crates.

## R1: XML library (Decision D1: option A)

- **Decision**: Use `quick-xml` 0.42 (`NsReader`, with the `encoding` feature)
  as a direct dependency for OPML and for the namespace-aware side pass over
  feeds.
- **Rationale**:
  - It is already in the locked graph through `feed-rs` 3.1 (`quick-xml
    v0.42.0`, features `default`, `encoding`, `encoding_rs`), so adding it as a
    direct dependency adds no new crate or licence. It is MIT, with
    `rust-version` 1.86; the toolchain is 1.100.
  - It is a streaming pull parser. Layout and whitespace don't matter, there is
    no recursion, so deep nesting can't exhaust the stack, and memory stays
    bounded for large exports.
  - It doesn't expand DTD-defined entities: unknown entity references are an
    error, so "billion laughs" style expansion doesn't apply.
  - `NsReader` resolves namespaces by URI, so `psc:`, `podcast:` and `itunes:`
    elements match whatever prefix a publisher uses.
  - `escape::unescape` decodes named, decimal and hexadecimal references exactly
    once.
  - With the `encoding` feature it honours a byte-order mark and a declared
    non-UTF-8 encoding.
- **Alternatives considered**:
  - `roxmltree`: builds a whole-document tree (more memory on large exports) and
    would add a new crate to the allowlist.
  - `xml-rs`: slower and also a new crate.
  - Fixing the hand-written scanner (D1 option B): rejected by the maintainer's
    decision; it repeats the current layout and entity bugs.
- **Policy impact**: `scripts/check-boundaries.py` `ALLOWED["kora-feed"]` gains
  `"quick-xml": False`. Accepting the plan approves this change.

## R2: Address parsing and canonical form (FR-009)

- **Decision**: Use `url` 2.5 as a direct dependency, through `url::Url::parse`.
- **Rationale**: Already in the graph through `feed-rs` (`url v2.5.9`, MIT OR
  Apache-2.0). It implements WHATWG URL parsing: it lowercases scheme and host,
  applies IDNA to hosts, removes default ports and normalizes percent-encoding.
  Hand-rolled parsing is where canonicalization bugs come from.
- **Rules**:
  - Trim surrounding whitespace.
  - Accept `http` and `https`.
  - Map podcast link schemes to the address they stand for: `feed:https://…` and
    `feed:http://…` become the inner address; `feed://`, `itpc://`, `pcast://`
    and `podcast://` become `http://`, which is what those schemes have
    historically meant. Upgrading to HTTPS, which iOS App Transport Security
    expects, is a fetch decision for the Apple apps (#76), not a parsing rule.
  - Reject relative addresses, addresses with no host, and any other scheme
    (`file`, `data`, `javascript`, …) with a reason.
  - The canonical form drops the fragment and otherwise keeps path and query
    exactly.
- **Equivalence key** (duplicate detection, FR-005): canonical form with
  `http`/`https` folded together and one trailing `/` removed from a non-root
  path. Host case is already folded. Query and user information stay part of
  the key, because different credentials can mean different private feeds.
- **Alternatives considered**: comparing raw strings, which misses case,
  default-port and scheme variants; dropping `www.`, which is unsafe because a
  `www` host can serve a different feed.
- **Policy impact**: `ALLOWED["kora-feed"]` gains `"url": False`.

## R3: Private address detection (Decision D3: option A)

- **Decision**: An address is private when any of these holds:
  1. It has user information (`user:pass@`).
  2. A query parameter name, compared case-insensitively, is one of `token`,
     `key`, `apikey`, `api_key`, `auth`, `access_token`, `secret`, `password`,
     `pass`, `sig`, `signature`, `session`, `uid`, `subscriber` or `private`.
  3. A query value or path segment is at least 16 characters drawn from
     `[A-Za-z0-9_-]` and contains both a letter and a digit (a token-like
     segment).
- **Export default**: The export choice API makes leaving private feeds out the
  default. Including them is a separate, explicit value that the caller has to
  pass.
- **Rationale**: Matches the maintainer's decision. It catches the
  token-in-path form private podcast hosts use (for example
  `https://host.example/feeds/AbCd1234EfGh5678`) as well as query tokens. A
  false positive costs one extra confirmation.
- **Alternatives considered**: user information only (D3 option C), which
  misses most private feeds; a host allowlist of known private hosts, which goes
  stale and is incomplete.
- **Tests**: a table of synthetic public and private addresses, including
  common public forms with short IDs that must not be flagged.

## R4: Reading feeds, publisher IDs and chapters (FR-010, FR-011, D2 inputs)

- **Decision**: Keep `feed-rs` for RSS/Atom metadata and enclosures.
  - **Publisher ID**: register `feed_rs::parser::Builder::id_generator`
    returning an empty string, so an entry without a `<guid>` or Atom `<id>`
    gets an empty ID instead of the default `siphasher`-generated one. Empty
    means "no publisher ID".
  - **Side pass**: one `quick-xml` `NsReader` pass reads what `feed-rs` 3.1
    doesn't expose:
    - Podlove Simple Chapters (`http://podlove.org/simple-chapters`) inside
      each RSS `<item>` or Atom `<entry>`.
    - Channel-level `itunes:new-feed-url`.
    - Channel-level `podcast:guid`.
  - **Pairing chapters**: side-pass items are paired with `feed-rs` entries by
    document order. If the counts differ, chapters are dropped for the whole
    feed rather than guessed; SC-006 forbids misassignment.
  - **Ordering**: chapters are sorted by start time before end times are
    derived, fixing the current order bug. Podlove chapters have no end
    attribute, so overlap can only mean a repeated start time: the first
    chapter is kept. Chapters starting at or after a known duration are
    dropped (maintainer decision, 2026-12-14).
  - **Formats**: only RSS 2.0 and Atom are supported, as FR-010 states.
    `feed-rs` reports the format in `Feed::feed_type`; `JSON`, `RSS0` and
    `RSS1` return `FeedError::Unsupported` (maintainer decision,
    2026-12-14).
- **Rationale**: `feed-rs` handles many real-world RSS/Atom quirks. The side
  pass replaces the line-based `extract_all_item_chapters` scan, which drops
  Atom chapters and depends on line breaks.
- **Alternatives considered**: parsing whole feeds with `quick-xml`
  (reimplements `feed-rs`); patching `feed-rs` upstream (outside this repo and
  its schedule).

## R5: Identity and reconciliation (Decision D2: option A)

- **Decision**:
  - **IDs**: `ShowId` and `EpisodeId` are opaque 128-bit values allocated by the
    caller through an allocator function passed into reconciliation. The crate
    never derives them from source data and does no random-number generation or
    persistence. The library (#78) allocates real IDs, and tests use a counter.
  - **Matching** happens in tiers over the stored episodes of one show. Each
    tier considers only entries and stored episodes still unmatched:
    1. Publisher ID, exact after trimming. Publisher IDs that appear more than
       once in the new snapshot are ignored for this tier.
    2. Enclosure equivalence key (R2).
    3. Normalized title (trimmed, whitespace collapsed, Unicode lowercase) plus
       the same UTC publication date. Entries without a date skip this tier.
  - **Ambiguity**: at any tier, a one-to-many or many-to-one candidate set
    matches nothing at that tier. An entry left unmatched after tier 3 is new.
    Stored episodes left unmatched are reported missing, never deleted.
  - **Show**: the caller identifies the show being refreshed. The result
    reports an announced new address (`itunes:new-feed-url`) and the
    `podcast:guid` for the library to record. Matching a show on import uses
    the address equivalence key against current and previous addresses, and
    `podcast:guid` when known.
- **Rationale**: The opaque ID survives changes to the publisher ID, audio
  address or title. The fallback covers feeds without GUIDs. Refusing ambiguous
  matches prevents silent merges, which are worse than an occasional duplicate
  the listener can see. Keeping allocation and storage with the caller keeps
  `kora-feed` free of persistence, as AGENTS.md requires.
- **Lasting trade-off**: recorded in the accepted
  [ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md).
- **Alternatives considered**: publisher ID only (D2 option B), which makes
  every GUID-less entry new on every refresh; a hash of source keys
  (option C), where the ID changes whenever a hashed key changes.

## R6: Error and report types

- **Decision**: Use hand-written error enums (`OpmlError`, `FeedError`,
  `AddressError`) that implement `std::error::Error`. No `thiserror`, so no new
  crate. Variants carry positions, titles and categories, never addresses or
  source text. `feed-rs` errors are mapped to a category without their message,
  because messages can quote source content.
- **Rationale**: Typed outcomes let the apps show specific messages and make
  FR-015 testable. `anyhow` stays only where the legacy adapter needs it, and is
  removed from `kora-feed` if nothing uses it after the change. Removing it
  also updates the allowlist.
- **Alternatives considered**: keeping `anyhow` everywhere, which is untyped
  and can leak context strings.

## R7: Fixtures, scale and performance

- **Decision**:
  - **Fixtures** live under `crates/kora-feed/tests/fixtures/` and use only
    synthetic titles and `example.com`, `example.org` or `example.net` hosts.
  - **Large inputs**: a 5,000-outline export and a 3,000-episode feed are
    generated inside the tests, not committed. They must parse and reconcile
    correctly. No time budget is set, as N-02 requires budgets from the first
    vertical slice.
  - **Pocket Casts fixture**: a real export sanitized by the maintainer (spec
    assumption). Until it exists, its verification row is Blocked.
  - **Other apps**: an Overcast-shaped fixture covers non-feed outlines (for
    example episode outlines inside a show). Apple Podcasts has no OPML export
    to model.

## R8: Legacy terminal player

- **Finding**: `legacy/cli` depends on `kora-feed` by path and calls
  `opml::import_opml`, `opml::export_opml`, `feed::parse_feed_bytes` and
  `chapters::*`.
- **Decision**: The new API replaces these signatures. Per the spec and
  ADR-007, legacy compatibility is best-effort and not a gate. Tasks don't edit
  `legacy/` (it is frozen). The plan records `cargo check --manifest-path
  legacy/cli/Cargo.toml` as an informational result, so the break is visible
  rather than silent.
