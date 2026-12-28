# Implementation Plan: Foundation evidence for the Apple-first alpha

**Branch**: `005-foundation-evidence` | **Date**: 2026-12-27 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/005-foundation-evidence/spec.md`
(accepted 2026-12-27: D1 A, D2 A, D3 A with B as fallback)

## Summary

Record current, rerunnable evidence for #75's five acceptance items, fix the
wording drift between kora's scope documents, and remove the unused publishing
credential from kora's infrastructure, so the maintainer can close #75 from
one evidence record.

The work happens in three streams:

1. **Documents** (this repository): add #104–#106 to `ROADMAP.md`'s alpha
   table, bring the constitution's principle V and section list in line with
   `AGENTS.md`, and fix any other wording drift the FR-003 cross-check finds.
2. **Infrastructure** (`kafkade/github-infra`, private, separate change):
   stop managing `CARGO_REGISTRY_TOKEN` for kora (D1), update the kora
   adoption notes, and validate the configuration without credentials. The
   maintainer runs the credentialed plan and apply (D3).
3. **Evidence**: draft the record in [evidence.md](evidence.md) while the
   work is on the branch; after the maintainer merges, rerun the checks on
   the merge commit, then post the record on #75 when the maintainer
   authorizes it.

## Spec impact

None. The plan implements the accepted spec without changing a requirement.
Research confirmed two facts the spec already assumed (R2, R4) and resolved
how evidence binds to a commit when agents can't commit (R1).

## Technical Context

**Language/Version**: Markdown documents; HCL (OpenTofu) in
`kafkade/github-infra`. No Rust or Swift changes.

**Primary Dependencies**: Existing checks only: `cargo` (pinned in
`rust-toolchain.toml`), `scripts/check-boundaries.py`, `markdownlint-cli2`
0.24.2, `actionlint`, `gh`, `tofu`, and github-infra's `bootstrap.sh`.

**Storage**: N/A. No app data or persisted format.

**Testing**: The repository's documented checks (AGENTS.md "Changes and
checks"), plus `tofu fmt -check`, `tofu validate` and a bootstrap dry run in
github-infra.

**Target Platform**: The kora repository, its GitHub tracker and its
infrastructure definition.

**Project Type**: Documentation, evidence and infrastructure configuration.

**Performance Goals**: N/A.

**Constraints**: Agents never commit, apply infrastructure, read secret
values, close issues or post on #75 without authorization. Evidence binds to
a commit the maintainer made (R1).

**Scale/Scope**: 5 acceptance items, 6 document pairs, 1 infrastructure
directory (`repos/kora`).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Gate | Before research | After design |
| --- | --- | --- | --- |
| I. AGENTS.md governs | `AGENTS.md` read; conflicts noted | Pass: the constitution's stale "Git and remote policy" section name is a known conflict; `AGENTS.md` wins and FR-005 fixes it | Pass: Stream 1 updates the constitution |
| II. Product truth and scope | Spec cites requirement IDs | Pass: N-05 | Pass: no scope change; FR-011 only corrects overclaims |
| III. Maintainer approval gates | Spec accepted before planning | Pass: accepted 2026-12-27 | Pass: tasks and implementation still need approval |
| IV. Evidence over claims | Named checks; blocked, not passed, when access is missing | Pass | Pass: [evidence contract](contracts/evidence-record.md) requires commit, command, result; the credentialed plan is Blocked until the maintainer runs it |
| V. Git and tracker boundaries | No commits, issue changes or infrastructure applies by agents | Pass: `setup-plan.sh` created no branch (current branch `005-foundation-evidence`) | Pass: posting on #75 and the infrastructure plan and apply are maintainer-gated tasks |
| VI. Specs are not releases | Changelog only for user-facing changes | Pass | Pass: no user-facing change, so no `CHANGELOG.md` entry |

## Project Structure

### Documentation (this feature)

```text
specs/005-foundation-evidence/
├── spec.md
├── plan.md                      # This file
├── research.md                  # Phase 0
├── data-model.md                # Phase 1: acceptance items, drift findings
├── quickstart.md                # Phase 1: how to rerun the evidence
├── contracts/
│   └── evidence-record.md       # Phase 1: the #75 comment's shape
├── evidence.md                  # Implementation: the draft record
├── checklists/requirements.md
└── tasks.md                     # /speckit-tasks (not created here)
```

### Files changed

```text
kora (this repository)
├── ROADMAP.md                         # add #104–#106 to the alpha table
├── .specify/memory/constitution.md    # principle V and section list; version 1.0.1
└── (other files only if the FR-003 cross-check finds wording drift)

kafkade/github-infra (separate change, separate PR)
└── repos/kora/
    ├── main.tf        # drop actions_secret_names / actions_secret_values
    ├── variables.tf   # drop cargo_registry_token
    └── README.md      # note the removal and the expected plan
```

**Structure Decision**: No source code changes. Kora changes stay on this
branch; the github-infra change is prepared in that repository's own checkout
on its own branch, because it ships through its own review.

## Complexity Tracking

No violations.

## Architecture decisions

- None. The decisions (D1–D3) are operational and recorded in the spec; ADR-007
  already covers the dormant player's best-effort status.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: Unchanged; no persisted data. The
  constitution's version goes from 1.0.0 to 1.0.1 (wording and a renamed
  section reference, not an added or removed section, per its governance).
- **Failure and interruption handling**: Every step is a document edit or a
  read-only check and can be rerun. If the maintainer's infrastructure plan
  shows anything beyond deleting kora's `CARGO_REGISTRY_TOKEN` secret, the
  apply stops and the difference is recorded as a finding (D3); if the plan
  can't run soon, D3's fallback B opens a github-infra issue instead.
- **Security boundaries**: The secret is handled by name only. Agents never
  read `.env`, never run `op`, and never print a secret value; `gh secret
  list` returns names only. Removing the secret from kora's configuration
  doesn't touch the shared `TF_VAR_cargo_registry_token` entry, which anvil
  still uses (R3).
- **Unchanged guarantees**: The active workspace, boundary policy, CI jobs and
  **CI Pass** aggregate are not modified. No app behavior changes.

## Verification *(mandatory)*

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | [evidence.md](evidence.md) has all five items, each with command, result and commit, in the [contract's](contracts/evidence-record.md) shape | Passed (draft) | evidence.md: five items with checks and results; commit 509f84b |
| FR-002 | Every credentialed item in evidence.md reads `Blocked: <reason>` with the maintainer's command; none reads Passed without a recorded run | Passed | Items 2 and 5 read Blocked with the maintainer's commands |
| FR-003 | Cross-check procedure in [quickstart.md](quickstart.md) § Documents, one row per pair in evidence.md | Passed | evidence.md item 1: six pairs, drift table |
| FR-004 | Each drift finding in evidence.md is marked Fixed (with the file) or Decision (with the question) | Passed | Seven rows Fixed, one Decision (plan Revision 1) |
| FR-005 | `grep -n '^## ' AGENTS.md` contains every heading listed under "Principle sections" in the constitution | Passed | Constitution 1.0.1 lists Non-negotiable boundaries, Changes and checks, Git Policy; all in AGENTS.md |
| FR-006 | `gh issue list --milestone 'Alpha — kora iPhone + Mac' --state open --json number` compared with the issue numbers in #113's body: none missing | Passed | Coverage command prints only 113 |
| FR-007 | `cargo fmt --all -- --check`; `cargo test --workspace --no-default-features --locked`; `cargo test --workspace --all-features --locked`; `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`; `cargo build --workspace --all-features --locked`; `python3 scripts/check-boundaries.py`; `python3 -m unittest discover -s scripts`; `npx --no-install markdownlint-cli2@0.24.2`; `actionlint`, on the recorded commit, plus the CI run for that commit | Passed locally; CI failed | All nine local checks passed (124 tests each mode); main run 52174369298 failed in Apple apps; local apple.py test passed |
| FR-008 | Read the `ci-pass` job's `name` and `needs` in `.github/workflows/ci.yml` | Passed | ci-pass named CI Pass; needs runner, validate, boundaries, dependencies, workflows, apple, docs |
| FR-009 | `grep -rn 'kora_feed::' legacy/cli/src/providers/` shows the shared parser in use; `grep -n 'feed-rs\|quick-xml' legacy/cli/Cargo.toml` shows no parser dependency of its own | Passed | kora_feed:: in podcast.rs:91, opml.rs:3,15; no parser crates in legacy Cargo.toml |
| FR-010 | In github-infra: `tofu -chdir=repos/kora fmt -check`; `tofu -chdir=repos/kora init -backend=false` then `validate`; `./scripts/bootstrap.sh --repo kora --dry-run`; label comparison from [quickstart.md](quickstart.md) § Infrastructure; maintainer: `op run --env-file .env -- tofu -chdir=repos/kora plan` shows only the secret's deletion | Passed | Labels and milestones match; maintainer bootstrapped and applied repos/kora (47 resources in state, 0 imports pending); `gh secret list -R kafkade/kora` is empty |
| FR-011 | Overclaim search in [quickstart.md](quickstart.md) § Documents; each hit judged against code or tests | Passed | Overclaim search: no planned work presented as implemented |
| FR-012 | The #75 comment is posted only after the maintainer authorizes it in the session; #75 stays open until the maintainer closes it | Passed | Posted with authorization: [the #75 comment](https://github.com/kafkade/kora/issues/75#issuecomment-8140547000); #75 left for the maintainer to close |
| SC-001 | Count of items with command, result and commit in the posted record = 5 | Passed (draft) | 5 of 5 items recorded |
| SC-002 | Maintainer or agent reruns two or more non-credentialed commands from the record on the recorded commit: same results | Passed | Rerun on c01a90e gave the recorded results; CI Pass green on the identical tree (run 52227093834) |
| SC-003 | evidence.md's drift table has no row without Fixed or Decision | Passed | No drift row without Fixed or Decision |
| SC-004 | Same as FR-006 | Passed | Same as FR-006 |
| SC-005 | Maintainer decides on #75 from the posted record alone | Pending | The maintainer decides on #75 from the posted record |

## Revisions

### Revision 1 (accepted 2026-12-27)

Found while implementing T020: kora has no OpenTofu state on the maintainer's
machine (`repos/kora/terraform.tfstate` doesn't exist; other repositories have
theirs), and `./scripts/bootstrap.sh --repo kora --dry-run` reports 47 imports,
0 already in state. kora's infrastructure was never adopted. This contradicts
research R3 and the quickstart's expected plan ("one change, deleting the
secret"): OpenTofu can't delete a secret it never had in state, so removing
the reference (T014–T015) leaves the GitHub secret in place.

Proposed changes:

1. **Credential removal (D1)**: keep T014–T016's configuration change, and add
   a maintainer step, `gh secret delete CARGO_REGISTRY_TOKEN -R kafkade/kora`,
   to remove the secret itself. Don't revoke the token at crates.io: anvil,
   arkki, brega, kento and kite share it.
2. **Item 5 (D3)**: the maintainer's evidence becomes bootstrap (47 imports),
   then `tofu plan` reviewed for unexpected changes, then the secret deletion.
   Because the adoption is larger than a one-line plan, D3's fallback B (a
   github-infra issue for the adoption, #75 closing on the configuration
   comparison) is now the better fit; the maintainer chooses.
3. Research R3's rationale and [quickstart.md](quickstart.md) § Tracker and
   infrastructure's maintainer step change to match once accepted.

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Plan | Accepted by the maintainer. Implementation not yet authorized. |
| 2026-12-27 | Implementation | Authorized by the maintainer (`/speckit-implement`). |
| 2026-12-27 | Revision 1 | Accepted by the maintainer, who adopted and applied kora's infrastructure (D3 A). |
