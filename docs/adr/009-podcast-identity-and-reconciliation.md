# ADR-009: Podcast identity and refresh reconciliation

## Status

Accepted 2026-12-14 with the [spec 001 plan](../../specs/001-feed-portability/plan.md).
Implementation pending. Amended by
[ADR-019](019-joining-identities-across-devices.md) (accepted 2026-12-30): two
identities that devices allocated for one show or episode may be joined, by these
matching rules applied between devices.

## Context

R-03 requires stable show and episode identities: a changed enclosure address
must not duplicate an episode or erase the listener's queue, progress or played
state. The provisional parser has no identity at all. Publishers change audio
addresses (CDN moves, analytics redirectors), edit titles, reorder items, omit
or reuse `<guid>`s, and move feeds with `itunes:new-feed-url`. The library
(#78), encrypted vault (#82) and iCloud sync (#83) all key user state by these
identities, so changing them later would mean migrating persisted and synced
data.

## Decision

- Shows and episodes get opaque 128-bit identifiers allocated by kora (the
  library), never derived from source data.
- `kora-feed` matches a refreshed snapshot to stored episodes in tiers:
  publisher ID, then enclosure address equivalence, then normalized title plus
  UTC publication date. Each tier considers only what is still unmatched.
  Ambiguous candidates match nothing at that tier. Unmatched entries are new;
  unmatched stored episodes are reported missing and never deleted by
  reconciliation.
- Duplicate publisher IDs within one snapshot are ignored for the first tier.
- A show keeps its identity across address changes; current and previous
  addresses, plus `podcast:guid` when present, are recorded by the library.
- `kora-feed` stays pure: the caller supplies the ID allocator and stores the
  results.

## Consequences

- IDs survive any change to source keys, and sync can use them without
  revealing source data.
- Feeds without GUIDs that also change both their audio address and title or
  date produce a new episode. This is visible and recoverable, whereas a silent
  merge would attach one episode's progress to another.
- The library must persist each episode's last-seen match keys alongside its ID.
- Changing the tiers later changes which episodes match, so it needs a new ADR
  and fixtures for every case that changes.
