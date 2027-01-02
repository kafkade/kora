# Contributing to kora

Read [PRODUCT.md](PRODUCT.md), the [alpha contract](docs/release-alpha.md),
[ADRs](docs/adr/README.md) and [agent policy](AGENTS.md). Follow the
[Code of Conduct](CODE_OF_CONDUCT.md).

**Outside code isn't accepted for now.** kora is licensed under AGPL-3.0-only,
and there isn't yet a rule for taking in code from others that can ship in the
App Store ([kafkade's licensing decision](https://github.com/kafkade/kafkade-core/blob/main/docs/licensing.md)).
Bug reports and feature ideas are welcome as issues.

## Current development surface

Use the Rust in `rust-toolchain.toml` (edition 2024), Python 3.11+ and
Node.js/npm for Markdown checks. The active crates, `kora-feed` (parsing),
`kora-ffi` (the Swift boundary) and `kora-trust-lab` (the spec 003 prototype,
which never ships), need no audio device or ALSA, and build on Linux; the
prototype's SQLCipher uses the system OpenSSL there (`libssl-dev`). The native iPhone and Mac apps in `apple/` need an Apple Silicon Mac
with Xcode 26.0 or later (see "Apple apps" below). The library, vault and
iCloud sync are planned, not built.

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
python3 scripts/apple.py test
cargo deny check
actionlint
zizmor .github/
npx --no-install markdownlint-cli2@0.24.2
```

If Markdown lint is not installed/cached, use the version CI pins:
`npx --yes markdownlint-cli2@0.24.2`. Files and rules come from
`.markdownlint-cli2.jsonc`, which editor integrations also read.
rustup installs the Rust version pinned in `rust-toolchain.toml` on first use.
Use the tool versions CI pins in `.github/workflows/ci.yml`: cargo-deny 0.22.3,
actionlint 1.7.12 and zizmor 1.33.1 (for example `uvx zizmor@1.33.1 .github/`).
Commit the active Cargo.lock; an intentional dependency change may update it.
Do not install audio dependencies for an active-workspace failure.

## Apple apps

`scripts/apple.py` builds and checks the apps, locally and in CI's **Apple apps**
job ([contract](specs/002-apple-foundation/contracts/apple-build.md)). CI uses
Xcode 26.6; locally any Xcode 26.0 or later on an Apple Silicon Mac works.

```sh
python3 scripts/apple.py tools   # checksum-pinned XcodeGen into target/tools
python3 scripts/apple.py build   # Rust libraries, Swift bindings, Xcode project
python3 scripts/apple.py test    # build, then every Apple check
```

After `build`, open `apple/Kora.xcodeproj` and run the `Kora` (iPhone) or
`KoraMac` scheme. Run `build` again after changing Rust code: Xcode stops with
"Rust bindings are stale" until you do. The generated project, Swift bindings,
C header, module map and copied test fixtures are ignored by Git; never edit or
commit them. The app icons in `apple/Shared/Assets.xcassets` are copies of the
brand outputs; refresh them with `python3 scripts/apple.py icons`.

UI tests launch with `launchWithSyntheticFeeds()`: synthetic feeds and the Debug
UI test fixture, an encrypted library in its own folder and Keychain service,
emptied at each launch unless a test passes `reset: false` to relaunch with the
same library. The ordinary UI run skips `InterruptionTests`; `apple.py test`
runs its steps in order, one `xcodebuild` run each, with
`TEST_RUNNER_KORA_INTERRUPTIONS=1`, and checks the stopped write between them.
Accessibility audits enlarge the text, then flag whatever text the screen's or
sheet's edge cuts, a different element from run to run: keep a screen short
enough to fit, or record a narrow exception in the spec's plan.

The simulator and unsigned builds need no Apple account. To run on a device,
create `apple/Config/Local.xcconfig` (ignored) with your
`DEVELOPMENT_TEAM = <team ID>`. Outside the maintainer's team, also set your own
identifier, such as `KORA_BUNDLE_ID = dev.<name>.kora`: only the maintainer's
team signs `com.kafkade.kora` (ADR-010), and the scripts refuse other
`com.kafkade.` identifiers. Tests use a dedicated `kora tests` simulator, so
they don't disturb other projects' simulators. Other projects' UI tests on the
same Mac still slow kora's and can drop keystrokes, so check
`ps aux | grep xcodebuild` before `apple.py test`, and rerun a UI test that
fails only while others run before treating it as a bug.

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

The maintainer reviews, commits and submits changes. AI assistants never commit;
they follow the Git Policy in [AGENTS.md](AGENTS.md), which lists the few Git
operations they may run (staging, branches, stashes, fast-forward pulls). Remote
planning edits require explicit authorization; they are not permission to apply
infrastructure or publish code.

## Reporting

Give the affected surface (active parser, future Apple build or dormant CLI),
revision/build, device/OS and reproducible expected/actual behavior. Do not follow
old CLI debug-logging advice for a private feed. Feature proposals should identify
the listener's task and whether they fit alpha or after-alpha.

## Licence

kora is licensed under [AGPL-3.0-only](LICENSE). Contributions, once accepted,
are licensed the same way. The kora name, mark and icon are covered by the
[names policy](TRADEMARKS.md), and material from elsewhere keeps its own terms
([THIRD_PARTY.md](THIRD_PARTY.md)).
