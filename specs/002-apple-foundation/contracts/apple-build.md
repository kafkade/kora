# Contract: Apple build and check commands

`scripts/apple.py` is the single entry point for building and testing the Apple
apps, locally and in CI (FR-016, FR-017). It is standard library only and runs
on the macOS system Python (3.9), because Xcode's build phase calls it. Its pure
functions (bundle-identifier rule, stamp hashing, generated-Swift checks, source
checks) are unit-tested in `scripts/test_apple.py`, which runs under the
existing `python3 -m unittest discover -s scripts`.

## Commands

| Command | Does | Fails when |
| --- | --- | --- |
| `python3 scripts/apple.py tools` | Downloads XcodeGen 2.49.1 into `target/tools/` and verifies its SHA-256 | Download or checksum fails |
| `python3 scripts/apple.py icons [--check]` | Copies the brand app icons into the asset catalog; with `--check`, only compares | `--check` finds a difference |
| `python3 scripts/apple.py build` | Checks prerequisites; adds Rust's iOS targets; builds the Debug (`fault-injection`) and Release libraries for macOS, iOS simulator and iOS device; generates bindings; copies test fixtures; writes the stamp; syncs icons; generates the Xcode project | Any prerequisite is missing; any step fails; the generated Swift has a non-throwing export |
| `python3 scripts/apple.py test` | `build`, then the checks below | Any check fails |
| `python3 scripts/apple.py stamp --check` | Recomputes the bindings stamp and compares it (see "Stamp"); called by the Xcode "Check Rust bindings" phase and by `test` | The stamp is missing or differs |

`test` runs, in order:

1. `icons --check`; the stamp check; the Swift source check (no `print`,
   `NSLog`, `os_log`, `Logger`, `try!` on boundary calls, or App Transport
   Security exceptions in `Info.plist` settings).
2. `swift test` for `apple/KoraKit` on the Mac, linked to the Debug macOS
   library.
3. `xcodebuild test` for the `KoraKit` and `Kora` (UI tests) schemes on the
   iPhone simulator.
4. Unsigned Release builds (`CODE_SIGNING_ALLOWED=NO`) of `Kora` for a generic
   iOS device and of `KoraMac` for macOS.
5. Release checks:
   - The fault sentinel is absent from both Release app binaries and present in
     the Debug library.
   - `vtool -show-build` reports minimum OS 17.0 (iOS) and 14.0 (macOS) for the
     apps and libraries.
   - Both apps' `CFBundleDisplayName` is `kora`.
   - The bundle identifier is the configured one.

## Prerequisite checks (`build`)

Each prints the missing item and how to get it, then exits with status 1:

- Apple Silicon Mac.
- Xcode 26.0 or later selected (`xcodebuild -version`). In CI, exactly the
  Xcode named by `KORA_CI_XCODE`.
- The Rust toolchain from `rust-toolchain.toml` (`rustup` installs it on first
  use).
- XcodeGen 2.49.1 in `target/tools/` (run `apple.py tools`).
- Bundle identifier rule: `KORA_BUNDLE_ID` (from the environment or
  `apple/Config/Local.xcconfig`) is `com.kafkade.kora` or does not start with
  `com.kafkade.`.

## Stamp

`target/apple-ffi/bindings.stamp` contains the SHA-256 of the sorted contents
of `Cargo.lock`, `Cargo.toml`, `crates/*/Cargo.toml` and `crates/*/src/**/*.rs`.
The Xcode build phase "Check Rust bindings" and `test` run `stamp --check`, which recomputes it and fails with
"Rust bindings are stale: run python3 scripts/apple.py build" on a mismatch or
missing stamp.

## Outputs (all ignored by Git)

```text
target/apple-ffi/{debug,release}/{macos,ios-simulator,ios-device}/libkora_ffi.a
target/apple-ffi/bindings.stamp
target/tools/xcodegen/
target/apple-results/*.xcresult
apple/Kora.xcodeproj/
apple/KoraKit/Sources/KoraFFI/{KoraFFI.h,module.modulemap}
apple/KoraKit/Sources/KoraKit/Generated/KoraKit.swift
apple/KoraKit/Tests/KoraKitTests/Fixtures/
apple/Config/Local.xcconfig        # developer-owned, optional
```

## CI job

```yaml
apple:
  name: Apple apps
  runs-on: macos-26
  timeout-minutes: 45
  env:
    DEVELOPER_DIR: /Applications/Xcode_26.6.app/Contents/Developer
    KORA_CI_XCODE: "26.6"
  steps: checkout (no persisted credentials) → rustup toolchain install →
         Swatinem/rust-cache → python3 scripts/apple.py tools →
         python3 scripts/apple.py test → upload target/apple-results (always,
         7 days)
```

`ci-pass` adds `apple` to `needs`. The job runs on every pull request and push
to `main`, with no path filter (D6).
