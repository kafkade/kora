---

description: "Tasks for spec 005: foundation evidence behind #75"
---

# Tasks: Foundation evidence for the Apple-first alpha

**Input**: Design documents from `specs/005-foundation-evidence/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-27), [spec.md](spec.md)
(accepted 2026-12-27: D1 A, D2 A, D3 A with B as fallback),
[research.md](research.md), [data-model.md](data-model.md),
[contracts/evidence-record.md](contracts/evidence-record.md),
[quickstart.md](quickstart.md)

**Tests**: None requested. Verification is by the checks in
[quickstart.md](quickstart.md); each task records its result in
`specs/005-foundation-evidence/evidence.md`.

**Organization**: Tasks are grouped by user story. User Story 1's record is
drafted first (items 2–4) and completed last (Phase 7), because it assembles
the results of Stories 2–4 and is posted only after the maintainer merges.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies)
- **[Story]**: Which user story this task belongs to (US1–US4)

## Path Conventions

- Kora paths are relative to the kora repository root.
- `github-infra:` paths are in the private `kafkade/github-infra` checkout at
  `~/dev/kafkade/github-infra`, changed on that repository's own branch and
  proposed as its own commit.

---

## Phase 1: Setup

**Purpose**: The draft record every story writes into.

- [x] T001 Create `specs/005-foundation-evidence/evidence.md` in the shape of [contracts/evidence-record.md](contracts/evidence-record.md): marker comment, a summary table, one section per acceptance item with the checkbox text copied unchanged from #75 (`gh issue view 75 --json body`) for data-model.md `AcceptanceItem.Number` and `AcceptanceItem.Statement`, an empty drift table with data-model.md `DriftFinding.Pair`, `DriftFinding.Finding` and `DriftFinding.Outcome` columns, and a "For the maintainer" section (verified: evidence.md follows contracts/evidence-record.md; checkbox text from `gh issue view 75`)
- [x] T002 Record in the header of `specs/005-foundation-evidence/evidence.md` that this is a branch draft against base commit `git merge-base main HEAD` plus this branch's uncommitted changes, and that the posted version uses the merge commit (research R1, data-model.md `AcceptanceItem.Commit`) (verified: header names 509f84b on base 7cfe284)

**Checkpoint**: The draft record exists with all five items Pending.

---

## Phase 2: Foundational

None. The stories share only `evidence.md`, created in Phase 1.

---

## Phase 3: User Story 1 - Close #75 on recorded evidence (Priority: P1) 🎯 MVP, part 1: draft

**Goal**: Evidence for the repository-checkable items (2, 3 and 4) is in the
draft record.

**Independent Test**: Rerun any command recorded under items 2–4 on the same
commit and get the recorded result.

- [x] T003 [P] [US1] Run the nine commands in [quickstart.md](quickstart.md) § Repository checks and record each under items 2 and 4 in `specs/005-foundation-evidence/evidence.md` as an entry in data-model.md `AcceptanceItem.Checks`, shaped as a data-model.md `Check` (`Check.Command`, `Check.Result`, `Check.Detail` with test and file counts); the boundary check's package list goes under item 2 (FR-007) (verified: all nine passed; 124 tests per feature mode, 26 script tests)
- [x] T004 [P] [US1] Record under item 4 in `specs/005-foundation-evidence/evidence.md` the `ci-pass` job's name and `needs` from `.github/workflows/ci.yml`, and the latest `main` CI run (`gh run list --branch main --workflow CI --limit 1`) (FR-008) (verified: CI Pass needs 7 jobs; latest main run 52174369298 failed (Apple apps))
- [x] T005 [P] [US1] Run the two shared-parser commands in [quickstart.md](quickstart.md) § Repository checks and record them under item 3 in `specs/005-foundation-evidence/evidence.md`, with a note that the dormant player's own build is out of scope per D2 and tracked in #97 (FR-009) (verified: kora_feed:: in podcast.rs and opml.rs; no parser crates in legacy Cargo.toml)
- [x] T006 [US1] Set data-model.md `AcceptanceItem.Result` for items 2, 3 and 4 in `specs/005-foundation-evidence/evidence.md` from their checks, using the data-model rule (item 2 stays Pending until US3's infrastructure checks are in) (verified: item 3 Passed, item 4 Failed (CI), item 2 Blocked)

**Checkpoint**: Items 3 and 4 have results; item 2 awaits US3.

---

## Phase 4: User Story 2 - The scope documents agree with each other (Priority: P1)

**Goal**: The FR-003 document pairs agree, wording drift is fixed, and scope
drift is a recorded decision.

**Independent Test**: Follow [quickstart.md](quickstart.md) § Documents; each
pair agrees, and the roadmap-coverage command prints only `113`.

- [x] T007 [US2] Cross-check pairs 1–3 in [quickstart.md](quickstart.md) § Documents (`PRODUCT.md` and `docs/release-alpha.md`; ADRs 006–008 and `docs/release-alpha.md`; `docs/release-alpha.md` and `ROADMAP.md`) and add one data-model.md `DriftFinding` row per disagreement to `specs/005-foundation-evidence/evidence.md` (verified: pairs 1–3; drift rows recorded)
- [x] T008 [P] [US2] Run the overclaim search in [quickstart.md](quickstart.md) § Documents over `PRODUCT.md`, `README.md`, `ROADMAP.md` and `docs/release-alpha.md`; judge each hit against code or tests, and correct any claim of planned work as implemented in place (FR-011); record each correction as a `DriftFinding` with `DriftFinding.Outcome` Fixed in `specs/005-foundation-evidence/evidence.md` (verified: no overclaims among the hits)
- [x] T009 [US2] Add rows for #104 (no contract ID: show "—"), #105 (R-03, R-08) and #106 (R-07, N-04) to the alpha table in `ROADMAP.md`, placed in the order #113 gives them, using the table's existing link and wording style (research R5) (verified: ROADMAP.md rows added in #113 order)
- [x] T010 [P] [US2] Update `.specify/memory/constitution.md`: rename "Git and remote policy" to "Git Policy" under "Principle sections", replace principle V with the wording of principle V in `.specify/presets/kafkade/templates/constitution-template.md`, and set the version line to 1.0.1 with Last Amended 2026-12-27 (research R2, FR-005) (verified: constitution 1.0.1; section list matches `grep '^## ' AGENTS.md`)
- [x] T011 [US2] Cross-check pairs 4–6 in [quickstart.md](quickstart.md) § Documents (`ROADMAP.md` with #113 and the milestones; `AGENTS.md` with the constitution; `AGENTS.md` with `CONTRIBUTING.md`), run the roadmap-coverage command (FR-006), run `grep -n '^## ' AGENTS.md` against the constitution's section list (FR-005), and record the results and any `DriftFinding` rows in `specs/005-foundation-evidence/evidence.md` (verified: pairs 4–6; roadmap coverage prints only 113)
- [x] T012 [US2] Fix the remaining wording drift found by T007 and T011 in the files concerned; record scope drift as `DriftFinding.Outcome` Decision with the question for the maintainer in `specs/005-foundation-evidence/evidence.md`; then set item 1's `AcceptanceItem.Result` (FR-004) (verified: ADR-008 status, contract header, ROADMAP wording fixed; infra adoption recorded as Decision; item 1 Passed)

**Checkpoint**: Item 1 has a result; every drift row is Fixed or Decision.

---

## Phase 5: User Story 3 - The dormant code stays out and cannot publish (Priority: P2)

**Goal**: Nothing in the repository or its infrastructure can publish a
package (D1).

**Independent Test**: In github-infra, the kora configuration no longer
manages a registry token and still formats and validates; in kora, the
boundary check passes.

- [x] T013 [US3] In `github-infra:` run `git switch main`, `git pull --ff-only`, then `git switch -c kora-drop-registry-token`; leave any unrelated local changes alone and list them in the completion report (verified: github-infra branch kora-drop-registry-token from main; no unrelated changes)
- [x] T014 [US3] Remove `actions_secret_names` and `actions_secret_values` from the `module "kora"` block in `github-infra:repos/kora/main.tf` (research R3) (verified: secret block removed from repos/kora/main.tf)
- [x] T015 [US3] Remove the `cargo_registry_token` variable from `github-infra:repos/kora/variables.tf`, and confirm `grep -rn cargo_registry_token github-infra:repos/kora` finds nothing; leave `github-infra:.env.example` unchanged because anvil uses the same variable (research R3) (verified: `grep -rn cargo_registry_token repos/kora` finds nothing)
- [x] T016 [P] [US3] Update `github-infra:repos/kora/README.md`: kora no longer manages a publishing credential, and the next plan is expected to show exactly one change, deleting kora's `CARGO_REGISTRY_TOKEN` Actions secret (verified: README updated; reworded per plan Revision 1 (no state, gh secret delete))
- [x] T017 [US3] Run `tofu -chdir=repos/kora fmt -check`, `tofu -chdir=repos/kora init -backend=false` and `tofu -chdir=repos/kora validate` from the `github-infra:` root; record the results under item 2 in `specs/005-foundation-evidence/evidence.md`; set item 2's `AcceptanceItem.Result`; then stage the github-infra change and propose its commit as `/speckit-git-commit` describes (never read `.env`, never run `op`) (verified: fmt, init -backend=false, validate passed; github-infra change staged)

**Checkpoint**: Item 2 has a result; the github-infra change is staged for its own review.

---

## Phase 6: User Story 4 - Tracker and infrastructure match the documents (Priority: P3)

**Goal**: Milestones, labels and the infrastructure definition agree; the
credentialed plan is ready for the maintainer.

**Independent Test**: The comparisons in [quickstart.md](quickstart.md)
§ Tracker and infrastructure match; the maintainer's plan shows only the
secret's deletion.

- [x] T018 [P] [US4] Compare `gh api 'repos/kafkade/kora/milestones?state=all'` (titles, open or closed state, descriptions) with `ROADMAP.md`, `docs/release-alpha.md` and `github-infra:repos/kora/milestones.tf`; record checks and any `DriftFinding` rows under item 5 in `specs/005-foundation-evidence/evidence.md` (verified: milestone states and descriptions match docs and milestones.tf)
- [x] T019 [P] [US4] Run the label and secret-name commands in [quickstart.md](quickstart.md) § Tracker and infrastructure, compare the labels with `github-infra:repos/kora/main.tf`, explain any live-only label (built-in or shared-module), and record under item 5 in `specs/005-foundation-evidence/evidence.md` (verified: all defined labels exist; secret listed by name only)
- [x] T020 [US4] Run `./scripts/bootstrap.sh --repo kora --dry-run` from the `github-infra:` root and record under item 5 in `specs/005-foundation-evidence/evidence.md` which resources it would import (none expected) (verified: 47 imports, 0 in state; led to plan Revision 1)
- [x] T021 [US4] Under "For the maintainer" in `specs/005-foundation-evidence/evidence.md`, mark item 5 `Blocked: needs the maintainer's credentials`, with `op run --env-file .env -- tofu -chdir=repos/kora plan` from the github-infra root and the satisfying result (one deletion, kora's `CARGO_REGISTRY_TOKEN`); add D3's fallback: if the maintainer can't run it soon, a drafted github-infra issue title and body for the adoption, to be created only with authorization (FR-002) (verified: For the maintainer section with commands and draft github-infra issue)

**Checkpoint**: All five items have a result or a precise Blocked entry.

---

## Phase 7: User Story 1 - Close #75 on recorded evidence (Priority: P1), part 2: post

**Goal**: The record describes the merged commit and is on #75.

**Independent Test**: The posted comment matches the contract, names the merge
commit and its CI run, and its commands reproduce on that commit.

**Prerequisite**: The maintainer has committed and merged this branch.

- [x] T022 [US1] Run `git switch main` and `git pull --ff-only`; rerun every non-credentialed check from [quickstart.md](quickstart.md) on the merge commit; compose the #75 comment from `specs/005-foundation-evidence/evidence.md` with that commit and its CI run link (data-model.md `AcceptanceItem.Commit`), in a session-workspace file rather than a new repository change (verified: all checks passed on c01a90e; comment composed outside the repository)
- [x] T023 [US1] Only after the maintainer authorizes it in the session, post the comment with `gh issue comment 75 --body-file <file>`; never close #75 (FR-012) (verified: posted as [the #75 comment](https://github.com/kafkade/kora/issues/75#issuecomment-8140547000) with the maintainer's authorization; #75 left open)
- [x] T024 [US1] After the maintainer runs the infrastructure plan and apply, edit the comment found by its `<!-- kora-foundation-evidence -->` marker: record the plan result, confirm with `gh secret list -R kafkade/kora` that `CARGO_REGISTRY_TOKEN` is gone, and set item 5's `AcceptanceItem.Result` (verified: kora adopted and applied by the maintainer (47 resources in state, 0 imports pending, no Actions secret); comment updated: all five items Passed)

**Checkpoint**: The maintainer can decide on #75 from the comment alone (SC-005).

---

## Phase 8: Polish & Cross-Cutting Concerns

- [x] T025 Run `npx --no-install markdownlint-cli2@0.24.2` from the kora root and fix any finding in the changed files (verified: markdownlint 0 issues; github-infra README additions clean)
- [x] T026 Stage the kora changes (`ROADMAP.md`, `.specify/memory/constitution.md`, other drift fixes, `specs/005-foundation-evidence/`) and propose one commit as `/speckit-git-commit` describes (verified: staged; commits proposed in the completion report)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none.
- **US1 draft (Phase 3)**, **US2 (Phase 4)**, **US3 (Phase 5)** and **US4
  (Phase 6)**: each needs only Phase 1, and they can run in any order.
- **US1 post (Phase 7)**: needs Phases 3–6, Phase 8, and the maintainer's
  merge; T023 needs authorization; T024 needs the maintainer's apply.
- **Polish (Phase 8)**: after Phases 3–6, before the maintainer merges.

### Within stories

- T006 after T003–T005. T012 after T007, T008 and T011. T014–T017 in order
  after T013. T021 after T018–T020.
- T009 and T010 touch different files and can run alongside T007.

### Parallel Opportunities

- T003, T004 and T005 (independent commands, separate sections).
- T008 and T010 alongside T007.
- T016 alongside T014–T015.
- T018 and T019.
- Phases 3, 4, 5 and 6 as wholes, since each writes its own sections of
  `evidence.md`.

---

## Parallel Example: User Story 1

```bash
Task: "Run the nine repository checks and record them under items 2 and 4 (T003)"
Task: "Record CI Pass and the latest main CI run under item 4 (T004)"
Task: "Record the shared-parser evidence under item 3 (T005)"
```

---

## Implementation Strategy

### MVP First

1. Phase 1, then Phase 3 (US1 draft): items 3 and 4 have evidence.
2. Phase 4 (US2): item 1 and the document fixes.
3. Stop and review with the maintainer if drift needs decisions.

### Incremental Delivery

1. Phases 1, 3, 4 → kora changes ready.
2. Phase 5 → github-infra change ready for its own PR.
3. Phase 6 → item 5 ready for the maintainer's plan.
4. Phase 8 → staged and proposed; maintainer merges.
5. Phase 7 → posted on #75 with authorization; maintainer closes #75.

---

## Notes

- Never read `.env`, run `op`, print a secret value, apply infrastructure,
  close an issue, or post on GitHub without the maintainer's authorization.
- `CHANGELOG.md` gets no entry: nothing here is user-facing (constitution VI).
- Earlier comments on #75 used retired commands; use the current ones only.

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy. Never commit: when a phase of tasks is
  done, stage it and propose a commit as `/speckit-git-commit` describes.

## Phase N+1: Verification and documentation

- [x] TV01 Fill the plan's Verification table in `specs/005-foundation-evidence/plan.md` with each command, result, and evidence; rows that depend on the merge or the maintainer read `Blocked: <reason>` until Phase 7 (verified: every row filled; post-merge rows Blocked)
- [x] TV02 Confirm no `CHANGELOG.md` entry is needed (no user-facing change) and that `ROADMAP.md` and the constitution changes are the only documentation updates beyond drift fixes (verified: no user-facing change; docs changed: ROADMAP.md, docs/release-alpha.md, ADR-008, constitution)
- [x] TV03 Leave `docs/release-alpha.md`'s N-05 status and #75's checkboxes unchanged until the maintainer closes #75 on the posted evidence (verified: docs/release-alpha.md N-05 and #75 checkboxes untouched)
