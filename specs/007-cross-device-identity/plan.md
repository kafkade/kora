# Implementation Plan: The same show or episode across devices

**Branch**: `007-cross-device-identity` | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/007-cross-device-identity/spec.md`
(accepted 2026-12-30, decisions D1 to D5 as option A)

## Summary

Decide and prove how kora recognizes and joins two identities for one show or
episode across devices, so sync (#83) converges and the saved library (spec 006)
can start without a later identity migration:

- **Rules** ([ADR-019](../../docs/adr/019-joining-identities-across-devices.md),
  Proposed): recognize by the rules refresh already uses; record each match as a
  `Join` change; the lowest identity survives; every change applies to its
  survivor; state combines by ADR-013's rules; replaced identities are kept.
- **Code**: one pure function in `kora-feed`, `match_known`, that runs ADR-009's
  tiers between two devices' stored episode details, sharing `reconcile`'s tier
  code.
- **Evidence**: the trust lab's seeded merge simulator gains separately found shows
  and episodes, `Join` changes, an oracle and ambiguity fixtures (10,000 seeds).
- **Saved format**: a spec 006 plan revision (Revision 5) adds `identity_join` and
  a changed `episode.show` rule to migration step 1, which spec 006 PR 3 builds.

One pull request. #105 closes when it merges with ADR-019 accepted; spec 006 PR 3
can then merge (its FR-017).

**Spec impact**: none to this spec. Spec 006 gets Revision 5 (data model and plan),
proposed in this feature's PR for the maintainer to accept separately.

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned, edition 2024). Unchanged.

**Primary Dependencies**: None new. `kora-feed` and the development-only
`kora-trust-lab`, which already depends on it.

**Storage**: None in this feature. The saved-format change is spec 006's
migration step 1 ([data-model.md](data-model.md) § Saved library).

**Testing**: `cargo test` for `kora-feed` (`match_known` against `reconcile`'s
fixtures, symmetry) and `kora-trust-lab`'s merge simulator (properties P1 to P6,
join fixtures), seeded and replayable ([contracts/simulator.md](contracts/simulator.md)).

**Target Platform**: Host (macOS and Linux CI). No app change.

**Project Type**: Shared Rust library rules plus a development-only simulator

**Performance Goals**: The default 10,000-seed run stays under 15 s in a debug
build, well inside ordinary CI's `Validate` job (Revision 2 item 1; measured
5.94 s); a 100,000-seed release run is recorded once.

**Constraints**: Identities stay random (FR-013); no I/O in `kora-feed`; the trust
lab stays out of every app; made-up data only.

**Scale/Scope**: 1 new public function, 1 new simulator operation, 6 properties,
15 fixtures, 1 ADR, 1 spec 006 revision, 1 pull request.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Pre-research | Post-design |
| --- | --- | --- | --- |
| I. AGENTS.md: Non-negotiable boundaries | Rust owns identity and merge rules; `kora-feed` stays pure; identities caller-allocated and never derived (ADR-009); private addresses only encrypted; trust lab never linked | Pass | Pass: `match_known` is pure; matching details travel only in sync's encryption |
| I. AGENTS.md: Changes and checks | Typed, table-driven tests; existing commands and CI jobs | Pass | Pass: new tests run inside `cargo test --workspace` |
| I. AGENTS.md: Git Policy | Agents stage and propose commits | Pass | Pass |
| II. Product truth and scope | R-03 and R-08; sync itself stays #83 | Pass | Pass: no sync transport or app change |
| III. Approval gates | Spec accepted 2026-12-30; plan, ADR-019, tasks and implementation separately; the spec 006 revision separately | Pass | Pass |
| IV. Evidence over claims | Every FR and SC has a named check | Pass | Pass: Verification below |
| V. Git and tracker boundaries | No issue changes; the maintainer closes #105 | Pass | Pass |
| VI. Specs are not releases | No user-facing change, so no `CHANGELOG.md` entry | Pass | Pass |

**Policy changes that approving this plan approves**: none. The trust lab and
`kora-feed` keep their dependencies; `scripts/check-boundaries.py` is unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/007-cross-device-identity/
├── spec.md
├── plan.md                    # this file
├── research.md                # Phase 0
├── data-model.md              # Phase 1
├── quickstart.md              # Phase 1
├── contracts/
│   ├── joining.md             # recognizing, joining, match_known
│   └── simulator.md           # properties P1 to P6 and fixtures
├── checklists/requirements.md
└── tasks.md                   # /speckit-tasks, not created here
docs/adr/019-joining-identities-across-devices.md   # Proposed with this plan
```

### Source Code (repository root)

```text
crates/kora-feed/
├── src/identity.rs            # match_known, sharing reconcile's tier code
└── tests/                     # match_known against reconcile's fixtures; symmetry
crates/kora-trust-lab/
├── src/merge.rs               # Op::Join, resolution, register merge on join
└── tests/merge_simulator.rs   # separately found shows and episodes, oracle, P1–P6, join_ fixtures
docs/adr/
├── 009-podcast-identity-and-reconciliation.md   # status note → ADR-019 (on acceptance)
├── 013-merge-rules-tombstones-and-deletion.md   # status note → ADR-019 (on acceptance)
├── 019-joining-identities-across-devices.md
└── README.md                  # index row
specs/006-encrypted-library-storage/
├── plan.md                    # Revision 5 (proposed): identity_join, episode.show rule
├── data-model.md              # the same, marked proposed
└── tasks.md                   # a PR 3 task to build it
```

**Structure Decision**: The rules sit beside the code they extend: tier matching
in `kora-feed` (ADR-009's home), merge rules in the trust lab's simulator
(ADR-013's evidence). Production joining code waits for #83 (D5 A).

## Complexity Tracking

No violations.

## Architecture decisions

- [ADR-019](../../docs/adr/019-joining-identities-across-devices.md) (Proposed):
  identities may be joined; recognition by refresh's rules; joins as changes;
  lowest identity survives; state combined by ADR-013; replaced identities kept;
  joins in the saved format from step 1.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: None here. Spec 006 Revision 5 puts
  `identity_join` and the `episode.show` rule in migration step 1 before PR 3
  freezes it, so no saved library needs an identity migration (FR-012, SC-005).
  Sync's change log and Lamport device tiebreak stay #83's, added as later steps
  that change no identity.
- **Failure and interruption handling**: Applying a join in the saved library is
  one transaction (data-model.md § Applying a join locally), complete or absent
  after a stop. A device that misses a `Join` learns it at the next sync or from a
  snapshot.
- **Security boundaries**: A `Join` carries only a kind and two random identities.
  Matching details, including private addresses, are shared only in sync's
  end-to-end encrypted records (FR-011). No new log, message or plaintext record.
- **Unchanged guarantees**: one device never holds two identities for one show or
  episode (spec 004); refresh matching (ADR-009) is unchanged on one device;
  ADR-013's rules for one identity are unchanged; nothing ships in the apps.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | Simulator fixtures: private addresses without and with `podcast:guid`; P2 for shows | Pass | `cargo test -p kora-trust-lab --locked --test merge_simulator join_show`: `join_show_equivalent_address`, `join_show_same_guid_different_private_addresses` joined; `join_ambiguous_private_addresses_without_guid` kept apart; P2 for shows over 10,000 seeds |
| FR-002 | `cargo test -p kora-feed --locked --test match_known` (`match_known` agrees with `reconcile`); fixture "alike episodes in shows that aren't joined" | Pass | macOS 27.3, Apple Silicon, Rust 1.100.1, 2026-12-30: `cargo test -p kora-feed --locked --test match_known` 3 passed (agrees with `reconcile` on its ten fixtures); `join_ambiguous_alike_episodes_in_unjoined_shows` passed |
| FR-003 | Ambiguity fixtures; P3 | Pass | `join_ambiguous_shared_title_and_day` and `join_ambiguous_private_addresses_without_guid` stay apart in 24 orders; `join_ambiguous_reused_publisher_id` skips the reused id and joins by title and day; P3 over 10,000 seeds (10,349 unmatchable entries found more than once, none joined) |
| FR-004 | `match_known` symmetry test; P1 | Pass | `match_known` `symmetric_and_one_to_one`; P1 (every device the same joins) over 10,000 seeds |
| FR-005 | P1; chain fixture | Pass | `merge::tests::survivor_is_the_lowest_in_every_order` (all 6 orders); `join_chain_three_devices` resolves to the lowest of three; P1 over 10,000 seeds |
| FR-006 | P4 with late changes under replaced identities | Pass | `join_late_change_under_replaced_identity`, `join_restore_snapshot_after_join`; P4 over 10,000 seeds with changes under replaced identities |
| FR-007 | P4, P5 | Pass | `join_episode_*` (4 fixtures, 24 orders): progress, Up Next and the later played choice end on one episode; `merge::tests::merging_on_a_join_equals_replay_under_the_resolution` (13 rotations); P4 |
| FR-008 | P4; "removed then added again" fixture | Pass | `join_show_removed_then_added` (both orders of add and remove); P4 over subscriptions and settings |
| FR-009 | Simulator: `join_show_then_refind_through_absorbed_address` (a re-find through an absorbed show's address resolves to the survivor) | Pass | `join_show_then_refind_through_absorbed_address`: a re-find through the absorbed address allocates nothing and resolves to the survivor |
| FR-010 | P6; T003's grow-only test | Pass | P6 (duplicates and a second recognition change nothing; `join_same_match_on_two_devices`); `merge::tests::joins_only_grow` through `compact` and `restore` |
| FR-011 | Review: `Join` holds only kind and identities; data-model.md § Shared records | Pass | Review (T020): `Op::Join` holds only `kind`, `a`, `b` (`crates/kora-trust-lab/src/merge.rs`); matching details are only in the simulator's records, standing for sync's encrypted records (data-model.md `Show.addresses`, `Show.podcast_guid`, `Episode.keys`) |
| FR-012 | Review: spec 006 Revision 5 adds `identity_join` and the `episode.show` rule to step 1 | Pass (proposed for spec 006) | Spec 006 plan Revision 5 (proposed) adds `identity_join` and the `episode.show` rule to migration step 1, reviewed against every step 1 table; spec 006 T101 builds it before T092 freezes step 1, once Revision 5 is accepted |
| FR-013 | Review: no identity derived from source data in ADR-019 or code | Pass | Review (T020): identities come only from a random source (`World::new_id`, `kora-ffi`'s `random_id`); `match_known` returns the caller's identities; ADR-019 says none is derived |
| FR-014 | ADR-019 accepted by the maintainer; ADR-009 and ADR-013 point to it | Pass (2026-12-30) | ADR-019 accepted by the maintainer; ADR-009 and ADR-013 carry status notes pointing to it, and the ADR index row says Accepted |
| FR-015 | `cargo test -p kora-trust-lab --locked --test merge_simulator` | Pass | macOS 27.3, Apple Silicon, Rust 1.100.1, 2026-12-30: `cargo test -p kora-trust-lab --locked --test merge_simulator` 20 passed (16 `join_` fixtures, `merge_simulator_joins`, and the three earlier tests unchanged) |
| SC-001 | P1 over 10,000 seeds | Pass | macOS 27.3, Apple Silicon, Rust 1.100.1, 2026-12-30: P1 over 10,000 seeds (default, debug 5.94 s) and 100,000 seeds (release, 8.89 s) |
| SC-002 | P2 over 10,000 seeds | Pass | P2 over 10,000 and 100,000 seeds: every matchable entry is one identity (277,879 found more than once at 100,000) |
| SC-003 | P3 and every ambiguity fixture | Pass | P3 and the four `join_ambiguous_` fixtures: no false join; a mutation joining by title alone fails P3 at seed 5 |
| SC-004 | P4 over 10,000 seeds | Pass | P4 over 10,000 and 100,000 seeds against the oracle; a mutation keeping the survivor's value on a join fails |
| SC-005 | Review of spec 006 Revision 5 against migration step 1 | Pass (proposed for spec 006) | Review of spec 006 Revision 5 against migration step 1: no other table holds an identity a join would rewrite |

## Revisions

### Revision 1 (2026-12-30, after `/speckit-analyze`)

Accepted by the maintainer. Items 1 to 4 change the design without changing a
decision (D1–D5 stay option A); the rest are corrections.

| # | Finding | Change |
| --- | --- | --- |
| 1 | I1: Combined state kept absorbed episodes' matching details, which the saved format deletes | Only the survivor's matching details are kept; recognition resolves replaced identities first (data-model.md § Combined state, research R7, contracts/joining.md step 2) |
| 2 | U1: P2's "the rules can match" was undefined | "Matchable", computed from the hidden catalogue (contracts/simulator.md § Histories; T006) |
| 3 | U2: the simulator had no refresh | A re-find through any address resolves to the survivor (T006, T009; FR-009 row) |
| 4 | U3: a removed show's records weren't said to be kept | They stay shared until the tombstone horizon; keeping them is #83's, an additive change that touches no identity (data-model.md § Shared records) |
| – | I2, C1, C2, I3, I4, G1, A1, T1 | Snapshots carry replaced identities (T005, data-model § Resolution); shared-record fields named and cited (T006, T020); a restore-after-join fixture (T013); `--test match_known`; five more fixtures (15); a grow-only check (T003); a time budget (T015); "matching details" used in prose |

### Revision 2 (proposed 2026-12-30 by the agent during implementation; accepted 2026-12-30)

| # | Found | Built | Proposed change |
| --- | --- | --- | --- |
| 1 | T015's budget (the default run under twice T001's baseline) can't hold with SC-001's 10,000 seeds: the merge simulator's test binary went from 1.05 s to about 7 s in a debug build (`merge_simulator_joins` 5.94 s), and from 0.19 s to 0.93 s in release | 10,000 seeds kept, as SC-001 requires | Replace the budget with "the default run stays under 15 s in a debug build", well inside CI's Validate job |
| 2 | A device's refresh in the simulator allocates for catalogue episodes it hasn't found itself, by catalogue index, rather than running `reconcile` against its library, which after sync also holds other devices' unjoined identities | As built: it models spec 004's one-device guarantee directly, and the cross-device matching under test is `match_known`'s | Note it in contracts/simulator.md § Histories; #83's production code refreshes against its joined library |
| 3 | Fixtures that change a feed's details between two devices' finds can't use P2, whose matchability reads the catalogue's current details | Those fixtures (`join_episode_*` with a changed feed, the first two `join_ambiguous_`) assert their outcome directly and run P1 and P3 to P6 | Note it in contracts/simulator.md § Fixtures |
| 4 | The seeded runner's oracle can only compare state for entries that ended as one identity | P4 compares those; P2 requires every matchable entry to be among them, and P3 that no other is wrongly joined | None |

## Approval

<!--
  Only the maintainer approves. Implementation needs its own explicit
  authorization, recorded as a separate row.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-30 | Plan | Accepted by the maintainer; then `/speckit-tasks` requested. ADR-019 stays Proposed until the evidence is in. Implementation not yet authorized. |
| 2026-12-30 | Revision 1 | Accepted by the maintainer after `/speckit-analyze`: items 1–4 and the corrections, with U3 left to #83. Implementation not yet authorized. |
| 2026-12-30 | Implementation | Authorized by the maintainer (`/speckit-implement`). |
| 2026-12-30 | ADR-019 | Accepted by the maintainer, after the evidence in PR #128. |
| 2026-12-30 | Revision 2 | Accepted by the maintainer: items 1–4 as built. |
