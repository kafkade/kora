---

description: "Tasks for spec 007: the same show or episode across devices"
---

# Tasks: The same show or episode across devices

**Input**: Design documents from `specs/007-cross-device-identity/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-30), [spec.md](spec.md)
(accepted 2026-12-30, D1–D5 as option A), [research.md](research.md) (R1–R10),
[data-model.md](data-model.md), [contracts/](contracts/), [quickstart.md](quickstart.md),
[ADR-019](../../docs/adr/019-joining-identities-across-devices.md) (Proposed)

**Tests**: Requested. The plan's Verification table names a check for each FR and
SC. Within each phase, write the tests first and see them fail.

**Organization**: By user story. All four stories are P1; they are ordered by
dependency: the episode join (US1) before shows (US2), which episodes in two
shows need; convergence (US3) and no false joins (US4) over both.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1–US4)

## Delivery

One pull request (research R10). #105 closes when it merges and the maintainer
accepts ADR-019; spec 006 PR 3 then builds Revision 5 and may merge (its FR-017,
T091).

## Evidence owners

Each Verification row in plan.md has one task that records it; TV01 only audits
that every row is filled.

| Rows | Owner |
| --- | --- |
| FR-002, FR-004 | T004 |
| FR-007 | T008 |
| FR-001, FR-008, FR-009 | T012 |
| FR-005, FR-006, FR-010, FR-015, SC-001, SC-004 | T015 |
| FR-003, SC-002, SC-003 | T018 |
| FR-012, SC-005 | T019 |
| FR-011, FR-013 | T020 |
| FR-014 | T022 |

## Path Conventions

Rust in `crates/`; decisions in `docs/adr/`; spec 006's documents in
`specs/006-encrypted-library-storage/`. The simulator's code is
`crates/kora-trust-lab/src/merge.rs` and `crates/kora-trust-lab/tests/merge_simulator.rs`;
the trust lab is development-only and never linked by the apps (spec 003). All
test data is made up.

---

## Phase 1: Setup

**Purpose**: A baseline to compare against.

- [X] T001 Run `cargo test -p kora-feed --locked` and `cargo test -p kora-trust-lab --locked --release --test merge_simulator` on `main`; record the test counts and the simulator's time on this line in `specs/007-cross-device-identity/tasks.md`, so later tasks can show nothing existing changed (done: on `main` `07c2282`, `cargo test -p kora-feed --locked` 58 passed; `merge_simulator` 3 passed in 0.19 s release, 1.05 s debug for `merge_simulator`)

---

## Phase 2: Foundational (blocks every story)

**Purpose**: The tier matching between two devices, the `Join` change with
resolution and combined state, and the simulator's catalogue and oracle.

### Tests first

- [X] T002 [P] Write `match_known` tests in `crates/kora-feed/tests/match_known.rs` from contracts/joining.md § `kora_feed::identity::match_known`: over the fixtures in `crates/kora-feed/tests/fixtures/refresh/`, `match_known` gives the same pairs as `reconcile` on the same keys; `match_known(a, b)` equals `match_known(b, a)` swapped; each identity appears at most once; a key shared by two candidates on either side matches nothing at that tier, as in `reconcile` (verified: failed to compile before T004; now 3 passed)
- [X] T003 [P] Write resolution and merge tests in a `#[cfg(test)]` module of `crates/kora-trust-lab/src/merge.rs`: data-model.md `Resolution.survivor` is the lowest identity in its component for hand-built join sets, including chains, in every insertion order; data-model.md `Resolution.replaced` never resolves to itself; a `Join` whose identities already share a survivor changes nothing (contracts/simulator.md P6); the join set only grows: after any sequence of operations, including `compact` and `restore`, every pair that resolved to one survivor still does (FR-010); applying a join to a replica that already holds both identities' registers equals replaying its log under the final resolution (P5), for each row of data-model.md § Combined state (verified: failed to compile before T005; now `merge::tests` 4 passed)

### Implementation

- [X] T004 Implement `pub fn match_known(left: &[KnownEpisode], right: &[KnownEpisode]) -> Vec<(EpisodeId, EpisodeId)>` in `crates/kora-feed/src/identity.rs`, generalizing the private `match_tier` to compare two key lists so `reconcile` and `match_known` share it; `reconcile`'s results and tests are unchanged (compare with T001's counts); until T002 passes; record FR-002 and FR-004 in plan.md § Verification (verified: `cargo test -p kora-feed --locked` 61 passed, the 58 earlier tests unchanged; FR-002 and FR-004 recorded)
- [X] T005 Add `Op::Join` to `crates/kora-trust-lab/src/merge.rs` with data-model.md `Join.kind`, `Join.a` and `Join.b`, its own tag in `encode_changes`, and `Replica` resolution as data-model.md `Resolution.survivor` and `Resolution.replaced` (union-find, lowest wins; replaced identities kept for the life of the replica, research R6); every operation resolves its identities before it applies; on a new join, `Replica` merges the absorbed identity's registers into the survivor's as data-model.md § Combined state says; `Replica::state()` reports survivors only; snapshots (`encode_snapshot`, `restore`) carry every replaced→survivor pair (data-model.md `Resolution.replaced`, research R6), and a restored replica resolves late changes through them; until T003 passes (verified: `merge::tests` 4 passed; the three earlier simulator tests pass unchanged)
- [X] T006 Build the simulator's catalogue in `crates/kora-trust-lab/tests/merge_simulator.rs` (contracts/simulator.md § Histories): a hidden catalogue of shows (data-model.md `Show.addresses`, `Show.podcast_guid`) and episodes (data-model.md `Episode.show`, `Episode.keys`), each with its matchability as contracts/simulator.md § Histories defines it; a **re-find**, where a device finds a catalogue show again through any of its addresses, as a refresh would, and recognition resolves it to the existing survivor and allocates nothing; per-device finds that allocate fresh random identities; per-device knowledge of the other devices' records as they are delivered; and the oracle that replays every change with identities mapped to their catalogue entry (P4). The existing `merge_simulator`, `merge_horizon_snapshot` and `merge_record_sizes` tests keep passing unchanged (verified: `merge_simulator_joins` and the fixtures; device refresh by catalogue index, plan Revision 2 item 2)

**Checkpoint**: Identities can be joined in the simulator, with the real tier
matching; stories can start.

---

## Phase 3: User Story 1 - A new episode found on two devices appears once (Priority: P1) 🎯 MVP

**Goal**: The same episode, found under two identities, ends as one with the
combined listening state.

**Independent Test**: `cargo test -p kora-trust-lab --locked --test merge_simulator join_episode`

### Tests for User Story 1

- [X] T007 [P] [US1] Write `join_episode_same_publisher_id`, `join_episode_same_audio` and `join_episode_title_and_day` in `crates/kora-trust-lab/tests/merge_simulator.rs` (contracts/simulator.md § Fixtures, rows 1–3): two devices find one episode of one show under different identities, record progress, an explicit seek, played and unplayed marks and an Up Next insert on either identity, and sync in every delivery order; each ends with one episode whose state matches data-model.md § Combined state (spec Story 1 scenarios 1–3) (verified: `join_episode_same_publisher_id`, `join_episode_same_audio`, `join_episode_title_and_day`, plus `join_episode_unchanged_feed`, 24 orders each)

### Implementation for User Story 1

- [X] T008 [US1] Implement episode recognition in the simulator as contracts/joining.md § Recognizing steps 2–4: after each find and each delivery, a device runs `match_known` between its own and another device's episodes of one show and records a `Join` for each pair not already one; until T007 passes; record FR-007 in plan.md § Verification (verified: T007 passes; FR-007 recorded)

**Checkpoint**: Story 1 passes: an episode found twice appears once.

---

## Phase 4: User Story 2 - A show added on two devices appears once (Priority: P1)

**Goal**: The same show, added under two identities, ends as one with all its
episodes and state.

**Independent Test**: `cargo test -p kora-trust-lab --locked --test merge_simulator join_show`

### Tests for User Story 2

- [X] T009 [P] [US2] Write `join_show_equivalent_address`, `join_show_same_guid_different_private_addresses` (contracts/simulator.md § Fixtures row 7), `join_show_removed_then_added` (row 10) and `join_show_then_refind_through_absorbed_address` in `crates/kora-trust-lab/tests/merge_simulator.rs`: one subscription after sync, episodes joined as in Story 1, the later subscription choice wins, and a re-find (T006) through an absorbed show's address resolves to the survivor and allocates nothing (spec Story 2 scenarios 1–3; FR-009; Revision 1, item 3) (verified: 4 passed, `join_show_removed_then_added` in both orders)

### Implementation for User Story 2

- [X] T010 [US2] Implement show recognition in the simulator as contracts/joining.md § Recognizing step 1: any address of each with the same `FeedAddress::equivalence_key`, or the same non-empty `podcast:guid`; show joins are recorded before their episodes' joins (verified: T009)
- [X] T011 [US2] Make a show `Join` move the absorbed show's addresses and `podcast:guid` to the survivor (data-model.md § Combined state, "Show addresses, `podcast:guid`"), so later recognition and refreshes see them; and combine subscriptions and settings per field (FR-008) (verified: T009; settings and subscriptions combine in `Replica::join`)
- [X] T012 [US2] Run T009 until it passes; record FR-001, FR-008 and FR-009 in plan.md § Verification (verified: FR-001, FR-008, FR-009 recorded)

**Checkpoint**: Story 2 passes: a show added twice appears once.

---

## Phase 5: User Story 3 - Every device agrees, whatever arrives first (Priority: P1)

**Goal**: Every device reaches the same library in any delivery order, chains and
late changes included.

**Independent Test**: `cargo test -p kora-trust-lab --locked --test merge_simulator` (10,000 seeds)

### Tests for User Story 3

- [X] T013 [P] [US3] Write `join_chain_three_devices` (contracts/simulator.md § Fixtures row 9), `join_late_change_under_replaced_identity`, `join_same_match_on_two_devices` and `join_restore_snapshot_after_join` (device A joins X and Y and compacts; device C, offline past the horizon, restores A's snapshot, then delivers a change made under Y, which applies to the survivor) in `crates/kora-trust-lab/tests/merge_simulator.rs` (spec Story 3 scenarios 1–3; spec edge case "Devices beyond the tombstone horizon"; FR-006) (verified: 4 passed, `join_restore_snapshot_after_join` included)

### Implementation for User Story 3

- [X] T014 [US3] Extend the seeded runner in `crates/kora-trust-lab/tests/merge_simulator.rs` to two or three devices with separate finds, offline stretches and changes under identities replaced meanwhile, delivered in shuffled orders; check P1, P4, P5 and P6 (contracts/simulator.md § Properties) for every seed; `KORA_MERGE_SEEDS` and `KORA_MERGE_SEED` work as today and a failure names its seed (verified: `merge_simulator_joins` 10,000 seeds pass; 12,944 show and 25,899 episode joins)
- [X] T015 [US3] Run `cargo test -p kora-trust-lab --locked --test merge_simulator` until T013 and the 10,000-seed run pass; record FR-005, FR-006, FR-010, FR-015, SC-001 and SC-004 in plan.md § Verification with the seed count and time; record the default run's time beside T001's baseline, and if it is over twice the baseline, propose fewer default seeds or a split test before continuing (verified: 20 passed; debug 5.94 s against a 1.05 s baseline, over the budget: plan Revision 2 item 1 proposes a new one, 10,000 seeds kept as SC-001 requires)

**Checkpoint**: Story 3 passes: devices converge.

---

## Phase 6: User Story 4 - kora never attaches one episode's state to another (Priority: P1)

**Goal**: Nothing uncertain is joined.

**Independent Test**: `cargo test -p kora-trust-lab --locked --test merge_simulator join_ambiguous`

### Tests for User Story 4

- [X] T016 [P] [US4] Write `join_ambiguous_shared_title_and_day`, `join_ambiguous_reused_publisher_id`, `join_ambiguous_private_addresses_without_guid` and `join_ambiguous_alike_episodes_in_unjoined_shows` in `crates/kora-trust-lab/tests/merge_simulator.rs` (contracts/simulator.md § Fixtures rows 4, 5, 6 and 8): no join in any delivery order, each identity keeps its own state (spec Story 4 scenarios 1–3) (verified: 4 passed)

### Implementation for User Story 4

- [X] T017 [US4] Seed the catalogue in T014's runner with ambiguous pairs (shared titles and days, reused publisher identifiers, the same show through different private addresses) and check P2 and P3 for every seed (verified: the seeded catalogue has reused ids, shared titles and days and identical siblings; 10,349 unmatchable entries found more than once, none joined)
- [X] T018 [US4] Run until T016 and the seeded run pass; record FR-003, SC-002 and SC-003 in plan.md § Verification (verified: FR-003, SC-002, SC-003 recorded; mutation checks fail P2, P3 and P1 as expected)

**Checkpoint**: Story 4 passes: no false join.

---

## Phase 7: Polish and cross-cutting

**Purpose**: The saved format, the decision record, and the documents.

- [X] T019 Propose spec 006 Revision 5 in `specs/006-encrypted-library-storage/plan.md` § Revisions, marked proposed: migration step 1 gains the table data-model.md § Saved library `identity_join` (`identity_join.replaced`, `identity_join.survivor`, `identity_join.kind`) and the changed `episode.show` rule; mark both as proposed in `specs/006-encrypted-library-storage/data-model.md`; add a PR 3 task to `specs/006-encrypted-library-storage/tasks.md` that builds them, with a failing-first test of data-model.md § Applying a join locally as one transaction, before T092 freezes step 1; review that nothing else in step 1 would have to change an identity for sync; record FR-012 and SC-005 in plan.md § Verification (done: spec 006 plan Revision 5 (proposed), data-model.md `identity_join` and `episode.show` marked proposed, T101 added to PR 3)
- [X] T020 Review `crates/kora-feed/src/identity.rs`, `crates/kora-trust-lab/src/merge.rs` and ADR-019: a `Join` holds only data-model.md `Join.kind`, `Join.a` and `Join.b`; no identity is derived from source data; matching details appear only in data-model.md `Show.addresses`, `Show.podcast_guid` and `Episode.keys`, which sync encrypts; record FR-011 and FR-013 in plan.md § Verification (done: FR-011 and FR-013 recorded)
- [X] T021 [P] Run `KORA_MERGE_SEEDS=100000 cargo test -p kora-trust-lab --locked --release --test merge_simulator` once and record the result and time in plan.md § Verification (SC-001); fill ADR-019's Evidence section in `docs/adr/019-joining-identities-across-devices.md` with links to the results, leaving its status Proposed (verified: 100,000 seeds passed in 8.89 s release; ADR-019 § Evidence filled, still Proposed)
- [X] T022 Only after the maintainer accepts ADR-019: set its status to Accepted with the date, add a status note pointing to it in `docs/adr/009-podcast-identity-and-reconciliation.md` and `docs/adr/013-merge-rules-tombstones-and-deletion.md`, update its row in `docs/adr/README.md`, and record FR-014 in plan.md § Verification; until then, record FR-014 as Blocked: awaiting acceptance (done 2026-12-30: ADR-019 accepted by the maintainer; FR-014 recorded)
- [X] T023 [P] Document `match_known` in `crates/kora-feed/README.md` and the join cases in `crates/kora-trust-lab/README.md` (done: `crates/kora-feed/README.md`, `crates/kora-trust-lab/README.md`)
- [X] T024 Run every check in AGENTS.md § Changes and checks that this change touches (`cargo fmt --all -- --check`, both `cargo test --workspace` runs, `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo build --workspace --all-features --locked`, `python3 scripts/check-boundaries.py`, `python3 -m unittest discover -s scripts`, `npx --no-install markdownlint-cli2@0.24.2`); no Apple check is needed, since nothing in `apple/` or `kora-ffi` changes (verified: fmt, clippy, build, both workspace test runs, boundaries, script tests and markdownlint passed)

---

## Phase 8: Verification and documentation

- [X] TV01 Audit plan.md § Verification: every row filled by its owner in § Evidence owners, with command, result and evidence; every Blocked entry names its gate; fill nothing itself (done: every row filled; FR-014 passed once ADR-019 was accepted)
- [X] TV02 Confirm no `CHANGELOG.md` entry is due (no user-facing change) and that every document this feature touches links ADR-019 (done: no user-facing change, so no CHANGELOG entry; ADR-019 is linked from the spec, plan, READMEs and spec 006 Revision 5)
- [X] TV03 Propose #105's checklist updates to the maintainer from the recorded evidence, without editing the issue (done: proposed in the implementation report, #105 not edited)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none.
- **Foundational (Phase 2)**: T002 and T003 first; T004 after T002; T005 after
  T003; T006 after T005. Blocks every story.
- **US1 (Phase 3)**: needs Phase 2.
- **US2 (Phase 4)**: needs US1's recognition (T008), since joined shows join their
  episodes.
- **US3 (Phase 5)** and **US4 (Phase 6)**: need US1 and US2; T017 extends T014's
  runner.
- **Polish (Phase 7)**: T019 and T020 after the stories; T021 after T015 and T018;
  T022 waits for the maintainer.
- **Verification (Phase 8)**: last.

### User Story Dependencies

```text
T001 → Foundational (T002–T006) → US1 (T007–T008) → US2 (T009–T012) ─┬─ US3 (T013–T015)
                                                                    └─ US4 (T016–T018) → Polish → TV
```

### Within Each User Story

- Tests first, and see them fail.
- `kora-feed` before the simulator; the simulator's rules (`merge.rs`) before its
  runner and fixtures.

### Parallel Opportunities

- T002 and T003 (different crates).
- T007, T009, T013 and T016 are separate tests in one file: write them one after
  another, but each is independent of the others' implementation.
- T021 and T023 beside T019 and T020.

---

## Parallel Example: Foundational

```bash
Task: "Write match_known tests in crates/kora-feed/tests/match_known.rs"
Task: "Write resolution and merge tests in crates/kora-trust-lab/src/merge.rs"
```

## Parallel Example: Polish

```bash
Task: "Run the 100,000-seed release run and fill ADR-019's Evidence section"
Task: "Document match_known and the join cases in the crate READMEs"
```

---

## Implementation Strategy

### MVP First (User Story 1)

1. T001, then Phase 2.
2. US1: an episode found on two devices appears once.
3. **Stop and validate** with `cargo test -p kora-trust-lab --locked --test merge_simulator join_episode`.

### Incremental Delivery

1. Foundational and US1: episode joins.
2. US2: show joins.
3. US3 and US4: convergence and no false joins across 10,000 seeds.
4. Polish: spec 006 Revision 5, the ADR's evidence, documents.

All in one pull request; #105 closes with it and ADR-019's acceptance.

---

## Requirement coverage

| Requirement | Tasks |
| --- | --- |
| FR-001 | T009, T010, T012 |
| FR-002 | T002, T004, T008 |
| FR-003 | T002, T016, T017, T018 |
| FR-004 | T002, T004 |
| FR-005 | T003, T005, T013, T014, T015 |
| FR-006 | T005, T013, T014, T015 |
| FR-007 | T003, T005, T007, T008 |
| FR-008 | T009, T011, T012 |
| FR-009 | T009, T011, T012 |
| FR-010 | T003, T013, T015 |
| FR-011 | T020 |
| FR-012 | T019 |
| FR-013 | T020 |
| FR-014 | T021, T022 |
| FR-015 | T006, T014, T015 |
| SC-001 | T014, T015, T021 |
| SC-002 | T017, T018 |
| SC-003 | T016, T017, T018 |
| SC-004 | T006, T014, T015 |
| SC-005 | T019 |

## Notes

- [P] tasks = different files, no dependencies
- [Story] label maps task to specific user story for traceability
- Verify tests fail before implementing
- Avoid: vague tasks, same file conflicts, cross-story dependencies that break independence

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.
