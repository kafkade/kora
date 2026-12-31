# Agent guidance for kora

## Product truth

Read [PRODUCT.md](PRODUCT.md), [the alpha contract](docs/release-alpha.md) and
[ADRs 006-008](docs/adr/README.md) before changing architecture or scope.
kora is now a native iPhone/macOS podcast app in alpha development, not a
multi-source terminal player. Keep the name lowercase.

Active code today: `crates/kora-feed` (parsing), `crates/kora-library` (the
library rules, spec 004), `crates/kora-store` (the encrypted library store on
kafkade-core, spec 006), `crates/kora-ffi` (the UniFFI boundary) and the
iPhone and Mac apps in `apple/`, which add, browse, search, refresh and remove
shows, import and export them as OPML, and keep an Up Next queue and played
state, in a library saved encrypted on the device.
`crates/kora-trust-lab` and `apple/TrustLab` are the spec 003 trust-design
prototype: development-only, never linked by the apps. Playback, iCloud sync,
backups and erasing are planned, not implemented. Do not report them as working because a document,
shell or parser test exists.

## Non-negotiable boundaries

- Rust owns shared podcast/domain rules, durable state, crypto and reconciliation
  as they are built. Swift owns native UI, playback, Keychain and Apple adapters.
- `kora-feed` parses supplied bytes. No HTTP, filesystem, UI/audio adapter or
  persisted listening-state dependency. Parsed types are source metadata; stable
  show/episode IDs are caller-allocated (ADR-009), never derived from source data.
- `legacy/cli` is dormant, explicitly excluded, independently built and frozen
  outside alpha CI/Dependabot. Never import it into the active graph.
- No kora account, telemetry, tracking, sponsored discovery or private-data logs.
  Work locally/offline wherever possible. Treat private feed URLs as credentials.
- Private working state, sync and every backup require app-level encryption,
  always on with no setting to turn it off. Do not invent crypto, silently fall
  back to plaintext or replace a missing-key vault. OPML is the only plaintext
  exception: an unencrypted copy the listener explicitly chooses, after a
  warning. Audio has OS protection only.
- Storage, keys, recovery, backup and sync follow the shared
  [kafkade vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md)
  ([ADR-016](docs/adr/016-shared-vault-format.md)). Its crypto, Keychain,
  backup and sync code isn't built yet; link to the format instead of copying
  it.
- Do not port CLI DSP/CPAL into Apple playback by default. Any remaining legacy
  audio callback still forbids allocations, blocking I/O, locks and logging.
- CarPlay/Watch, music/radio/TUI, custom DSP, historical-state migration and CLI/
  non-iCloud companions cannot become alpha gates without a product decision.

## Changes and checks

Keep changes surgical, typed and consistent with existing patterns. Prefer
focused/table-driven tests. Surface errors with context; don't log secret-bearing
values. Document implemented versus planned behavior. Preserve published history.

```sh
cargo fmt --all -- --check
cargo test --workspace --no-default-features --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --workspace --all-features --locked
python3 scripts/check-boundaries.py
python3 -m unittest discover -s scripts
python3 scripts/apple.py test   # Apple Silicon Mac with Xcode 26+
cargo deny check
actionlint
zizmor .github/
npx --no-install markdownlint-cli2@0.24.2
```

Keep Cargo.lock tracked and package publication disabled. Rust is pinned in
`rust-toolchain.toml`, and dependency policy (advisories, licences, sources) in
`deny.toml`; bump the toolchain and CI's tool versions only in reviewed changes.
Add real Apple checks when targets exist; include every required job in **CI
Pass**, never rename that aggregate without matching infrastructure. Do not
restore archived release workflows or run the archived release helper.

kora is licensed AGPL-3.0-only, with the names policy in
[TRADEMARKS.md](TRADEMARKS.md), following kafkade-core's
[licensing decision](https://github.com/kafkade/kafkade-core/blob/main/docs/licensing.md).
Rust dependencies must pass `deny.toml`'s licence allow-list; a Swift or binary
dependency, or new MPL-2.0 crate, needs its licence checked by hand. Material
from elsewhere keeps its own terms and is listed in
[THIRD_PARTY.md](THIRD_PARTY.md). Outside code isn't accepted yet.

The workflow guard deliberately rejects any `tags:` key, including non-publishing
metadata uses. Such an addition requires an explicit policy review.

The files in `brand/` ([what they are](brand/brand-guidelines.md)) are
generated in kafkade's private brand repository and copied in. Never edit,
regenerate or add to them here; CI checks them against `brand/SHA256SUMS`.
Request mark or icon changes from the maintainer. Native interfaces use system
type.

## Spec-Driven Workflow

kora uses [Spec Kit](https://github.com/github/spec-kit) v1.5.0 with the kafkade
preset (`presets/kafkade` in `kafkade/agentkit`). `.specify/memory/constitution.md`
points back to this file; this file stays authoritative. The Claude integration's
skills in `.claude/skills/` serve both Claude Code and Copilot CLI.

Choose the lightest layer that is safe:

1. **Release contract:** requirement IDs in [docs/release-alpha.md](docs/release-alpha.md).
   Scope changes need maintainer approval. `ROADMAP.md` and `docs/archive/` are
   context, not scope.
2. **Issue:** the default for one PR-sized change, with scope, requirement IDs
   and acceptance criteria.
3. **Spec Kit feature** in `specs/NNN-short-name/`, created with `/speckit-specify`,
   `/speckit-plan`, `/speckit-tasks` and `/speckit-implement`. Required when a
   change touches persisted data, migrations or file formats (including OPML);
   encryption, keys, Keychain, backup, recovery, deletion or iCloud sync; the
   Swift/Rust boundary; adds a user journey; spans several PRs; or has open
   decisions with real trade-offs.
4. **ADR** in [docs/adr/](docs/adr/README.md) for lasting trade-offs found while
   planning; `Proposed` until the maintainer accepts it.

Run one Spec Kit command per maintainer request, then stop. The maintainer accepts
the spec before planning and the plan before tasks, and separately authorizes
implementation. Record an approval in an artifact's Approval table only when the
maintainer states it. Optional `/speckit-clarify`, `/speckit-analyze` and
`/speckit-checklist` runs do not replace approval.

Each Spec Kit feature lives on its own branch. `/speckit-specify` creates it
through Spec Kit's Git extension, from the default branch, with the same
`NNN-short-name` as its spec directory. Use `/speckit-kafkade-switch` to move
between features: it stashes unfinished work under the branch's name, switches,
fast-forwards, restores that branch's stash, and points `.specify/feature.json`,
which Git ignores, at the branch's spec. The preset replaces the extension's
auto-commit with `/speckit-git-commit`, which stages the work and proposes a
commit without making it. Do not edit generated files under `.specify/` or
`.claude/skills/` by hand; change the preset in agentkit and update it with
`specify preset update`. Spec Kit's scripts need a Python with PyYAML: if a
command reports that PyYAML is required, set `SPECKIT_PYTHON_EXECUTABLE` as the
preset README describes rather than installing packages into the system Python.
Specs use sanitized fixtures only, never private feeds, libraries or keys.

## Specs and releases

A spec is not a release. Specs and issues add user-facing entries under
`Unreleased` in `CHANGELOG.md` as they merge. The maintainer cuts a release when a
coherent set is ready (an alpha-contract stage or a build worth installing). No
Apple release or distribution path exists yet: R-12 defines its evidence, and
agents never tag, publish or restore archived release workflows. Choose the bump
from what accumulated:

- Before 1.0: features or incompatible changes bump the minor version;
  fixes-only releases bump the patch.
- From 1.0: Semantic Versioning, with incompatible changes as major.

Release notes name the specs they include and call out persisted format changes
that older builds can't read. Planned persisted formats will carry their own
version numbers, independent of the app version: the shared vault format's
records, keys and backup archive
([its versions](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#versions),
ADR-016) and kora's own data version.

## Git Policy

**Agents never create a commit; the maintainer makes every one.** Within
that rule, agents may:

- read Git state, and `git fetch`;
- stage with `git add`;
- create and switch branches with `git switch`, `/speckit-specify`, and
  `/speckit-kafkade-switch`;
- `git stash push` with a message, and `git stash pop` or `git stash apply`;
- update with `git pull --ff-only`;
- push a feature branch the maintainer has committed to, with
  `git push -u origin <branch>` the first time.

Agents never commit or amend, merge, rebase, cherry-pick, revert, reset,
restore or check out files over changes, clean, tag, drop or clear stashes,
delete branches, force-push, push the default branch, or use worktrees. They
don't create or change pull requests, issues, milestones, or labels unless the
maintainer asks. An authorized planning update is not permission to publish
code, apply infrastructure, alter signing/credentials or close an
implementation issue without acceptance evidence. Do not discard another
contributor's edits. Never stage secrets or read secret values to perform
documentation/configuration work.

After each change, stage it and propose a commit as `/speckit-git-commit`
describes: show the staged files and a ready `git commit -m '…'` command with
a message in this repository's commit style, then stop. The maintainer
reviews, edits, and runs it.
