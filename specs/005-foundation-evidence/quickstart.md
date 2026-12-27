# Quickstart: rerun the foundation evidence

How to reproduce each part of the [evidence record](contracts/evidence-record.md).
Run from the kora repository root unless noted.

## Prerequisites

- A clean checkout of the commit being recorded: `git switch main`,
  `git pull --ff-only`, `git rev-parse --short HEAD`.
- The pinned Rust toolchain (`rustup toolchain install`), Node for
  markdownlint, `actionlint`, `gh` signed in, and `tofu` for the
  infrastructure checks.

## Repository checks (items 2, 3 and 4)

```sh
cargo fmt --all -- --check
cargo test --workspace --no-default-features --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --workspace --all-features --locked
python3 scripts/check-boundaries.py
python3 -m unittest discover -s scripts
npx --no-install markdownlint-cli2@0.24.2
actionlint
```

Expected: all pass; the boundary check names exactly `kora-feed`, `kora-ffi`
and `kora-trust-lab`.

Required aggregate:

```sh
grep -n -A2 'ci-pass:' .github/workflows/ci.yml
gh run list --branch main --workflow CI --limit 1
```

Expected: the job is named **CI Pass**, its `needs` lists runner, validate,
boundaries, dependencies, workflows, apple and docs, and the latest `main` run
succeeded.

Shared parser in the dormant player:

```sh
grep -rn 'kora_feed::' legacy/cli/src/providers/
grep -n 'feed-rs\|quick-xml' legacy/cli/Cargo.toml
```

Expected: the first finds the shared parser calls; the second finds nothing.
The dormant player's own build is not part of the evidence (D2, #97).

## Documents (item 1)

For each pair, read both and list disagreements in the drift table:

1. `PRODUCT.md` and `docs/release-alpha.md`
2. ADRs 006–008 and `docs/release-alpha.md`
3. `docs/release-alpha.md` and `ROADMAP.md`
4. `ROADMAP.md`, #113 and the milestones
5. `AGENTS.md` and `.specify/memory/constitution.md`
6. `AGENTS.md` and `CONTRIBUTING.md`

Overclaim search, each hit judged against code or tests:

```sh
grep -n -i -E 'implemented|works|ships|supports|available' \
  PRODUCT.md README.md ROADMAP.md docs/release-alpha.md
```

Alpha issues all in the roadmap issue:

```sh
gh issue list --milestone 'Alpha — kora iPhone + Mac' --state open \
  --limit 100 --json number --jq '.[].number' | sort > /tmp/alpha.txt
gh issue view 113 --json body --jq .body | grep -o '#[0-9]\+' \
  | tr -d '#' | sort -u > /tmp/roadmap.txt
comm -23 /tmp/alpha.txt /tmp/roadmap.txt
```

Expected: only `113`, the roadmap issue itself.

## Tracker and infrastructure (item 5)

Without credentials, from the github-infra root:

```sh
tofu -chdir=repos/kora fmt -check
tofu -chdir=repos/kora init -backend=false
tofu -chdir=repos/kora validate
./scripts/bootstrap.sh --repo kora --dry-run
```

Expected: formatting and validation pass; the dry run finds milestones 8 and 9
and the labels at their resource addresses.

Labels and secrets, names only:

```sh
gh label list -R kafkade/kora -L 100 --json name --jq '.[].name' | sort
gh secret list -R kafkade/kora
```

Expected: every label in `repos/kora/main.tf` exists; after the maintainer's
apply, `CARGO_REGISTRY_TOKEN` is gone.

Maintainer only, with credentials:

```sh
op run --env-file .env -- tofu -chdir=repos/kora plan
```

Expected: one change, deleting kora's `CARGO_REGISTRY_TOKEN` Actions secret;
nothing else. Anything else is a finding (D3).
