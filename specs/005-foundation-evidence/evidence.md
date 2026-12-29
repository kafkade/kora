# Evidence draft: foundation behind #75

<!-- kora-foundation-evidence -->

**Superseded by the [posted record on #75](https://github.com/kafkade/kora/issues/75#issuecomment-8140547000)**, which reruns these checks on the merge commit `c01a90e`: all five items passed.

**Draft.** Gathered on branch `005-foundation-evidence` at `509f84b` (base
`7cfe284` on `main`, plus this branch's spec 005 documents and uncommitted
document fixes), on 2026-12-27. The version posted on #75 reruns the checks on
the merge commit and links its CI run ([research R1](research.md)). It records
evidence for #75, not Apple-app or encryption readiness, and supersedes the
earlier validation comments on #75, which describe uncommitted work.

| # | Acceptance item | Result |
| --- | --- | --- |
| 1 | ADRs 006–008, PRODUCT.md, docs/release-alpha.md and ROADMAP.md agree on the pivot and supersede the old CLI-first gate. | Passed (after the fixes below) |
| 2 | The legacy desktop player, radio/music, DSP, TUI, IPC and publishing workflow are physically isolated and excluded from the active build/dependency graph. | Blocked: the unused publishing secret is still on GitHub |
| 3 | Existing pure parsing code and tests have one shared implementation; retained code is not presented as a completed Apple app or production-ready encrypted vault. | Passed |
| 4 | Root formatting, tests, clippy, build, boundary checks and Markdown lint pass; the required aggregate check remains CI Pass. | Failed: CI Pass is red on `main` |
| 5 | GitHub milestones/issues and github-infra metadata match the documented scope. Maintainer has reviewed and committed the local reframe before this issue closes. | Blocked: kora's infrastructure was never adopted |

## 1. Documents agree

| Check | Result |
| --- | --- |
| Pair 1: read `PRODUCT.md` with `docs/release-alpha.md` | Passed: both state the alpha promise, that the contract defines acceptance, and that only parsers, the boundary and preview shells exist |
| Pair 2: read ADRs 006–008 with `docs/release-alpha.md` | Passed after fixes: ADR-008's status and the contract's header still said crypto and Keychain policy needed decisions; ADRs 011–016 settled them (implementation pending) |
| Pair 3: read `docs/release-alpha.md` with `ROADMAP.md` | Passed after fixes: the alpha table lacked #104–#106 |
| Pair 4: `ROADMAP.md` with #113 and `gh api 'repos/kafkade/kora/milestones?state=all'` | Passed after fixes: milestone name hyphen, stale "local foundation changes" clause |
| Roadmap coverage: [quickstart.md](quickstart.md) § Documents command | Passed: prints only `113` (FR-006) |
| Pair 5: `AGENTS.md` with `.specify/memory/constitution.md`; `grep -n '^## ' AGENTS.md` | Passed after fixes: the constitution named "Git and remote policy" and an old principle V (FR-005) |
| Pair 6: `AGENTS.md` with `CONTRIBUTING.md` | Passed: both point to the Git Policy and Spec-Driven Workflow |

## 2. Dormant code isolated

| Check | Result |
| --- | --- |
| `python3 scripts/check-boundaries.py` | Passed: "kora-feed, kora-ffi and kora-trust-lab only; no lab dependents, legacy paths or publishing" |
| `Cargo.toml` workspace | Passed: three members; `exclude = ["legacy/cli"]` |
| Dormant release workflow | Passed: only `legacy/cli/release-workflow.yml.disabled`; `.github/dependabot.yml` covers the root only |
| github-infra `repos/kora`: `tofu fmt -check`, `tofu init -backend=false`, `tofu validate` | Passed: configuration valid without `CARGO_REGISTRY_TOKEN` or `cargo_registry_token` (D1, branch `kora-drop-registry-token`) |
| `gh secret list -R kafkade/kora` (names only) | Blocked: `CARGO_REGISTRY_TOKEN` still exists; OpenTofu never had it in state, so the maintainer deletes it directly (plan Revision 1) |

## 3. One shared parser, no overclaims

| Check | Result |
| --- | --- |
| `grep -rn 'kora_feed::' legacy/cli/src/providers/` | Passed: `podcast.rs:91` and `opml.rs:3,15` use the shared parser |
| `grep -n 'feed-rs\|quick-xml' legacy/cli/Cargo.toml` | Passed: no output; the dormant player has no parser of its own |
| Overclaim search, [quickstart.md](quickstart.md) § Documents | Passed: no hit presents planned work as implemented ("available chapters" is a feature; the rest say nothing is available) |
| Dormant player's own build | Out of scope (D2): no longer compiles against the current parser API; tracked in #97 |

## 4. Checks pass; CI Pass required

| Check | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passed |
| `cargo test --workspace --no-default-features --locked` | Passed: 124 tests |
| `cargo test --workspace --all-features --locked` | Passed: 124 tests |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Passed |
| `cargo build --workspace --all-features --locked` | Passed |
| `python3 -m unittest discover -s scripts` | Passed: 26 tests |
| `npx --no-install markdownlint-cli2@0.24.2` | Passed: 0 issues |
| `actionlint` (1.7.12) | Passed |
| `ci-pass` job in `.github/workflows/ci.yml` | Passed: named **CI Pass**; needs runner, validate, boundaries, dependencies, workflows, apple and docs |
| `gh run list --branch main --workflow CI --limit 1` | Failed: [run 52174369298](https://github.com/kafkade/kora/actions/runs/52174369298) on `7cfe284`; **Apple apps** failed on `PreviewTests.testInvalidAddressShowsReason()`, Validate (macos-26) was cancelled. The two earlier `main` runs (`584ab52`, `c07310d`) also failed (cancelled Apple apps and macOS Validate); the last green `main` run is `0171ead` |
| `python3 scripts/apple.py test` (local, after `python3 scripts/apple.py tools`) | Passed: "All Apple checks passed", including the UI test that failed in CI; the CI failure doesn't reproduce locally, so it looks environmental, but CI is authoritative for this item |

## 5. Tracker and infrastructure match

| Check | Result |
| --- | --- |
| Milestones: `gh api 'repos/kafkade/kora/milestones?state=all'` | Passed: Alpha (8) and After alpha (9) open; Phase 0–6 (1–7) closed and marked retired |
| Milestone descriptions against `repos/kora/milestones.tf` | Passed: both match character for character |
| Labels: `gh label list` (41) against `repos/kora/main.tf` | Passed: every defined label exists; the others are GitHub defaults and the shared module's labels |
| Issues: every open alpha issue in #113 | Passed (see item 1) |
| Reframe committed | Passed: `2f6cca9` (#94) |
| `./scripts/bootstrap.sh --repo kora --dry-run` | Blocked: 47 imports would run, 0 already in state; there is no `repos/kora/terraform.tfstate` |

### Drift found and fixed

| Pair | Finding | Outcome |
| --- | --- | --- |
| Contract and ROADMAP.md | Alpha table lacked #104, #105 and #106 | Fixed: `ROADMAP.md` |
| ROADMAP.md and milestones | Milestone written "Alpha - kora…" instead of "Alpha — kora…" | Fixed: `ROADMAP.md` |
| ROADMAP.md and history | "including maintainer review/commit of the local foundation changes", committed in #94 | Fixed: `ROADMAP.md` |
| ADR-008 and ADRs 011–016 | Status said crypto, keys and sync were not selected | Fixed: status note in `docs/adr/008-encrypted-vault-and-icloud.md` |
| Contract and ADRs 011–016 | "Crypto implementation, Keychain policy … still need decisions" | Fixed: `docs/release-alpha.md` |
| AGENTS.md and constitution | "Git and remote policy" section; principle V forbade branches | Fixed: `.specify/memory/constitution.md` 1.0.1 |
| Infrastructure and repository | kora managed a publishing token it can't use | Fixed in configuration (D1); secret deletion is the maintainer's |
| Infrastructure and GitHub | kora's infrastructure never adopted (no state, 47 imports) | Decision: plan Revision 1 and D3 |

## For the maintainer

- **Item 4**: `main` CI has been red since `c07310d` (#111). Rerun or
  investigate the **Apple apps** job; item 4 passes on a green CI Pass for the
  merge commit.
- **Item 2**: after reviewing the github-infra branch `kora-drop-registry-token`,
  run `gh secret delete CARGO_REGISTRY_TOKEN -R kafkade/kora`. Don't revoke the
  token at crates.io; five other repositories share it.
- **Item 5**: from the github-infra root,
  `op run --env-file .env -- ./scripts/bootstrap.sh --repo kora`, then
  `op run --env-file .env -- tofu -chdir=repos/kora plan`; item 5 passes when
  the plan shows no unexpected change. Or, under D3's fallback B, open a
  github-infra issue for the adoption (draft below) and close #75 on the
  configuration comparison.
- Decisions taken: D1 A, D2 A, D3 A with B as fallback (spec 005). Plan
  Revision 1 awaits acceptance.

### Draft github-infra issue (D3 fallback B; create only with authorization)

**Title**: Adopt kora's existing GitHub resources into OpenTofu state

**Body**: kora (`repos/kora`) has no state: `./scripts/bootstrap.sh --repo kora --dry-run`
reports 47 imports and none in state (repository, labels, ruleset, milestones 8
and 9). Run the bootstrap, then `tofu -chdir=repos/kora plan`, and resolve any
unexpected change before applying. The `CARGO_REGISTRY_TOKEN` reference was
removed (kora spec 005, D1); delete the secret with `gh secret delete
CARGO_REGISTRY_TOKEN -R kafkade/kora`, without revoking the shared token.
