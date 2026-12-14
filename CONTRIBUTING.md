# Contributing to kora

Read [PRODUCT.md](PRODUCT.md), the [alpha contract](docs/release-alpha.md),
[ADRs](docs/adr/README.md) and [agent policy](AGENTS.md). Follow the
[Code of Conduct](CODE_OF_CONDUCT.md). Contributions remain MIT OR Apache-2.0.

## Current development surface

Use current stable Rust (edition 2024), Python 3.11+ and Node.js/npm for Markdown
checks. The active `crates/kora-feed` library needs no audio device or ALSA.
Apple apps, bindings, vault and iCloud are planned: there is no Xcode build or
installation command yet. Add real commands/tests with those targets.

`legacy/cli` is dormant and independently built, not an alpha dependency or a
default contribution target. Its plaintext state/downloads and desktop engine
are not suitable Apple implementations.

## Checks

Run the relevant checks before asking the maintainer to review:

```sh
cargo fmt --all -- --check
cargo test --workspace --no-default-features --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --workspace --all-features --locked
python3 scripts/check-boundaries.py
python3 -m unittest discover -s scripts
npx --no-install markdownlint-cli2@0.24.2 --config .github/.markdownlint.json "**/*.md"
```

If Markdown lint is not installed/cached, use the same pinned runner as CI:
`npx markdownlint-cli2@0.24.2 --config .github/.markdownlint.json "**/*.md"`.
Commit the active Cargo.lock; an intentional dependency change may update it.
Do not install audio dependencies for an active-workspace failure.

## Contribution practices

Link the requirement/issue and distinguish implemented behavior from planned
scope. Use conventional change titles (`feat:`, `fix:`, `docs:`, `test:`,
`refactor:`, `chore:`), focused/table-driven tests, rustfmt and warning-free clippy.
Keep layers separate and errors contextual without logging secrets. Avoid unused
frameworks and speculative core crates.

Most changes need only an issue. Changes to persisted data or formats, encryption,
keys, backup, recovery, deletion, iCloud sync or the Swift/Rust boundary, new user
journeys, multi-PR work and open trade-offs go through a
[Spec Kit](https://github.com/github/spec-kit) feature in `specs/`, approved phase
by phase. Issue forms ask "Needs a spec?" to make this visible. See
"Spec-Driven Workflow" in [AGENTS.md](AGENTS.md).

Never include personal libraries, listening history, keys, private feed URLs or
credential-bearing logs in reports/fixtures. Use sanitized synthetic examples.
For vulnerabilities, follow [SECURITY.md](SECURITY.md), not public issues.

The maintainer reviews, commits and submits changes. AI assistants must not commit,
push, tag, change history, use worktrees or create/manage pull requests. Remote
planning edits require explicit authorization; they are not permission to apply
infrastructure or publish code.

## Reporting

Give the affected surface (active parser, future Apple build or dormant CLI),
revision/build, device/OS and reproducible expected/actual behavior. Do not follow
old CLI debug-logging advice for a private feed. Feature proposals should identify
the listener's task and whether they fit alpha or after-alpha.
