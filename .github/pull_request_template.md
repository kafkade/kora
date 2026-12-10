## Description

<!-- What does this PR do? Provide a brief summary of the changes. -->

## Related Issues

<!-- Link related issues: "Closes #123" or "Relates to #456" -->

## Type of Change

- [ ] Bug fix (non-breaking change that fixes an issue)
- [ ] New feature (non-breaking change that adds functionality)
- [ ] Documentation update
- [ ] Refactoring (no functional changes)
- [ ] CI / infrastructure
- [ ] Other (describe below)

## Module

<!-- Which modules are affected? Check all that apply. -->

- [ ] `crates/kora-feed/` — Provisional pure podcast parsing
- [ ] Shared domain / vault / sync (identify implementation, not just planned work)
- [ ] Apple UI / platform adapters (identify targets when present)
- [ ] `legacy/cli/` — Explicit dormant-code change, not an alpha dependency
- [ ] Brand / icons
- [ ] `docs/` — Documentation

## Checklist

- [ ] I have read [CONTRIBUTING.md](../CONTRIBUTING.md)
- [ ] `cargo test --workspace --all-features --locked` passes
- [ ] `cargo test --workspace --no-default-features --locked` passes
- [ ] `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` passes
- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo build --workspace --all-features --locked` passes
- [ ] `python3 scripts/check-boundaries.py` passes
- [ ] `python3 -m unittest discover -s scripts` passes
- [ ] Changed Markdown is linted; exact validation commands/results are recorded above
- [ ] Native target/device checks are recorded, or explicitly not applicable/not run
- [ ] Requirement IDs and implemented/planned status are accurate; no private data is included
- [ ] I have added tests for new functionality (if applicable)
- [ ] I have updated documentation (if applicable)
- [ ] I have updated CHANGELOG.md (if user-facing changes)
