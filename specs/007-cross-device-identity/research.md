# Research: The same show or episode across devices

Phase 0 for [plan.md](plan.md). The spec was accepted 2026-12-30 with D1 to D5 as
option A. Each entry records a decision, why, and what else was considered. Facts
about the code are from `main` at `07c2282`.

## R1: The survivor every device picks

- **Decision**: For a set of identities known to be one show (or one episode), the
  survivor is the lowest identity, comparing the 16 bytes as an unsigned
  big-endian number. Joins form a grow-only set of pairs; an identity resolves to
  the lowest identity in its connected component (union-find with "lowest wins").
- **Rationale**: The minimum over a set is commutative, associative and
  idempotent, so the result is the same whatever order a device learns the pairs
  in, including chains across three devices (FR-005; spec Story 3). Identities are
  random (ADR-009), so "lowest" favours no device or time. A grow-only set of pairs
  merges by union, the simplest convergent structure: no clock is needed for a
  join itself.
- **Alternatives**: the oldest identity by Lamport clock (needs both creation
  clocks everywhere and a tiebreak, for no gain); the identity on the device that
  noticed the match (differs between devices that notice independently, so they
  disagree); a new identity for every join (changes identities on every device and
  breaks late changes).

## R2: Combining state across a join

- **Decision**: State is a function of the whole change log with every identity
  resolved to its survivor first. Because every ADR-013 rule is "latest by
  Lamport clock" (played, queue membership and place, subscription, settings per
  field, explicit seek) or "maximum" (furthest progress), a device that already
  holds state for two identities combines it on a join by keeping, per register,
  the value with the later clock, and the maximum furthest position. That gives
  the same result as replaying the log under the resolution.
- **Rationale**: FR-007 and FR-008 ask for "as if they had been one identity all
  along". Replay under resolution is that definition; the per-register merge is
  its incremental form, and the simulator checks the two agree (contracts
  [simulator.md](contracts/simulator.md) property P4). Lamport clocks include the
  device, so two changes never tie.
- **Alternatives**: the survivor's state wins outright (loses the absorbed
  identity's later actions); sum or average positions (not ADR-013's rules).

## R3: When a device looks for matches (D2 A)

- **Decision**: A device looks for matches whenever it learns of a show or episode
  record from another device, and after each of its own refreshes. A match it finds
  becomes a `Join` change in its log, which syncs like any other. A `Join` from any
  device is accepted as made; devices don't re-check another device's join.
- **Rationale**: Recognition needs both identities' matching details, which only a
  device holding both has. Recording the result as a change lets every other
  device reach the same set of joins without having the same view (FR-004's "the
  same answer" holds for devices with the same information; the join log makes
  every device end with the same joins). Re-checking could make devices with
  different views disagree, which is worse than the rare join one of them wouldn't
  have made.
- **Alternatives**: recognition only at refresh (D2 B, rejected in the spec);
  recognition without recording (each device recomputes; devices with different
  views diverge).

## R4: Recognizing the same show and episode

- **Decision**:
  - **Shows** match when any current or earlier address of one has the same
    `equivalence_key` as any of the other's, or both have the same
    `podcast:guid`. A credential in a private address is part of its
    `equivalence_key` (`crates/kora-feed/src/address.rs`), so two subscriptions
    through different credentials match only by `podcast:guid` (spec Story 4,
    scenario 2).
  - **Episodes** match only within one show, or within two shows that match: one
    side's episodes against the other's, by ADR-009's tiers in order (publisher
    identifier, equivalent audio address, normalized title with the publication
    day), each tier considering only what is still unmatched, and an ambiguous
    candidate matching nothing (FR-002, FR-003).
  - A new pure function in `kora-feed`, `match_known(left, right)`, runs those
    tiers over two lists of stored `EpisodeKeys` (where `reconcile` runs them over
    a parsed feed and stored keys), sharing `reconcile`'s tier code.
- **Rationale**: Reusing the refresh tiers means one device and two devices agree
  on what "the same episode" is. Within one show, a device never holds two
  identities its own refresh considers one, so matching one device's episodes
  against another's is the cross-device case of what refresh already does.
- **Alternatives**: publisher identifier only (misses feeds without GUIDs, which
  ADR-009's other tiers exist for); title alone (joins different episodes that
  share a title, against FR-003).

## R5: What sync must share

- **Decision**: Sync (#83) shares, per show, its addresses and `podcast:guid`, and
  per episode, its show and `EpisodeKeys`, as encrypted records beside the change
  log; and `Join { kind, a, b }` as a change. The trust lab's simulator models the
  records as each device's knowledge of the other's shows and episodes.
- **Rationale**: Recognition (R4) compares exactly these. They are private
  (addresses can carry credentials), so they travel only inside sync's end-to-end
  encryption (ADR-008, ADR-016; FR-011). Identities stay random (FR-013), so a
  `Join` change reveals nothing about the source.
- **Alternatives**: share a keyed digest of each matching detail instead of the
  detail (D1 B's cousin: equality on digests works for tiers 1 and 3 but not for
  address equivalence, which is computed, and saves nothing that encryption
  doesn't already protect).

## R6: How long replaced identities live (D3 A)

- **Decision**: A replaced identity and its survivor are kept for the life of the
  library, in the saved library and in sync's state; snapshots carry them.
- **Rationale**: A pair is 33 bytes. Keeping them means a change naming any old
  identity always resolves, including in a snapshot taken after ADR-013's horizon.
  A library with thousands of joins costs tens of kilobytes.
- **Alternatives**: drop them at the tombstone horizon (D3 B), left for a later ADR
  if measured sizes ever matter.

## R7: What the saved library needs (FR-012)

- **Decision**: Spec 006's migration step 1, before PR 3 freezes it, gains:
  - a table `identity_join` (`replaced` primary key, `survivor`, `kind` show or
    episode), with `replaced` never a live show or episode;
  - `episode.show` changing only through a join (spec 006 data-model.md says it
    never changes, checked by the store);
  - nothing else: show addresses and `podcast:guid` (`show_address`, `feed_key`,
    `show.podcast_guid`) and episodes' `EpisodeKeys` are already stored, and
    FR-009's "keep every address of an absorbed show" fits `show_address` and
    `feed_key` as they are;
  - an absorbed episode's matching details are dropped with its row. They aren't
    needed: any device that sees the absorbed identity resolves it to the survivor
    first, and the survivor's details are what refresh keeps current (Revision 1,
    item 1).

  Recorded as a spec 006 plan revision (proposed by this feature, accepted
  separately by the maintainer); spec 006 PR 3 builds it with the rest of step 1.
- **Rationale**: These are the only places a join touches the saved format.
  Applying a join locally moves the absorbed show's addresses and episodes to the
  survivor, merges listening and queue rows by R2, records the pair and deletes the
  absorbed rows, all in one transaction (complete or absent after a stop, spec 006).
  Doing it in step 1 means no saved library ever needs an identity migration
  (SC-005). The Lamport device tiebreak and the change log itself are #83's,
  added as later steps that change no identity (spec 006 plan already plans
  "Sync adds its operation log as a later step").
- **Alternatives**: add the table in a later step with sync (an additive step that
  changes no identity would also work, but the spec accepted FR-012 as "before any
  build saves", and the cost now is one table); keep absorbed rows and resolve on
  every read (every query pays for joins forever).

## R8: The evidence (FR-015, D5 A)

- **Decision**: Extend the trust lab's seeded merge simulator
  (`crates/kora-trust-lab/tests/merge_simulator.rs`, `src/merge.rs`) with
  separately found shows and episodes, `Join` changes, recognition through
  `kora_feed::identity::match_known`, and an oracle that replays every history
  under the true identities. 10,000 seeds by default, as today
  (`KORA_MERGE_SEEDS`, `KORA_MERGE_SEED`). Ambiguous fixtures run as their own
  table-driven tests.
- **Rationale**: The issue asks for the merge simulator; the trust lab already
  holds ADR-013's executable rules and seeded runner, so the join rules sit beside
  the rules they extend. The trust lab is development-only and never linked by the
  apps (spec 003), so this changes nothing that ships; #83 builds production code
  against the same properties.
- **Alternatives**: a new simulator in `kora-library` (D5 B's territory, rejected);
  only hand-written cases (can't show convergence across orders).

## R9: Recording the decision (D4 A)

- **Decision**: [ADR-019](../../docs/adr/019-joining-identities-across-devices.md),
  Proposed with this plan: identities may be joined; recognition by R4; survivor by
  R1; combination by R2; joins as changes (R3); aliases kept (R6); saved-format
  needs (R7). ADR-009 and ADR-013 gain a one-line status note pointing to it when
  the maintainer accepts it.
- **Rationale**: One record of the cross-device rules; the accepted ADRs keep their
  history and say where they are amended.

## R10: Delivery

- **Decision**: One pull request: `match_known` in `kora-feed` with its tests,
  the simulator's join cases, ADR-019 (Proposed until the maintainer accepts it),
  the spec 006 plan revision for step 1, and status notes. #105 closes when that
  PR merges with ADR-019 accepted and the simulator passing; spec 006 PR 3 then
  builds R7 and may merge (its FR-017, T091).
- **Rationale**: Small enough for one review, and it unblocks spec 006 in one step.
