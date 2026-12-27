# Feature Specification: Foundation evidence for the Apple-first alpha

**Feature Branch**: `005-foundation-evidence`

**Created**: 2026-12-27

**Status**: Accepted

**Input**: User description: "#75 — chore: establish the Apple-first alpha
contract and dormant boundaries"

## User Scenarios & Testing *(mandatory)*

The foundation behind #75 landed in the reframe (#94) and has been built on
since (specs 001–003, #96–#114). The issue is still open because no one has
recorded current evidence against its five acceptance items, and nothing has
checked whether later work left the contract, roadmap, tracker and
infrastructure disagreeing. This feature records that evidence, fixes the
drift it finds, and lets the maintainer close #75 on evidence rather than on
memory. It ships nothing to listeners.

The actors are the maintainer, who closes issues and approves changes, and
contributors (people and agents) who rely on the documents to know what is
in scope.

### User Story 1 - Close #75 on recorded evidence (Priority: P1)

The maintainer opens #75 and finds, for each acceptance item, the exact check
that demonstrates it today, its result, and the commit it ran against. Items
that need the maintainer's credentials or access are marked blocked, with the
exact command to run, not marked passed.

**Why this priority**: it is the point of the feature. The roadmap (#113)
places #75 first among the tidy-up items, and evidence-over-claims is a
constitution principle (IV).

**Independent Test**: read the evidence record on #75 and rerun any listed
command on the recorded commit; each gives the recorded result.

**Acceptance Scenarios**:

1. **Given** #75 is open with stale evidence from before the reframe merged,
   **When** the evidence record is complete, **Then** each of the five
   acceptance items has a named check, a result (passed, failed or blocked)
   and the commit it ran against.
2. **Given** an item depends on maintainer-only access (applying
   infrastructure), **When** it is recorded, **Then** it is marked blocked with
   the exact command and what result would satisfy it.
3. **Given** every item has passed, **When** the maintainer reviews the
   record, **Then** the maintainer can close #75 and tick N-05's part in the
   alpha contract's evidence without further investigation.

---

### User Story 2 - The scope documents agree with each other (Priority: P1)

A contributor reading `PRODUCT.md`, the alpha contract, ADRs 006–008,
`ROADMAP.md`, the roadmap issue (#113) and the agent instructions gets one
consistent answer to "what is in the alpha, what is dormant, and what is
implemented".

**Why this priority**: acceptance item 1 of #75. Drift here sends work in the
wrong direction, and agents read these documents as instructions.

**Independent Test**: follow the cross-check list in FR-003 and confirm each
pair agrees; any disagreement is listed and fixed or recorded as a decision.

**Acceptance Scenarios**:

1. **Given** issues #104–#106 joined the alpha milestone after the reframe
   and aren't in `ROADMAP.md`'s table, **When** the documents are checked,
   **Then** every open alpha issue appears in the roadmap issue, and
   `ROADMAP.md`'s table either lists it or says the table covers contract
   requirements only.
2. **Given** PR #112 renamed "Git and remote policy" to "Git Policy" in
   `AGENTS.md`, **When** the constitution's principle sections are checked,
   **Then** they name sections that exist in `AGENTS.md`.
3. **Given** a document claims something is implemented, **When** it is
   checked, **Then** code or a test demonstrates it; otherwise the claim is
   corrected to planned.

---

### User Story 3 - The dormant code stays out and cannot publish (Priority: P2)

A contributor can confirm, by running the repository's own checks, that the
dormant terminal player and its radio, music, DSP, TUI, IPC and publishing
paths are outside the active build and dependency graph, and that nothing in
the repository or its infrastructure can publish a package.

**Why this priority**: acceptance items 2 and 4 of #75 and N-05. The checks
already exist and pass in CI, so this is mostly recording; the gap is the
infrastructure side.

**Independent Test**: run the boundary, format, test, lint, build and Markdown
checks on the recorded commit; inspect the infrastructure configuration for
publishing credentials.

**Acceptance Scenarios**:

1. **Given** the active workspace, **When** the boundary check runs, **Then**
   it reports only the three active packages, no legacy package in the graph
   and no publishing workflow.
2. **Given** the infrastructure configuration for kora, **When** it is
   inspected, **Then** it holds no package-registry publishing credential, or
   the maintainer has recorded why one stays (D1).
3. **Given** the required aggregate check, **When** the CI configuration is
   read, **Then** it is still named **CI Pass** and requires every job,
   including the Apple job.

---

### User Story 4 - Tracker and infrastructure match the documents (Priority: P3)

The maintainer can confirm that GitHub's milestones, labels and issues match
what the documents describe, and that the infrastructure definition for kora
describes the same milestones and labels, so a later infrastructure apply
changes nothing unexpected.

**Why this priority**: acceptance item 5 of #75. It needs maintainer
credentials to finish, so it comes last and may stay blocked while the rest
closes (D3).

**Independent Test**: compare the live milestones and labels with the
infrastructure definition; the maintainer runs the infrastructure plan and
records that it proposes no unexpected change.

**Acceptance Scenarios**:

1. **Given** the alpha and after-alpha milestones and the retired Phase 0–6
   milestones, **When** they are compared with the documents, **Then** titles,
   open/closed state and scope descriptions agree.
2. **Given** the labels defined for kora in the infrastructure, **When** they
   are compared with the live labels, **Then** every defined label exists and
   any live-only label is explained (built-in defaults or the shared module).
3. **Given** the maintainer runs the infrastructure plan with credentials,
   **When** it completes, **Then** the recorded result shows no change beyond
   any agreed under D1 and D3.

### Edge Cases

- A check passes locally but fails in CI (or the reverse): record both and
  treat CI as authoritative for N-05.
- The dormant terminal player no longer compiles against the current parser
  (#97). This is not an isolation failure; record it and follow D2.
- Evidence from #75's earlier comments used commands that have since changed
  (for example the old Markdown lint configuration). Record current commands
  only; don't rerun retired ones.
- A drift fix would change scope (for example, moving an issue between
  milestones). Record it as a decision for the maintainer instead of making
  it.
- Spec 004 (the podcast library) is in progress on a separate branch and
  isn't on the default branch yet. Evidence covers the default branch only.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The evidence record MUST cover all five acceptance items of #75,
  each with the exact command or procedure, its result (passed, failed or
  blocked) and the commit it ran against.
- **FR-002**: Items that need maintainer credentials or access MUST be marked
  blocked, with the exact command for the maintainer and the result that would
  satisfy the item. They MUST NOT be marked passed.
- **FR-003**: The documents MUST be cross-checked in these pairs, and every
  disagreement listed:
  `PRODUCT.md` with the alpha contract; ADRs 006–008 with the alpha contract;
  the alpha contract with `ROADMAP.md`; `ROADMAP.md` with the roadmap issue
  (#113) and the milestones; `AGENTS.md` with the constitution and with
  `CONTRIBUTING.md`.
- **FR-004**: Each disagreement found under FR-003 MUST be fixed in this
  feature if the fix is wording only, or recorded as a decision for the
  maintainer if it changes scope.
- **FR-005**: The constitution's list of principle sections MUST name only
  sections that exist in `AGENTS.md`.
- **FR-006**: Every open issue in the alpha milestone MUST appear in the
  roadmap issue's order of work.
- **FR-007**: The boundary, format, both feature-mode test, lint, build and
  Markdown checks MUST be run on the recorded commit and their results
  recorded.
- **FR-008**: The record MUST state that the required aggregate check is named
  **CI Pass** and list the jobs it requires, from the CI configuration.
- **FR-009**: The record MUST state whether the dormant terminal player still
  parses through the shared parser rather than its own copy, citing the code.
- **FR-010**: The kora infrastructure definition MUST be compared with live
  milestones and labels, and any publishing credential it manages MUST be
  reported under D1. Secret values MUST NOT be read.
- **FR-011**: Any statement in the scope documents that presents planned work
  (durable library, playback, vault, sync, backup) as implemented MUST be
  corrected.
- **FR-012**: The evidence record MUST be posted on #75 only with the
  maintainer's authorization, and #75 MUST be closed only by the maintainer.

### Key Entities

- **Acceptance item**: one of #75's five checkboxes; has a check, a result and
  a commit.
- **Evidence record**: the set of acceptance items with results, posted on
  #75; supersedes the earlier "Local reframe validation" comments.
- **Drift finding**: a disagreement between two documents, or between a
  document and the tracker or infrastructure; is either fixed (wording) or
  becomes a decision (scope).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 5 of 5 acceptance items on #75 have a recorded check and
  result against a named commit.
- **SC-002**: Every listed check that doesn't need maintainer access gives its
  recorded result when rerun on the recorded commit.
- **SC-003**: 0 unresolved disagreements remain across the FR-003 pairs:
  each is fixed or recorded as a maintainer decision.
- **SC-004**: 100% of open alpha-milestone issues appear in the roadmap
  issue's order.
- **SC-005**: The maintainer can decide whether to close #75 from the evidence
  record alone, without rerunning the investigation.

## Assumptions

- The reframe (#94) and everything after it are committed on the default
  branch; earlier comments on #75 describing uncommitted local work are
  historical.
- CI on the default branch is the authoritative result for checks that also
  run locally.
- Native Apple builds and device runs are out of #75's scope; they belong to
  #76 and the app requirements.
- Comparing labels relies on the infrastructure definition in the private
  infrastructure repository; built-in GitHub labels and labels from the shared
  module are expected on GitHub without appearing in kora's own list.

## Traceability *(mandatory)*

- **Release requirements**: N-05 (build and release integrity). Supports the
  alpha contract's evidence rule in its "Status and evidence" section.
- **Issue**: #75; ordered in #113.
- **Related ADRs**: [ADR-006](../../docs/adr/006-apple-first-podcast-pivot.md),
  [ADR-007](../../docs/adr/007-shared-core-and-dormant-cli.md),
  [ADR-008](../../docs/adr/008-encrypted-vault-and-icloud.md).

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-27 against `7cfe284` (default branch). These are facts, not
yet the evidence record FR-001 asks for.

| Surface | Current behavior | Source |
| --- | --- | --- |
| Active workspace | Three members: `kora-feed`, `kora-ffi`, `kora-trust-lab`; `legacy/cli` is explicitly excluded | [Cargo.toml](../../Cargo.toml) |
| Boundary check | Rejects changed active packages, legacy packages in the graph, publishable packages and publishing workflows; passed on `7cfe284` | [scripts/check-boundaries.py](../../scripts/check-boundaries.py) |
| Dormant player's parsing | Calls the shared parser (`kora_feed::feed::parse_feed_bytes`, `kora_feed::opml`); has no parser of its own. It no longer compiles against the current API (#97) | `legacy/cli/src/providers/podcast.rs`, `legacy/cli/src/providers/opml.rs` |
| Dormant player's release | Its release workflow is disabled by file name; Dependabot covers only the root | `legacy/cli/release-workflow.yml.disabled`, [.github/dependabot.yml](../../.github/dependabot.yml) |
| Required check | **CI Pass** requires runner, validate, boundaries, dependencies, workflows, apple and docs | [.github/workflows/ci.yml](../../.github/workflows/ci.yml) |
| Local checks | Format, both feature-mode tests, clippy, build, boundaries, script tests and Markdown lint passed on `7cfe284` | PR #114 validation |
| ADRs 006–008 | All Accepted; 007 and 008 state what is not yet implemented | [docs/adr/](../../docs/adr/README.md) |
| Milestones | Alpha (8) and After alpha (9) open; Phase 0–6 (1–7) closed as retired | GitHub milestones |
| Roadmap | `ROADMAP.md`'s alpha table omits #104–#106, which are in the alpha milestone; #113 lists them | [ROADMAP.md](../../ROADMAP.md), #113 |
| Constitution | Lists "Git and remote policy" as a principle section; `AGENTS.md` now calls it "Git Policy" | [.specify/memory/constitution.md](../../.specify/memory/constitution.md), [AGENTS.md](../../AGENTS.md) |
| Infrastructure labels | Every label kora's infrastructure defines exists on GitHub; GitHub also has built-in and shared labels | private infrastructure repository, `repos/kora/main.tf` |
| Infrastructure publishing | The kora infrastructure still manages a package-registry token secret, although packages can't publish (value not read) | private infrastructure repository, `repos/kora/main.tf` |
| Infrastructure adoption | Milestones 8 and 9 and the new labels were to be imported before any apply; whether that happened isn't recorded (unverified) | private infrastructure repository, `repos/kora/README.md` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged. No app data or format is
  touched.
- **Encryption, keys, and secrets**: No app keys involved. The registry token
  in the infrastructure is reported by name only; its value is never read,
  printed or recorded (D1).
- **Interruption and recovery**: Unchanged. The work is documents and a
  tracker comment; an interrupted run is rerun from the start.
- **Privacy**: Evidence includes commands, results and commit IDs only; no
  private feeds, libraries or secret values.

## Out of scope

- Restoring the dormant player's build (#97).
- Native Apple builds, device runs and signing (#76, #88).
- Applying infrastructure; only the maintainer applies it.
- Closing #75, #76, #77 or #81; the maintainer closes issues. Evidence for
  #76, #77 and #81 is separate roadmap work.
- Changing alpha scope, milestones or priorities beyond wording fixes.

## Decisions

### D1: The package-registry token in kora's infrastructure

- **Options**: A: remove the token secret from kora's infrastructure, since
  no active package can publish and the old release workflow is disabled;
  B: keep it for a possible future release of the dormant player.
- **Recommendation**: A. A publishing credential with nothing allowed to use it
  only adds risk, and ADR-007 freezes the dormant player outside releases.
  Removal is a change in the private infrastructure repository, applied by the
  maintainer.
- **Status**: Accepted 2026-12-27: option A (maintainer)

### D2: Does the dormant player's broken build block #75?

- **Options**: A: no; isolation means it is outside the active graph, and its
  compatibility is best-effort (ADR-007), tracked in #97; B: yes; fix #97 first.
- **Recommendation**: A. #75 asks for isolation and one shared parser, both of
  which hold; a compiling dormant player is not an alpha gate.
- **Status**: Accepted 2026-12-27: option A (maintainer)

### D3: Does the infrastructure plan block closing #75?

- **Options**: A: yes; the maintainer runs the infrastructure plan and records
  a clean result before closing; B: no; record the configuration comparison,
  close #75, and track the infrastructure adoption in a separate issue in the
  infrastructure repository.
- **Recommendation**: A if the maintainer can run the plan soon, since
  item 5 names infrastructure explicitly; otherwise B, so the
  infrastructure adoption doesn't hold up #76, #77 and #81.
- **Status**: Accepted 2026-12-27: option A, falling back to B if the
  maintainer can't run the infrastructure plan soon (maintainer)

## Approval

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-27 | Spec | Accepted by the maintainer with the recommendations: D1 A, D2 A, D3 A (B if the infrastructure plan can't run soon). Planning not yet authorized. |
