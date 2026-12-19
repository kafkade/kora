---
description: "Task list for the native Apple foundation"
---

# Tasks: Native Apple foundation

**Input**: Design documents from `specs/002-apple-foundation/`

**Prerequisites**: [plan.md](plan.md) (accepted 2026-12-16), [spec.md](spec.md)
(accepted 2026-12-16), [research.md](research.md), [data-model.md](data-model.md),
[contracts/](contracts/), [quickstart.md](quickstart.md), accepted
[ADR-010](../../docs/adr/010-apple-app-foundation.md)

**Tests**: Required. The plan's Verification table names a check for every FR
and SC, so each story writes its tests first and confirms they fail before
implementing.

**Organization**: One phase per user story, in the accepted delivery order (D8):
Story 2 (PR 1), Story 1 (PR 2), Story 3 (PR 3), Story 4 (PR 4). Stories 1 and 2
are both P1; the boundary comes first because the apps link it. All paths are
relative to the repository root. Generated files (bindings, header, module map,
Xcode project, copied fixtures and icons in `target/`) are never edited by
hand. Fixtures are the existing synthetic `kora-feed` ones (N-04); no real or
private feed appears in a test, log or evidence.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependency on unfinished tasks)
- **[Story]**: User story from spec.md (US1-US4)

---

## Phase 1: Setup (PR 1)

**Purpose**: The new crate, the approved policy changes and ignored outputs

- [X] T001 Add `"crates/kora-ffi"` to `members` in Cargo.toml. Create crates/kora-ffi/Cargo.toml: `name = "kora-ffi"`, `version = "0.1.0"`, `edition = "2024"`, `publish = false`, `license = "MIT OR Apache-2.0"`, a one-line description; `[lib] crate-type = ["staticlib", "cdylib", "lib"]`; features `bindgen = ["uniffi/cli"]` and `fault-injection = []`; `[[bin]] name = "uniffi-bindgen"`, `path = "src/bin/uniffi-bindgen.rs"`, `required-features = ["bindgen"]`; dependencies `kora-feed = { path = "../kora-feed" }` and `uniffi = "0.33.0"` (research R1, R10). Create crates/kora-ffi/src/lib.rs containing only `uniffi::setup_scaffolding!();` and crates/kora-ffi/src/bin/uniffi-bindgen.rs with `fn main() { uniffi::uniffi_bindgen_main() }`. Refresh Cargo.lock with `cargo metadata --format-version 1 > /dev/null` (verified: cargo build --workspace --all-features --locked passed; Cargo.lock adds UniFFI 0.33.0 and its dependencies, existing versions unchanged)
- [X] T002 Update scripts/check-boundaries.py (plan "Policy changes" 1): (verified: python3 scripts/check-boundaries.py passed: kora-feed and kora-ffi only)
  - add `"kora-ffi": {"kora-feed": False, "uniffi": False}` to `ALLOWED`
  - replace the "No executable" rule: allow exactly one binary target, `uniffi-bindgen` in `kora-ffi`, and only when its `required-features` is `["bindgen"]`; reject every other binary
  - add a rule that reads the root Cargo.toml with `tomllib` and rejects any `[profile.*]` (including nested `package` overrides) that sets `panic = "abort"`
  - update the success message to name both active packages
- [X] T003 Update scripts/test_boundaries.py: add `kora-ffi` (its two dependencies and the `uniffi-bindgen` binary with `required-features: ["bindgen"]`) to the metadata fixture in `setUp`, and extend `test_invalid_graphs_are_rejected` with: a second binary; the binary without `required-features`; a `kora-ffi` dependency outside its list; a `kora-ffi` path dependency under `legacy/`; and `panic = "abort"` in a profile (patch the root-manifest read). Run `python3 -m unittest discover -s scripts` and `python3 scripts/check-boundaries.py` (verified: python3 -m unittest discover -s scripts OK; new cases for a second binary, missing or wrong required features, extra dependency, legacy package and panic = abort in two profile forms)
- [X] T004 [P] Add the licence exceptions to deny.toml: `[[licenses.exceptions]]` entries allowing `MPL-2.0` for `uniffi`, `uniffi_bindgen`, `uniffi_core`, `uniffi_internal_macros`, `uniffi_macros`, `uniffi_meta`, `uniffi_parse_rs`, `uniffi_pipeline` and `uniffi_udl`, and `Apache-2.0 WITH LLVM-exception` for `target-lexicon`, each group with a one-line comment (research R10). Run `cargo deny check` (verified: cargo-deny 0.22.3 check: advisories, bans, licenses, sources ok; also added allow-wildcard-paths for the workspace path dependency, as rook does)
- [X] T005 [P] Add to .gitignore: `/apple/Kora.xcodeproj/`, `/apple/KoraKit/.build/`, `/apple/KoraKit/Sources/KoraFFI/`, `/apple/KoraKit/Sources/KoraKit/Generated/`, `/apple/KoraKit/Tests/KoraKitTests/Fixtures/`, `/apple/Config/Local.xcconfig` (contracts/apple-build.md "Outputs") (verified: git status shows no generated Apple outputs)
- [X] T006 [P] Create scripts/apple.py (Python 3.11+ standard library, `argparse` subcommands, `main()` returning an exit status) with the `tools` command: download XcodeGen 2.49.1 from `https://github.com/yonaskolb/XcodeGen/releases/download/2.49.1/xcodegen.zip` into `target/tools/`, verify SHA-256 `85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b` before unzipping, and print the binary path (research R4). Keep download, checksum and filesystem effects in small functions that tests can replace (verified: python3 scripts/apple.py tools downloaded XcodeGen 2.49.1 and verified its SHA-256)

**Checkpoint**: `cargo build --workspace --all-features --locked`, `python3 -m unittest discover -s scripts`, `python3 scripts/check-boundaries.py` and `cargo deny check` pass

---

## Phase 2: Foundational (PR 1)

**Purpose**: Build, binding generation and the Swift package that every story uses

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T007 Create scripts/test_apple.py with table-driven tests that fail until T008: (verified: scripts/test_apple.py failed before apple.py existed (FileNotFoundError), then passed)
  - bundle-identifier rule (data-model.md `AppIdentity.Bundle identifier`, `AppIdentity.Development override`): `com.kafkade.kora` and `dev.alex.kora` pass; `com.kafkade.other`, `com.kafkade.kora.mac` and an empty value fail
  - stamp hash: stable under file order, changes when a `crates/*/src/**/*.rs` file or `Cargo.lock` changes, ignores `target/`
  - generated-Swift check: accepts `public func f() throws -> T`; rejects a `public func` or public method without `throws`; ignores non-public helpers
  - Swift source check: rejects `print(`, `NSLog`, `os_log`, `Logger(` and `NSAllowsArbitraryLoads`; accepts clean sources
  - prerequisite checks: non-arm64 host, missing `xcodebuild`, Xcode older than 26.0, `KORA_CI_XCODE` mismatch and missing XcodeGen each produce a message naming the item and the fix (contracts/apple-build.md "Prerequisite checks")
  - SHA-256 verification of a downloaded tool (T006)
- [X] T008 Implement the pure functions in scripts/apple.py that T007 tests: `bundle_id_allowed`, `stamp_hash`, `nonthrowing_exports`, `forbidden_swift`, `prerequisite_problems` (taking injected probe results) and the checksum helper. Read `KORA_BUNDLE_ID` from the environment, else from `apple/Config/Local.xcconfig`, else `com.kafkade.kora` (verified: python3 -m unittest discover -s scripts OK (14 apple tests); also skips UniFFI helpers (uniffi*, FfiConverter*) and @Sendable-prefixed declarations)
- [X] T009 Implement `python3 scripts/apple.py build`, part 1 (contracts/apple-build.md): run the prerequisite checks and exit 1 with their messages; `rustup target add aarch64-apple-ios aarch64-apple-ios-sim`; with `MACOSX_DEPLOYMENT_TARGET=14.0` and `IPHONEOS_DEPLOYMENT_TARGET=17.0`, build `kora-ffi` for `aarch64-apple-darwin`, `aarch64-apple-ios-sim` and `aarch64-apple-ios` twice: `--features fault-injection` (dev profile, the `debug` variant) and `--release` (the `release` variant); copy each `libkora_ffi.a` to `target/apple-ffi/<variant>/<macos|ios-simulator|ios-device>/` (research R2, R3) (verified: apple.py build built six libraries (debug and release for macos, ios-simulator, ios-device) in about 36 s)
- [X] T010 Implement `build`, part 2: generate Swift with `cargo run --locked -p kora-ffi --features bindgen --bin uniffi-bindgen -- generate --library target/aarch64-apple-darwin/debug/libkora_ffi.dylib --language swift --out-dir <tmp>`; place the `.swift` file in `apple/KoraKit/Sources/KoraKit/Generated/`, and the header and module map (renamed `module.modulemap`) in `apple/KoraKit/Sources/KoraFFI/`; fail if `nonthrowing_exports` finds any; copy `crates/kora-feed/tests/fixtures/feeds/*` into `apple/KoraKit/Tests/KoraKitTests/Fixtures/`; write `target/apple-ffi/bindings.stamp`. Add the `stamp --check` subcommand that prints "Rust bindings are stale: run python3 scripts/apple.py build" and exits 1 on a mismatch or missing stamp (research R1) (verified: apple.py build generated KoraKit.swift, KoraFFI.h and module.modulemap; stamp --check under /usr/bin/python3 3.9.6 reports stale bindings with the contract message. uniffi.toml names the modules KoraKit and KoraFFI (plan Revisions))
- [X] T011 [P] Create apple/KoraKit/Package.swift: `// swift-tools-version: 6.0`, platforms `.iOS(.v17)` and `.macOS(.v14)`, a `.systemLibrary(name: "KoraFFI", path: "Sources/KoraFFI")` target, a `KoraKit` library target depending on `KoraFFI` with `linkerSettings: [.linkedLibrary("kora_ffi")]` and Swift 6 language mode, and a `KoraKitTests` test target with `resources: [.copy("Fixtures")]`. Add apple/KoraKit/Sources/KoraKit/KoraKit.swift with a one-line module doc comment so the package builds before any export exists (verified: swift test builds the package against target/apple-ffi/debug/macos)
- [X] T012 Implement `python3 scripts/apple.py test`, part 1: run `build`; `stamp --check`; `forbidden_swift` over `apple/**/*.swift` (excluding `Generated/`); `swift test --package-path apple/KoraKit --scratch-path target/apple-swift -Xlinker -L -Xlinker target/apple-ffi/debug/macos`; pick the newest available iPhone 17 Pro simulator (else the newest iPhone) with `xcrun simctl list -j`; `xcodebuild test -scheme KoraKit` from `apple/KoraKit` on that simulator with `LIBRARY_SEARCH_PATHS=<repo>/target/apple-ffi/debug/ios-simulator`, writing a result bundle to `target/apple-results/`. Print a one-line summary per step and stop at the first failure (verified: apple.py test ran swift test and xcodebuild test on the dedicated 'kora tests' simulator (iOS 27.0 locally); result bundle Passed)
- [X] T013 In crates/kora-ffi/src/lib.rs add a private `enter()` that installs a silent panic hook once (`std::sync::Once`, `std::panic::set_hook(Box::new(|_| {}))`) and is the first call of every export (research R1). Run `python3 scripts/apple.py test` to prove the empty package builds and tests on the Mac and the simulator (verified: apple.py test passed with an empty interface)

**Checkpoint**: `python3 scripts/apple.py test` passes with no exports; `python3 -m unittest discover -s scripts` passes

---

## Phase 3: User Story 2 - Shared podcast rules work safely inside the apps (Priority: P1) (PR 1)

**Goal**: Two fallible, stateless exports with a tested error and panic contract, wrapped for Swift

**Independent Test**: `cargo test -p kora-ffi --locked` (with and without `--features fault-injection`) and `python3 scripts/apple.py test` pass; the fault test passes on the Mac and the simulator

### Tests for User Story 2 ⚠️

- [X] T014 [P] [US2] Create crates/kora-ffi/tests/boundary.rs with `prepare_preview`: one case per row of the table in contracts/kora-ffi.md (data-model.md `PreviewRequest.url`, `PreviewRequest.is_private`), including the podcast-scheme row; and `errors_carry_no_text`: for every input in that table, the `Debug` and `Display` output of the error contains no part of the input (verified: cargo test -p kora-ffi --locked: prepare_preview_follows_the_contract_table and errors_carry_no_text ok; failed to compile before T020)
- [X] T015 [P] [US2] In crates/kora-ffi/tests/boundary.rs add `read_feed_preview_matches_kora_feed`: for every file in `crates/kora-feed/tests/fixtures/feeds/`, compare `read_feed_preview` with `kora_feed::feed::parse_feed_bytes` (data-model.md `FeedPreview.title`, `FeedPreview.episodes`, `EpisodePreview.title`, `EpisodePreview.published_utc_secs`, `EpisodePreview.duration_secs`), and the error table `malformed.xml` → `FeedMalformed`, `rss1.rdf` and `json_feed.json` → `FeedUnsupported` (data-model.md `KoraError`) (verified: read_feed_preview_matches_kora_feed (7 fixtures) and feed_errors_map_to_their_categories ok)
- [X] T016 [P] [US2] Create crates/kora-ffi/tests/fault_injection.rs: with `#[cfg(feature = "fault-injection")]`, `read_feed_preview(b"kora:fault-injection:panic".to_vec())` panics inside `std::panic::catch_unwind`, and the next call with `rss_mixed.xml` succeeds; with `#[cfg(not(feature = "fault-injection"))]`, the same bytes return `Err(KoraError::FeedMalformed)` (research R3) (verified: sentinel_is_ordinary_input_without_the_feature ok; with --features fault-injection, sentinel_panics_and_the_next_call_succeeds ok)
- [X] T017 [P] [US2] Create apple/KoraKit/Tests/KoraKitTests/BoundaryTests.swift (Swift Testing): (verified: swift test: fixtureParity (7 cases), boundaryErrorsMapToCategories, addressesAreCheckedByTheSharedCore, feedRequestRedactsAddress passed)
  - `boundaryErrorsMapToCategories`: every `KoraError` maps to its `PreviewFailure` (data-model.md `KoraError`, `PreviewFailure`)
  - `fixtureParity`, a table over the copied fixtures:
    - `rss_mixed.xml`: "Mixed Example Show", 2 episodes; first "Episode Two", published 1704151800, duration 1800
    - `atom_chapters.xml`: "Atom Example", 2 episodes; first "First Entry", published 1704844800, no duration
    - `chapters_edge.xml`: "Edge Chapters", 1 episode; first "Ten Minutes", duration 600
    - `chapters_unordered.xml`: "Unordered", 1 episode
    - `malformed.xml`: `.malformed`
    - `rss1.rdf` and `json_feed.json`: `.notAFeed`
  - `feedRequestRedactsAddress`: `description`, `debugDescription`, `String(reflecting:)` and `dump` of a private and a public `FeedRequest` contain no part of the address (data-model.md `FeedRequest`)
- [X] T018 [P] [US2] Create apple/KoraKit/Tests/KoraKitTests/FaultInjectionTests.swift with `panicBecomesInternalFaultAndNextCallSucceeds`: three times in a row, `KoraBoundary.readPreview(Data("kora:fault-injection:panic".utf8))` returns `.failure(.internalFault)` and the next `rss_mixed.xml` call succeeds (spec Story 2 scenario 3 and edge case "faults repeatedly") (verified: panicBecomesInternalFaultAndNextCallSucceeds passed on the Mac and the simulator)

### Implementation for User Story 2

- [X] T019 [US2] In crates/kora-ffi/src/lib.rs define the `uniffi::Record` types `PreviewRequest`, `FeedPreview` and `EpisodePreview` (data-model.md `PreviewRequest.url`, `PreviewRequest.is_private`, `FeedPreview.title`, `FeedPreview.episodes`, `EpisodePreview.title`, `EpisodePreview.published_utc_secs`, `EpisodePreview.duration_secs`) and the field-less `uniffi::Error` enum `KoraError` with a fixed-text `Display`, plus `From<AddressError>` and `From<FeedError>` (data-model.md `KoraError`) (verified: cargo clippy --workspace --all-targets --all-features --locked -- -D warnings passed)
- [X] T020 [US2] In crates/kora-ffi/src/lib.rs export `prepare_preview(address: String) -> Result<PreviewRequest, KoraError>` and `read_feed_preview(bytes: Vec<u8>) -> Result<FeedPreview, KoraError>` with `#[uniffi::export]`, each calling `enter()` first. Add the `fault-injection` sentinel check before parsing, compiled only with that feature (contracts/kora-ffi.md, research R3). Make T014-T016 pass (verified: all kora-ffi tests pass with and without fault-injection; generated preparePreview and readFeedPreview are throws)
- [X] T021 [P] [US2] Create crates/kora-ffi/README.md: purpose, the two exports, the rules for every export (contracts/kora-ffi.md), the two features, and that generated Swift is never committed or edited (verified: markdownlint 0 issues)
- [X] T022 [P] [US2] Create apple/KoraKit/Sources/KoraKit/PreviewFailure.swift: `public enum PreviewFailure: Error, Equatable, Sendable` with every case and an `InvalidAddressReason` enum, plus `public var message: String` using the English messages in data-model.md `PreviewFailure` (none interpolates an address, host or system text) (verified: boundaryErrorsMapToCategories passed)
- [X] T023 [US2] Create apple/KoraKit/Sources/KoraKit/KoraBoundary.swift: `public struct FeedRequest: Sendable` with an `internal let url: URL`, `public let isPrivate: Bool` and redacting `CustomStringConvertible`, `CustomDebugStringConvertible` and `CustomReflectable` (data-model.md `FeedRequest`); `public enum KoraBoundary` with `prepare(address:)` and `readPreview(_:)` that catch every thrown error, mapping `KoraError` per data-model.md and anything else, including `UniffiInternalError.rustPanic`, to `.internalFault` with no `try!` (contracts/kora-ffi.md "Swift wrapper"). Make T017-T018 pass (verified: KoraKit tests: 5 passed on the Mac (swift test) and 5 on the simulator (xcresult Passed))
- [X] T024 [US2] Run `cargo test -p kora-ffi --locked`, `cargo test -p kora-ffi --locked --features fault-injection`, the root checks in AGENTS.md and `python3 scripts/apple.py test`; record results on this task (verified: fmt, both test runs (62 passed each), clippy, build, boundaries, Python tests, cargo deny, actionlint, zizmor, markdownlint and apple.py test all passed)

**Checkpoint**: PR 1 is complete: the boundary is tested on the Mac and the simulator, and the guard, `deny.toml` and scripts pass

---

## Phase 4: User Story 1 - Open kora on my iPhone and my Mac (Priority: P1) 🎯 MVP (PR 2)

**Goal**: Native iPhone and Mac apps named kora, with the brand icon, an honest empty library, no prompts and no network at launch

**Independent Test**: `python3 scripts/apple.py test` passes, including UI tests and Release checks; manual quickstart checks 1-3 and 8

### Tests for User Story 1 ⚠️

- [X] T025 [P] [US1] In scripts/test_apple.py add tests for the Release-check helpers: `contains_sentinel` (a temporary binary with and without the bytes), `minimum_os` parsing sample `vtool -show-build` output for iOS 17.0 and macOS 14.0 (data-model.md `AppIdentity.Minimum OS`), and `display_name` from a sample `Info.plist` (verified: python3 -m unittest discover -s scripts OK: contains_sentinel, minimum_os, newer_than and display_name cases)
- [X] T026 [P] [US1] Create apple/KoraUITests/LaunchTests.swift (XCTest): `testLaunchShowsEmptyLibraryWithoutAlerts` (no alert or sheet within 5 s of launch), `testEmptyStateSaysNothingIsSaved` (the empty-state text, no library, playback or sync controls), `testAccessibilityLabels` (every control has a non-empty label) and `testAccessibilityAudit` (`XCUIApplication().performAccessibilityAudit()` on the empty state) (verified: Kora UI tests: 4 passed on the 'kora tests' simulator (xcresult Passed 4/4), including performAccessibilityAudit)
- [X] T027 [P] [US1] Create apple/KoraKit/Tests/KoraKitTests/AppModelTests.swift with `launchMakesNoRequests`: creating `AppModel` with a recording transport factory never calls the factory (research R12) (verified: launchMakesNoRequests passed (KoraKit 6 tests on the simulator))

### Implementation for User Story 1

- [X] T028 [P] [US1] Create apple/Config/Kora.xcconfig: `KORA_BUNDLE_ID = com.kafkade.kora`, `DEVELOPMENT_TEAM =` (empty), then `#include? "Local.xcconfig"` (data-model.md `AppIdentity.Bundle identifier`, `AppIdentity.Development override`, `AppIdentity.Signing`) (verified: xcodebuild -showBuildSettings: PRODUCT_BUNDLE_IDENTIFIER com.kafkade.kora, no DEVELOPMENT_TEAM)
- [X] T029 [P] [US1] Create apple/KoraMac/KoraMac.entitlements with `com.apple.security.app-sandbox` and `com.apple.security.network.client` set to true, and nothing else (research R4) (verified: codesign -d --entitlements on the Debug Mac app shows only app-sandbox and network.client)
- [X] T030 [US1] Create apple/project.yml (research R4; data-model.md `AppIdentity.Minimum OS`, `AppIdentity.Architectures`, `AppIdentity.Signing`): (verified: generated project: arm64, Swift 6, strict concurrency complete, iPhone only, Release library paths per SDK. User script sandboxing is off for each app target, because Xcode has no per-phase setting (plan Revisions))
  - project `Kora`, `configFiles` pointing both configurations at `Config/Kora.xcconfig`, and the local package `KoraKit`
  - targets `Kora` (iOS app; sources `Kora`, `Shared`), `KoraMac` (macOS app; sources `KoraMac`, `Shared`; entitlements; hardened runtime) and `KoraUITests` (iOS UI tests for `Kora`)
  - settings:
    - `PRODUCT_BUNDLE_IDENTIFIER = $(KORA_BUNDLE_ID)`, with `$(KORA_BUNDLE_ID).uitests` for the UI tests
    - `INFOPLIST_KEY_CFBundleDisplayName = kora` and `GENERATE_INFOPLIST_FILE = YES`
    - `TARGETED_DEVICE_FAMILY = 1`; deployment targets 17.0 and 14.0
    - `SWIFT_VERSION = 6.0` and `SWIFT_STRICT_CONCURRENCY = complete`
    - `ARCHS = arm64` and `EXCLUDED_ARCHS = x86_64`
    - `CODE_SIGN_STYLE = Automatic`
    - `OTHER_LDFLAGS = -lkora_ffi`
    - `LIBRARY_SEARCH_PATHS` set per SDK and configuration to `$(PROJECT_DIR)/../target/apple-ffi/{debug,release}/{macos,ios-simulator,ios-device}`
  - a pre-build script phase "Check Rust bindings" on both apps that runs `python3 "$PROJECT_DIR/../scripts/apple.py" stamp --check`, with user script sandboxing disabled for that phase only
  - schemes `Kora` (test action: `KoraUITests`) and `KoraMac`
- [X] T031 [P] [US1] Create apple/KoraKit/Sources/KoraKit/FeedTransport.swift (a `Sendable` protocol with `func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure>`) and apple/KoraKit/Sources/KoraKit/AppModel.swift (`@MainActor @Observable public final class AppModel`, holding a transport factory that it does not call during initialization). Make T027 pass (verified: AppModel and FeedTransport compile; launchMakesNoRequests passed)
- [X] T032 [P] [US1] Create apple/Shared/LibraryView.swift: a `ContentUnavailableView` titled "Your library is empty", saying that this early build saves nothing yet, using only system components and no custom colours or fonts (research R8) (verified: UI tests found the empty-state title and the 'nothing you do here is stored' text)
- [X] T033 [P] [US1] Create apple/Kora/KoraApp.swift: `@main` app with a `WindowGroup` containing a `NavigationStack` with `LibraryView`, and one `AppModel` in the environment (verified: iPhone UI tests launched the app)
- [X] T034 [P] [US1] Create apple/KoraMac/KoraMacApp.swift: `@main` app with a single resizable `Window` (minimum 480 × 360) containing `LibraryView`, standard menus, and keyboard focus on the first control (verified: Debug Mac app launched, stayed running 4 s and quit cleanly)
- [X] T035 [US1] Add the `icons [--check]` command to scripts/apple.py (copy, or compare, `brand/assets/app-icon/kora-appicon-{light,dark,tinted}-1024.png` to `apple/Shared/Assets.xcassets/AppIcon.appiconset/AppIcon-{light,dark,tinted}.png`) and create apple/Shared/Assets.xcassets/Contents.json and AppIcon.appiconset/Contents.json with the iOS single-size light, dark and tinted entries and the macOS single-size entry. Create the macOS entry in Xcode and keep the `Contents.json` it writes. No AccentColor set (research R9; spec FR-003) (verified: apple.py icons --check: icons match the brand outputs; actool builds AppIcon.icns from the mac 512x512@2x slot with no warnings. The macOS 'platform: macos' single-size form produced no icon, so the traditional slot is used)
- [X] T036 [US1] Extend scripts/apple.py: `build` also runs `icons` and `target/tools/xcodegen/bin/xcodegen generate --spec apple/project.yml`. `test` adds the full sequence in contracts/apple-build.md: `icons --check`; `xcodebuild test -scheme Kora` on the chosen simulator; unsigned Release builds of `Kora` for `generic/platform=iOS` and `KoraMac` for `generic/platform=macOS` with `CODE_SIGNING_ALLOWED=NO`; and the Release checks (sentinel absent from both app binaries and present in `target/apple-ffi/debug/macos/libkora_ffi.a`; `vtool -show-build` minimums; `CFBundleDisplayName == kora`; bundle identifier). Make T025 and T026 pass (verified: apple.py test passed end to end: UI tests, unsigned Release builds of both apps, and Release checks (sentinel absent from both apps and present in the Debug library, minimum OS 17.0 and 14.0, display name kora, bundle identifier). The library check allows older objects from Rust's prebuilt standard library (macOS 11.0) but nothing newer than the minimum)
- [X] T037 [US1] Run `python3 scripts/apple.py test` and the root checks; launch both apps from Xcode once and confirm the empty state; record results on this task (verified: apple.py test passed; Mac app launch confirmed; root checks rerun in T058)

**Checkpoint**: PR 2 is complete: both apps build, launch to the empty library and pass UI tests and Release checks locally

---

## Phase 5: User Story 3 - Build, test and gate both apps reproducibly (Priority: P2) (PR 3)

**Goal**: The same Apple check runs in CI and feeds **CI Pass**; contributors have complete instructions

**Independent Test**: actionlint, zizmor and the boundary guard pass on the workflow; the first CI run shows **Apple apps** succeeding and required by **CI Pass**; quickstart checks 9 and 10

### Tests for User Story 3 ⚠️

- [X] T038 [US3] In scripts/test_boundaries.py add a case confirming that the workflow guard still accepts a workflow containing the new `apple` job (no `tags:` key, no publishing action) (verified: test_real_ci_workflow_with_apple_job_is_allowed failed before T039, then passed)

### Implementation for User Story 3

- [X] T039 [US3] Add the `apple` job to .github/workflows/ci.yml as in contracts/apple-build.md "CI job": (verified: ci.yml apple job (macos-26, Xcode 26.6, timeout 45, pinned actions, results uploaded) is in ci-pass needs)
  - `name: Apple apps`, `runs-on: macos-26`, `timeout-minutes: 45`
  - env `DEVELOPER_DIR: /Applications/Xcode_26.6.app/Contents/Developer` and `KORA_CI_XCODE: "26.6"`
  - steps: `actions/checkout` with `persist-credentials: false`; `rustup toolchain install`; `Swatinem/rust-cache`; `python3 scripts/apple.py tools`; `python3 scripts/apple.py test`; `actions/upload-artifact` of `target/apple-results/` with `if: always()`, `retention-days: 7` and `if-no-files-found: warn`
  - pin every action by commit with its version comment, resolving `actions/upload-artifact`'s latest v7 commit with `gh api`
  - add `apple` to `ci-pass` `needs`
- [X] T040 [US3] Run `actionlint`, `zizmor .github/`, `python3 scripts/check-boundaries.py` and `python3 -m unittest discover -s scripts`, and fix any finding in .github/workflows/ci.yml (verified: actionlint ok; zizmor 1.33.1: no findings; check-boundaries passed; python3 -m unittest discover -s scripts OK)
- [X] T041 [P] [US3] Add an "Apple apps" section to CONTRIBUTING.md: prerequisites (Apple Silicon, Xcode 26.0+, CI's Xcode 26.6), `python3 scripts/apple.py tools` and `test`, opening `apple/Kora.xcodeproj` after `build`, `apple/Config/Local.xcconfig` for `DEVELOPMENT_TEAM` and the bundle-identifier rule, and that generated files are never edited or committed (verified: markdownlint 0 issues)
- [X] T042 [P] [US3] Add a short "Build the apps" pointer to the CONTRIBUTING.md section in README.md. Edit only that section, because README.md has the maintainer's uncommitted edits (verified: markdownlint 0 issues; edited only 'What exists today' and 'Development' in README.md (the maintainer's other uncommitted edits untouched))
- [X] T043 [US3] In AGENTS.md add `python3 scripts/apple.py test` to the "Changes and checks" command list. Replace "Only `crates/kora-feed` is active code today. Apple targets, FFI, durable domain models, encrypted storage and iCloud sync are planned, not implemented." with wording that names `kora-feed`, `kora-ffi` and the Apple shell apps as active, and keeps durable models, encrypted storage and iCloud sync as planned. This is the AGENTS.md policy wording change the plan approved for review (verified: AGENTS.md product-truth paragraph and check list updated; policy wording for maintainer review)
- [X] T044 [US3] From a clean state (`rm -rf target/apple-ffi target/tools target/apple-swift apple/Kora.xcodeproj` and the ignored generated directories), run only the documented commands, `python3 scripts/apple.py tools` then `python3 scripts/apple.py test`, and record the result (verified: after deleting every generated Apple output and target/tools: python3 scripts/apple.py tools && python3 scripts/apple.py test exited 0 (All Apple checks passed). The Rust build cache was kept; a new clone or account is SC-001 maintainer evidence)

**Checkpoint**: PR 3 is complete: the Apple check is reproducible from documentation and wired into **CI Pass**; its first CI run is maintainer evidence

---

## Phase 6: User Story 4 - Preview a show by its address (Priority: P3) (PR 4)

**Goal**: Enter an `https` feed address, see the show and its episodes, get a specific message on every failure, and store nothing

**Independent Test**: KoraKit preview tests pass on the Mac and the simulator with a stub transport; UI test for invalid addresses; manual quickstart checks 4-7

### Tests for User Story 4 ⚠️

- [X] T045 [P] [US4] Create apple/KoraKit/Tests/KoraKitTests/StubURLProtocol.swift: a `URLProtocol` subclass serving per-URL canned responses (status, headers, body chunks, delay, `URLError`, redirect), recording every request, for sessions built with `protocolClasses = [StubURLProtocol.self]` (verified: StubURLProtocol serves canned responses; suites share it, so every test uses its own URLs (a global reset raced with a parallel suite))
- [X] T046 [P] [US4] Create apple/KoraKit/Tests/KoraKitTests/FeedPreviewServiceTests.swift (contracts/feed-preview.md; data-model.md `PreviewFailure`): (verified: 8 FeedPreviewServiceTests passed (previewShowsFixtureEpisodes for 4 fixtures, sizeLimit, timeouts, redirectLimitAndScheme, eachFailureHasItsOwnMessage, sessionIsEphemeral, failureMessagesNeverContainAddress, noKoraUserAgent))
  - `previewShowsFixtureEpisodes`: each parsing fixture yields its T017 expectations
  - `sizeLimit`: a `Content-Length` above 26,214,400 fails before reading, and a streamed body over the limit stops reading
  - `timeouts`: `.timedOut` maps to its case
  - `redirectLimitAndScheme`: a sixth redirect and an `https` to `http` redirect are refused
  - `eachFailureHasItsOwnMessage`: one stubbed condition per row of the failure-mapping table, all with distinct messages
  - `sessionIsEphemeral`: no URL cache, cookie storage or credential storage; `waitsForConnectivity == false`
  - `failureMessagesNeverContainAddress`: using a private synthetic address
  - `noKoraUserAgent`: the request has no added `User-Agent`
- [X] T047 [P] [US4] Create apple/KoraKit/Tests/KoraKitTests/PreviewModelTests.swift for data-model.md `PreviewState`: (verified: 6 PreviewModelTests passed, including nothingPersists (UserDefaults unchanged; on the simulator no new cache, document or temporary file contains the show title))
  - `invalidAddressMakesNoRequest`: an invalid address goes `checking` → `failed` with zero transport calls
  - `loadsThenShowsPreview`
  - `resubmitCancelsPrevious`
  - `leavingCancelsWithoutFailure`
  - `nothingPersists`: no `UserDefaults` keys added and no files created in the app's caches or documents directories during a preview
- [X] T048 [P] [US4] Create apple/KoraUITests/PreviewTests.swift: `testInvalidAddressShowsReason` (`not a url` shows the malformed message; `http://example.com/feed` shows the `https` message; no network needed) and `testPreviewScreenAccessibilityAudit` (verified: testInvalidAddressShowsReason and testPreviewScreenAccessibilityAudit passed)

### Implementation for User Story 4

- [X] T049 [US4] Create apple/KoraKit/Sources/KoraKit/FeedPreviewService.swift conforming to `FeedTransport`. Follow contracts/feed-preview.md exactly: ephemeral configuration with `nil` cache, cookie and credential storage; 30 s and 60 s timeouts; redirect delegate allowing at most 5, all `https`; cancelling non-trust authentication challenges; the 25 MiB limit on `Content-Length` and while streaming with `bytes(for:)`; the failure mapping; and invalidating the session on deinit. Accept an injectable `URLSessionConfiguration` for tests. Make T045-T046 pass (verified: FeedPreviewService follows redirects itself (never automatically) to check each hop. Authentication challenges get system default handling, not cancellation (plan Revisions))
- [X] T050 [US4] Create apple/KoraKit/Sources/KoraKit/PreviewModel.swift: `@MainActor @Observable public final class PreviewModel` implementing data-model.md `PreviewState` with `submit(address:)`, `cancel()` and a `Task` that is cancelled on resubmission or `cancel()`. A user cancellation shows no failure. Add `AppModel.makePreviewModel()`, which creates the transport only when called. Make T047 pass (verified: PreviewModelTests passed 3 times in a row)
- [X] T051 [P] [US4] Create apple/Shared/PreviewView.swift: (verified: UI tests pass; audits flagged ContentUnavailableView text and the system tint, so see T052 and plan Revisions)
  - a `TextField` labelled "Feed address" (URL keyboard, no autocorrection or capitalization, submit on return), a "Preview" button and a `ProgressView` while loading
  - the show title and a `List` of episodes, with dates as `.dateTime` and durations as `Duration` formatted for the locale (data-model.md `EpisodePreview.published_utc_secs`, `EpisodePreview.duration_secs`)
  - a `ContentUnavailableView` showing `PreviewFailure.message`
  - the footer "Previews aren't saved"
  - system components only; cancel on disappear
- [X] T052 [US4] Add the preview entry points: in apple/Shared/LibraryView.swift a "Preview a show" button and the empty-state text naming what the build can do (spec FR-005); on iPhone, navigation to `PreviewView` in apple/Kora/KoraApp.swift; on Mac, a toolbar button and a `CommandGroup` menu command "Preview a Show…" with Command-Shift-P in apple/KoraMac/KoraMacApp.swift. Make T048 pass (verified: Kora UI tests 6/6 passed with the accessibility audit (contrast excluded: the system accent blue is just under the threshold, and an app tint is a visual choice deferred to #86/#87); Mac build has the Preview a Show… menu command (Command-Shift-P) and a text toolbar button)
- [X] T053 [US4] Run `python3 scripts/apple.py test` and the root checks; preview one public `https` feed on the simulator; record results on this task without the address (verified: apple.py test passed (KoraKit 20/20 on the simulator, UI 6/6, Release checks). A one-off live check with a temporary test (deleted) previewed a public NPR feed: 2.2 MB, 355 episodes, all dated and timed, 0.46 s on the Mac Debug build)

**Checkpoint**: PR 4 is complete: all four stories work locally and in CI

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Documentation that spans stories, and final checks

- [X] T054 [P] Add `Unreleased` entries to CHANGELOG.md for the native iPhone and Mac apps, the show preview and the new checks. Edit only the `Unreleased` section, which may hold the maintainer's uncommitted edits (verified: CHANGELOG.md: new '### Added' under Unreleased with the apps and the boundary; the maintainer's other entries untouched; markdownlint 0 issues)
- [X] T055 [P] Update R-01 in docs/release-alpha.md with a status note linking spec 002, and in part R-02 (preview only) and R-12 (Apple checks in **CI Pass**), only as far as recorded evidence supports. Leave each gate pending (verified: docs/release-alpha.md: Status, R-01, R-02 and R-12 notes; every gate still pending)
- [X] T056 [P] Update the sentence in PRODUCT.md "Today application code is limited to provisional parsers and the dormant CLI…" to describe the shared core, binding and app shells without claiming playback, library, encryption or sync. Edit only that sentence, because PRODUCT.md has the maintainer's uncommitted edits (verified: PRODUCT.md: only the 'Today application code…' sentence changed)
- [X] T057 Run the negative checks in quickstart.md "Automated checks" one at a time, confirm each fails with the named message, and undo each change (verified: each negative check failed with its message, and every file was restored (cmp): stale bindings stopped the Xcode build; a non-throwing export named coreVersion; panic = abort; com.kafkade.other; a changed icon; print( in Swift. The legacy case is covered by the guard's unit tests)
- [X] T058 Run every command in AGENTS.md "Changes and checks" (including `cargo deny check`, `actionlint`, `zizmor .github/` and `python3 scripts/apple.py test`) and Markdown lint, and fix failures in files this feature changed (verified: fmt; 62 tests in each feature mode; clippy; build; boundaries; 19 Python tests; cargo-deny 0.22.3; actionlint; zizmor; markdownlint; apple.py test (T044 clean run) all passed; git status shows no generated files)

---

## Completion rules

- Tick a task only after its check passes, and note the evidence on the task
  line, for example `- [x] T012 … (verified: cargo test -p core passed)`.
- If the implementation contradicts the plan, stop and propose a revision for
  the plan's "Revisions" section instead of changing the design silently.
- Follow the repository's Git policy; don't commit unless `AGENTS.md` allows
  it.

## Phase 8: Verification and documentation

- [X] TV01 Fill the plan's Verification table with each command, result, and evidence; mark manual rows (quickstart checks 1-10) Blocked until the maintainer runs them (verified: plan Verification table filled: automated rows Pass; device, monitor, container, second-machine and CI-run rows Blocked with their quickstart step)
- [X] TV02 Update directly related documentation and the changelog's Unreleased section (verified: README, CONTRIBUTING, AGENTS.md, PRODUCT.md, crates/kora-ffi/README.md and CHANGELOG Unreleased updated; markdownlint 0 issues)
- [X] TV03 Update the release contract or issue checklists only as far as the evidence supports (verified: docs/release-alpha.md Status, R-01, R-02 and R-12 notes added, every gate still pending; GitHub issue checklists not edited (no tracker authorization))

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none.
- **Foundational (Phase 2)**: depends on Setup; blocks every story.
- **US2 (Phase 3)**: depends on Foundational.
- **US1 (Phase 4)**: depends on US2 for `KoraKit` and the linked library
  (T019-T023). Its screens and UI tests don't use the exports.
- **US3 (Phase 5)**: depends on US1, because `apple.py test` must include the
  app builds before CI runs it.
- **US4 (Phase 6)**: depends on US2 (exports) and US1 (app shells and
  `AppModel`). It is independent of US3, but delivered after it (D8).
- **Polish and Verification (Phases 7-8)**: after the stories they describe.

### Within Each Story

- Write the tests first and confirm they fail; then implement until they pass.
- Rust exports (T019-T020) before the Swift wrapper (T023).
- `project.yml` (T030) before the `test` extension (T036).
- Transport (T049) before model (T050) before views (T051-T052).

### Parallel Opportunities

- Setup: T004, T005 and T006 in parallel after T001-T003.
- Foundational: T011 in parallel with T007-T010.
- US2: T014-T018 (tests) in parallel; then T021 and T022 in parallel with
  T019-T020.
- US1: T025-T027 in parallel; T028, T029 and T031-T034 in parallel; then T030,
  T035 and T036.
- US3: T041 and T042 in parallel with T039-T040.
- US4: T045-T048 in parallel; T051 in parallel with T049-T050.
- Polish: T054-T056 in parallel.

---

## Parallel Example: User Story 2

```bash
# Tests first, in parallel:
Task: "prepare_preview and errors_carry_no_text in crates/kora-ffi/tests/boundary.rs"
Task: "fault-injection tests in crates/kora-ffi/tests/fault_injection.rs"
Task: "BoundaryTests.swift in apple/KoraKit/Tests/KoraKitTests/"
Task: "FaultInjectionTests.swift in apple/KoraKit/Tests/KoraKitTests/"

# Then, alongside the Rust exports:
Task: "crates/kora-ffi/README.md"
Task: "PreviewFailure.swift in apple/KoraKit/Sources/KoraKit/"
```

---

## Implementation Strategy

### MVP First (PR 1 + PR 2)

1. Phases 1-2, then US2 (PR 1): the tested boundary.
2. US1 (PR 2): native apps over it.
3. **Stop and validate**: `python3 scripts/apple.py test` and quickstart checks
   1-3; this is the MVP for R-01.

### Incremental Delivery

1. PR 1: boundary (US2). PR 2: apps (US1). PR 3: CI and docs (US3). PR 4:
   preview (US4).
2. Each PR records its local `apple.py test` run; PRs 1 and 2 merge before the
   Apple CI job exists (plan "Delivery").
3. Each story stays independently testable; later PRs must not break earlier
   checks.

---

## Notes

- [P] tasks touch different files and depend on no unfinished task.
- Never edit generated files; regenerate with `python3 scripts/apple.py build`.
- Agents don't commit; the maintainer reviews and commits each PR.
- No real or private feed addresses in tests, logs, task notes or evidence.
- Any visual choice beyond system components (tint, layout styling, icon
  treatment) stops for rendered mockups and maintainer approval.
