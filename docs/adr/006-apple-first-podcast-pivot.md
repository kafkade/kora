# ADR-006: Pivot to an Apple-first podcast app

## Status

Accepted product direction. Implementation is governed by the
[alpha contract](../release-alpha.md), not declared complete by this decision.

## Context

The terminal player proved useful audio/podcast building blocks but is not the
product the maintainer wants to use daily. The goal is a listener-owned alternative
to Pocket Casts on iPhone and Mac, in the same family as toku and kento.
Retaining the repository preserves real history without making past CLI investment
a requirement to ship music/radio or a custom audio engine on a phone.

## Decision

Retain the lowercase **kora** name, repository, licences, releases and history.
Alpha targets native iPhone and macOS with opt-in client-encrypted iCloud sync.
No kora account, telemetry, activity sales or app-inserted sponsored discovery.
Local use must not depend on iCloud.

Subscription migration is baseline; historical queues, saves, playlists/filters,
history and positions are lower-priority imports. A new library's own queue,
resume and cross-device continuity remain required.

CarPlay, Apple Watch, advanced speech processing, richer organization, a possible
CLI companion and non-iCloud transport follow alpha. Watch standalone scope and
CarPlay entitlement approval remain future decisions, not delivery promises.

## Consequences

- [PRODUCT.md](../../PRODUCT.md), the [roadmap](../../ROADMAP.md) and numbered
  alpha contract replace the old CLI phases as active planning authority.
- Retire Phase 0-6 milestones without implying their unfinished work shipped.
  Keep the old roadmap and changelog as historical evidence.
- The old "no mobile before CLI" gate is superseded. Do not wrap the TUI/CPAL
  engine simply to reuse code; see [ADR-007](007-shared-core-and-dormant-cli.md).
- Privacy requirements include local working state, sync, backups and recovery,
  not just a private CloudKit database; see
  [ADR-008](008-encrypted-vault-and-icloud.md).

## Alternatives considered

Starting a new repository would discard useful continuity. Continuing the
multi-source terminal roadmap would prioritize the wrong product. Both are
rejected; reuse is selective rather than a promise to retain every subsystem.
