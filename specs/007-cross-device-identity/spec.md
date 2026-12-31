# Feature Specification: The same show or episode across devices

**Feature Branch**: `007-cross-device-identity`

**Created**: 2026-12-30

**Status**: Implemented

**Input**: User description: "#105 — design(sync): recognize the same show or
episode across devices", to unblock spec 006 PR 3 (its FR-017).

## User Scenarios & Testing *(mandatory)*

kora gives every show and episode its own random identity, allocated on the device
that first sees it ([ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md)),
and sync will merge listening state by those identities
([ADR-013](../../docs/adr/013-merge-rules-tombstones-and-deletion.md)). When an
iPhone and a Mac each refresh the same show, each gives the same new episode a
different identity; when both add the same show, the show gets two. Without a rule
to join them, sync would show the episode twice, with its progress, played state
and Up Next place split between the copies.

This feature decides how kora recognizes that two identities are one show or one
episode, how it joins them so every device ends with the same library, and what
the saved library must hold so saving (spec 006 PR 3) can begin without a later
identity migration. Sync itself (#83) isn't built here: this spec sets the rules it
must follow and proves them in the merge simulator.

### User Story 1 - A new episode found on two devices appears once (Priority: P1)

A listener has the same show on their iPhone and Mac. Both refresh it while
offline and each finds the same new episode. When the devices sync, the listener
sees that episode once, with the progress, played state and Up Next place they
gave it on either device.

**Why this priority**: This is the everyday case: every refresh on two devices
produces it. Without it, every new episode would appear twice after sync.

**Independent Test**: In the merge simulator, two devices find the same episode
under different identities, each records listening actions on it, and they sync
in every order; both end with one episode holding the combined state.

**Acceptance Scenarios**:

1. **Given** the iPhone and Mac each found the same new episode under its own
   identity, **When** they sync, **Then** each shows the episode once.
2. **Given** the listener listened 20 minutes into the episode on the iPhone and
   added it to Up Next on the Mac, **When** they sync, **Then** both show it 20
   minutes in and in Up Next, as ADR-013's rules would for one identity.
3. **Given** the listener marked it played on one device and later unplayed on the
   other, **When** they sync, **Then** both show the later choice.

---

### User Story 2 - A show added on two devices appears once (Priority: P1)

A listener adds the same show on both devices before either has synced, for
example from the same feed address typed on each. After sync, the library has the
show once, with all its episodes and the listening state from both devices.

**Why this priority**: Setting up a second device, or adding a show on one device
while the other is offline, is common; a duplicated subscription with half the
listening history on each copy breaks the library.

**Independent Test**: In the merge simulator, two devices add the same show under
different identities, each refreshes it and listens to some episodes, and they sync
in every order; both end with one show, one copy of each episode, and the combined
state.

**Acceptance Scenarios**:

1. **Given** both devices added the show from equivalent addresses, **When** they
   sync, **Then** each shows one subscription.
2. **Given** each device found the show's episodes under its own identities,
   **When** the shows are joined, **Then** the episodes are joined as in Story 1,
   and each episode appears once.
3. **Given** one device removed the show after the other added it, **When** they
   sync, **Then** the later of the two choices wins, as ADR-013's subscription rule
   says for one identity.

---

### User Story 3 - Every device agrees, whatever arrives first (Priority: P1)

A listener has an iPhone, a Mac and an older iPad that was offline for weeks.
Changes reach each device in a different order, and the iPad still refers to an
episode by the identity that the others have since replaced. Every device still
ends with the same library, and nothing the iPad did is lost.

**Why this priority**: Sync is only trustworthy if devices converge. A join that
depends on the order changes arrive in would leave devices disagreeing, which is
worse than a visible duplicate.

**Independent Test**: The merge simulator runs seeded histories from two or three
devices with separate discoveries, joins and late changes under replaced
identities, delivered in shuffled orders, and checks that every device reaches the
same state.

**Acceptance Scenarios**:

1. **Given** three devices each found the same episode under a different identity,
   **When** their changes arrive in any order, **Then** every device joins all three
   into the same one.
2. **Given** a device made changes offline under an identity another device has
   since replaced, **When** those changes arrive, **Then** they apply to the joined
   episode or show, as they would have before the join.
3. **Given** a join already happened on one device, **When** a second device
   independently finds the same match, **Then** the result is the same single
   episode, not a second join.

---

### User Story 4 - kora never attaches one episode's state to another (Priority: P1)

Some feeds have no episode identifiers and reuse titles, or two episodes look
alike. When kora can't be sure two identities are the same episode or show, it
keeps them apart. The listener may see two similar entries, but never one
episode's progress or played state on another.

**Why this priority**: A wrong join silently moves listening history to the wrong
episode, and can't be noticed or undone by the listener. A duplicate is visible and
harmless by comparison (ADR-009's consequence).

**Independent Test**: Fixtures with ambiguous episodes (shared titles and dates,
reused or missing publisher identifiers) and shows with different private
addresses are synced between two simulated devices; none is joined.

**Acceptance Scenarios**:

1. **Given** two episodes that ADR-009's matching rules call ambiguous, **When**
   devices sync, **Then** they stay separate, each with its own state.
2. **Given** two subscriptions to one show through different private addresses
   (different credentials), **When** devices sync, **Then** they stay separate
   unless the show's published identifier says they are the same show.
3. **Given** two episodes in shows that aren't joined, **When** devices sync,
   **Then** the episodes are never joined, however alike they look.

---

### Edge Cases

- **Chains**: device A joins X and Y, device B joins Y and Z; every device ends
  with X, Y and Z as one, under the same surviving identity.
- **A later refresh**: after a join, a refresh on any device matches the feed to
  the surviving identity and never splits it again or makes a new copy.
- **Removed then re-added**: a show removed on one device and added again on
  another under a new identity joins the removed one by the subscription rule, so
  the later choice wins and no removed data comes back that ADR-013 says is gone.
- **Both copies in Up Next**: when both identities are queued, the joined episode
  appears once in Up Next, placed by the latest insert or move of either.
- **Join versus an earlier explicit seek**: the combined position follows
  ADR-013's rule across both identities' changes, as if they had always been one.
- **An episode moving show**: two episodes in different shows are joined only as
  part of joining their shows.
- **Devices beyond the tombstone horizon**: a device offline longer than ADR-013's
  90 days takes a fresh snapshot, which already holds the joins.
- **Single device**: with sync off, nothing changes; one device never makes two
  identities for the same show or episode (spec 004's guarantees).
- **Older kora versions**: a kora that predates joining never syncs, because
  sync (#83) and joining ship together.

## Requirements *(mandatory)*

### Functional Requirements

#### Recognizing

- **FR-001**: Two show identities MUST be recognized as one show when the shows
  share an equivalent current or earlier feed address, or the same published show
  identifier (`podcast:guid`), and as nothing else.
- **FR-002**: Two episode identities MUST be recognized as one episode only within
  one show (or two shows being joined), and only by ADR-009's matching tiers
  (publisher identifier, then equivalent audio address, then normalized title with
  the publication day), applied with the same rules a refresh uses.
- **FR-003**: A match that ADR-009's rules call ambiguous MUST NOT join anything;
  both identities stay separate with their own state.
- **FR-004**: Recognition MUST depend only on what both devices hold about the two
  identities, so every device that holds the same information reaches the same
  answer.

#### Joining

- **FR-005**: Joining MUST be deterministic: every device MUST choose the same
  surviving identity for a set of joined identities, whatever order it learned of
  them in, and chains MUST resolve to one survivor.
- **FR-006**: A replaced identity MUST keep resolving to its survivor, so any
  change that names it, from any device, at any later time it is still accepted,
  applies to the survivor.
- **FR-007**: Listening state of joined episodes MUST combine by ADR-013's rules
  over both identities' changes, as if they had been one identity all along:
  furthest progress unless a later explicit seek, latest explicit played state,
  Up Next membership and place by the latest insert, move or remove.
- **FR-008**: Subscription state of joined shows MUST combine by ADR-013's
  subscription rule (latest add or remove), and joined shows' settings per field.
- **FR-009**: A joined show MUST keep every current and earlier address and the
  published identifier of each identity it absorbed, so later refreshes and joins
  still recognize it.
- **FR-010**: A join MUST NOT be undone or split automatically; a later refresh
  MUST match the feed to the survivor.

#### Sync and storage

- **FR-011**: What sync shares about a show or episode MUST include what FR-001
  and FR-002 compare (addresses, published identifiers, the episode matching
  details), always encrypted end to end as all synced state is (ADR-008,
  ADR-016). Private feed addresses remain credentials and MUST NOT appear in any
  identity, log or unencrypted record.
- **FR-012**: The saved library format MUST already hold everything joining needs
  (a record of each replaced identity and its survivor, and the matching details
  of FR-009) before any build saves a library, so that sync (#83) needs no
  migration that changes saved identities. Spec 006 records this in its migration
  step 1 before PR 3 freezes it (spec 006 T091).
- **FR-013**: Identities MUST stay random and allocated by kora (ADR-009); no
  identity is derived from source data.

#### Decision and evidence

- **FR-014**: The rules MUST be recorded in an ADR that amends or supersedes the
  relevant parts of ADR-009 and ADR-013, accepted by the maintainer, before #105
  closes.
- **FR-015**: The merge simulator MUST cover shows added separately and episodes
  found separately, joins in every delivery order, chains across three devices,
  late changes under replaced identities, and ambiguous cases that must stay
  separate.

### Key Entities

- **Identity**: kora's random 128-bit identifier for a show or episode
  (ADR-009). Unchanged by this feature, except that some become replaced.
- **Join**: the fact that a set of identities are one show or one episode, with
  the surviving identity every device chooses for them. Once known on any device,
  it reaches every device by sync.
- **Replaced identity**: an identity absorbed by a join. It still resolves to its
  survivor, and changes that name it apply to the survivor.
- **Matching details**: what ADR-009 compares: a show's addresses and published
  identifier; an episode's publisher identifier, audio address, normalized title
  and publication day. Private, encrypted wherever kept or shared.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In 10,000 seeded simulator histories from two or three devices,
  with shows added separately and episodes found separately and delivery in
  shuffled orders, every device ends with the same library in 100% of histories.
- **SC-002**: In those histories, every show and episode that two devices found
  under different identities and that the rules can match (as the plan's simulator
  contract defines it) appears exactly once on
  every device.
- **SC-003**: Across every ambiguous fixture (shared titles and dates, missing or
  reused publisher identifiers, different private addresses), zero identities are
  joined.
- **SC-004**: In every history, a listening action made on any device, under any
  identity, survives the joins and appears on the surviving episode or show as
  ADR-013 says it would for one identity.
- **SC-005**: Adding sync after libraries are saved requires zero changes to
  saved identities: the saved library format holds every join-related record from
  its first version, confirmed by review of spec 006's migration step 1.

## Assumptions

- Sync (#83) shares changes as ADR-013's operation log with Lamport clocks, and
  shows' and episodes' published details as encrypted records; this feature adds
  to what it shares and how it applies it.
- ADR-009's matching tiers are right for one device; this feature reuses them
  across devices rather than inventing new ones.
- Only certain matches join. A listener-driven "these are the same" or "these
  are different" action is a possible later feature, not part of alpha.
- Every device that syncs a library runs a kora that understands joins; sync
  and joining ship together.
- The merge simulator is the trust lab's (spec 003), a development-only
  prototype; its results are design evidence, and #83 builds the production code
  against the same properties.
- Made-up data only in fixtures and the simulator.

## Traceability *(mandatory)*

- **Release requirements**: [R-03](../../docs/release-alpha.md#r-03) (stable
  identities that refresh doesn't duplicate),
  [R-08](../../docs/release-alpha.md#r-08) (sync conflicts and idempotent offline
  replay)
- **Issue**: #105; unblocks #82 (spec 006 FR-017, T091) and must be settled
  before #83
- **Related ADRs**: [ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md),
  [ADR-013](../../docs/adr/013-merge-rules-tombstones-and-deletion.md),
  [ADR-016](../../docs/adr/016-shared-vault-format.md),
  [ADR-018](../../docs/adr/018-encrypted-library-store.md); spec 004 decision D10
  and FR-041

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| New identities | 16 random bytes for each new show and episode, never derived from source data | [`crates/kora-ffi/src/library.rs`](../../crates/kora-ffi/src/library.rs) `random_id`; ADR-009 |
| Refresh matching | Matches a feed's episodes to stored ones by publisher identifier, then equivalent audio address, then normalized title with the day; ambiguous candidates match nothing | [`crates/kora-feed/src/identity.rs`](../../crates/kora-feed/src/identity.rs) `reconcile` |
| One device | Two shows can't share an equivalent current or earlier address, so one device never holds the same show twice | [`crates/kora-feed/src/address.rs`](../../crates/kora-feed/src/address.rs) `equivalence_key`; spec 004 store guarantee 5; spec 006 `feed_key` table |
| Saved format | Planned migration step 1 stores each show's addresses and published identifier and each episode's matching details, but no record of joined identities, and an episode's show never changes | [spec 006 data-model.md](../006-encrypted-library-storage/data-model.md) `show_address`, `feed_key`, `episode` |
| Merge rules | The simulator's operations name shows and episodes by identity only; nothing joins two identities, and no show or episode details are shared | [`crates/kora-trust-lab/src/merge.rs`](../../crates/kora-trust-lab/src/merge.rs) `Op`; [`tests/merge_simulator.rs`](../../crates/kora-trust-lab/tests/merge_simulator.rs) |
| Sync | Not built | #83 |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: The saved library gains a record of replaced
  identities and their survivors, and keeps every matching detail of absorbed
  identities (FR-009, FR-012). It lands in spec 006's migration step 1 before
  PR 3 freezes it, so no saved library ever needs an identity migration. No
  existing saved data exists to migrate.
- **Encryption, keys, and secrets**: Matching details, including private feed
  addresses, are kept and shared only encrypted, as all library state is (ADR-016,
  FR-011). Identities stay random, so they reveal nothing about the source.
- **Interruption and recovery**: A join is one change in the library: complete
  or absent after a stop (spec 006). A device that misses a join learns it at the
  next sync, or from a fresh snapshot beyond the tombstone horizon.
- **Privacy**: No new network request, log or plaintext record. Joining runs on
  the listener's devices only; no server sees matching details.

## Out of scope

- Building sync, its transport, or its production merge code (#83).
- A listener action to join or split shows or episodes by hand.
- Changing ADR-009's matching tiers for a single device.
- Joining across different apps or libraries, or across kafkade accounts.
- Matching episodes across different shows (for example the same episode
  republished in another feed).

## Decisions

### D1: How two identities become one

- **Options**:
  - A: Join with a survivor every device picks the same way (for example the
    lowest identity), and keep each replaced identity as an alias that resolves to
    it; changes naming the alias apply to the survivor.
  - B: Derive shared identities from source data, for example a keyed hash of the
    show's address or published identifier, so devices agree from the start.
    Reverses ADR-009's "never derived"; episodes still need matching, because no
    single source key identifies them reliably.
  - C: Don't join; show duplicates as one in lists only. Listening state stays
    split between the copies.
- **Recommendation**: A. It keeps ADR-009, converges by construction, and only
  adds aliases. B changes every identity's meaning and still needs A for
  episodes; C leaves the listener's state split.
- **Status**: Accepted 2026-12-30: option A (maintainer)

### D2: When devices look for matches

- **Options**:
  - A: Whenever a device learns of a show or episode from another device (during
    sync), it applies FR-001 and FR-002 against its own library and records any
    join it finds as a change that syncs like any other.
  - B: Only during a refresh, when the device sees the feed itself.
- **Recommendation**: A. With B, two devices that never refresh after syncing
  would keep their duplicates; with A, any device that sees both identities joins
  them, and FR-005 makes the result the same everywhere.
- **Status**: Accepted 2026-12-30: option A (maintainer)

### D3: How long replaced identities are kept

- **Options**:
  - A: For the life of the library. Each is a few dozen bytes, and late changes
    under any old identity always resolve.
  - B: Until ADR-013's tombstone horizon (every device acknowledged, or 90 days),
    after which a device offline longer takes a fresh snapshot.
- **Recommendation**: A for alpha: the cost is small and it removes a class of
  late-change errors. B can follow later with its own ADR if record sizes call
  for it.
- **Status**: Accepted 2026-12-30: option A (maintainer)

### D4: Where the rules are recorded

- **Options**:
  - A: A new ADR that amends ADR-009 (identities may be joined) and ADR-013 (joins
    as a change, combined state), with both pointing to it.
  - B: Amend ADR-009 and ADR-013 directly.
- **Recommendation**: A: one place for the cross-device rules, and the accepted
  ADRs keep their history.
- **Status**: Accepted 2026-12-30: option A (maintainer)

### D5: What this feature builds

- **Options**:
  - A: The ADR, the merge simulator cases (FR-015) and the saved-format
    requirement (FR-012), recorded as a spec 006 plan revision for migration step
    1. Production joining code comes with sync (#83).
  - B: Also build joining in `kora-library` and both stores now, ahead of sync.
- **Recommendation**: A. It closes #105 and unblocks spec 006 PR 3 with the least
  code; #83 builds joining with the transport that feeds it, against the
  simulator's properties.
- **Status**: Accepted 2026-12-30: option A (maintainer)

## Approval

<!--
  Only the maintainer approves. Add a row only when the maintainer states the
  approval in the session, then update **Status** at the top
  (Draft → Accepted → Implemented). Accepting a spec doesn't authorize
  planning or implementation.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-30 | Spec | Accepted by the maintainer with the recommendations: D1 A, D2 A, D3 A, D4 A, D5 A; then `/speckit-plan` requested. |
