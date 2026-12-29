# Research: Foundation evidence for the Apple-first alpha

No `NEEDS CLARIFICATION` remained in the Technical Context. These are the
questions the plan had to settle, each checked on 2026-12-27.

## R1: Which commit does the evidence describe?

- **Decision**: Draft the record on this branch against its base commit
  (`7cfe284`) plus the staged changes, for review. After the maintainer
  merges, rerun every non-credentialed check on the merge commit on `main`,
  link that commit's CI run, and post that version on #75.
- **Rationale**: Agents can't commit, so a branch-only result describes no
  commit anyone can check out. The merge commit is what #75 and N-05 are
  about, and CI on it is authoritative (spec edge cases).
- **Alternatives considered**: Recording `7cfe284` alone (rejected: misses
  this feature's own fixes); recording the CI run of the PR's head commit
  (rejected: squash merges produce a different commit).

## R2: Is the constitution hand-editable, and what changes?

- **Decision**: Edit `.specify/memory/constitution.md` directly: rename the
  principle section to "Git Policy", replace principle V with the current
  preset template's wording (agents stage and propose commits, may create
  and switch branches, stash, pull `--ff-only` and push feature branches),
  and bump to 1.0.1 with a new Last Amended date.
- **Rationale**: The file is project-owned output of `/speckit-constitution`,
  not a preset copy; its own governance section says to change it when the
  principle sections change. The installed preset's
  `templates/constitution-template.md` already carries the new principle V,
  so the wording is shared, not invented. A renamed reference adds or removes
  no section, so PATCH.
- **Alternatives considered**: Rerunning `/speckit-constitution` (rejected: a
  separate Spec Kit command, and it would regenerate text the maintainer
  already accepted); leaving it (rejected: FR-005).

## R3: Removing the publishing credential safely

- **Decision**: In `kafkade/github-infra`, remove `actions_secret_names` and
  `actions_secret_values` from `repos/kora/main.tf` and the
  `cargo_registry_token` variable from `repos/kora/variables.tf`; note it in
  `repos/kora/README.md`. Keep `TF_VAR_cargo_registry_token` in
  `.env.example`, because anvil uses the same variable.
- **Rationale**: The shared `oss-repo` module defaults both inputs to empty,
  so omitting them is valid; the plan then shows one deletion,
  `module.kora.github_actions_secret...["CARGO_REGISTRY_TOKEN"]`, which removes
  the secret from GitHub on apply. `gh secret list -R kafkade/kora` shows the
  secret exists (name only).
- **Alternatives considered**: Deleting the secret with `gh secret delete`
  (rejected: state drift, and agents don't change credentials); emptying the
  value (rejected: leaves a misleading secret).

## R4: What can be verified without credentials?

- **Decision**: Without credentials: every kora check, `gh` reads of
  milestones, labels, issues and secret names, `tofu fmt -check`,
  `tofu init -backend=false` plus `tofu validate`, and `bootstrap.sh --dry-run`
  (its header says the dry run needs no token for the tofu side and only
  calls `gh`). With credentials (maintainer): `tofu plan` and apply.
- **Rationale**: Matches FR-002: everything checkable is checked; the rest is
  Blocked with an exact command.
- **Alternatives considered**: None.

## R5: Which drift is already known, and how is the rest found?

- **Decision**: Known: `ROADMAP.md`'s alpha table omits #104 (no contract
  ID), #105 (R-03, R-08) and #106 (R-07, N-04); the constitution names "Git
  and remote policy". The rest is found by the cross-check in
  [quickstart.md](quickstart.md): read each document pair, and search for
  implemented-sounding claims ("implemented", "works", "ships", "supports",
  "available") in `PRODUCT.md`, `README.md`, `ROADMAP.md` and the alpha
  contract, judging each against code or tests.
- **Rationale**: Bounded and repeatable; the search terms catch the
  overclaims FR-011 targets without reading every document line by line for
  each pair.
- **Alternatives considered**: Automating the cross-check as a script
  (rejected: a one-off review; the boundary script already automates what
  should stay automated).
