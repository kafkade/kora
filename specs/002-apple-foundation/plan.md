# Implementation Plan: Native Apple foundation

**Branch**: None. Spec Kit's Git extension is not installed; the maintainer
chooses any branch. | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `specs/002-apple-foundation/spec.md`
(accepted 2026-12-16, decisions D1-D8 as option A)

## Summary

Add native iPhone and Mac apps over a tested, panic-safe boundary to the shared
Rust core:

- **Boundary**: a new crate, `kora-ffi`, exports two stateless, always-fallible
  operations through UniFFI: check an address for preview, and read feed bytes
  into a preview. Swift bindings are generated on every build. A Debug-only
  fault-injection sentinel proves that a Rust panic reaches Swift as an error
  and that the next call still works. A check proves the sentinel is absent from
  Release apps.
- **Apps**: a local Swift package, `KoraKit`, wraps the bindings, maps every
  error to a safe message category, and owns the preview transport. The iPhone
  and Mac app targets (XcodeGen, Swift 6, iOS 17 and macOS 14, arm64) show an
  honest empty library, made only of system components, and a preview screen.
  The preview retrieves `https` feeds through an ephemeral session with size,
  time and redirect limits, and stores nothing.
- **Checks**: one command, `python3 scripts/apple.py test`, builds and checks
  everything locally and in a new **Apple apps** CI job that feeds **CI Pass**.
- **Policy changes for approval**: the boundary guard and `deny.toml` approve
  the new crate, its one binding-generator binary and UniFFI's MPL-2.0
  licences.

Delivery is one PR per story: Story 2, then 1, 3 and 4 (D8).

## Technical Context

**Language/Version**: Rust 1.100.1 (pinned, edition 2024); Swift 6 language
mode with complete concurrency checking; Xcode 26.6 in CI, Xcode 26.0 or later
locally (the maintainer uses 27.3); Python 3.11+ for scripts

**Primary Dependencies**: `uniffi` 0.33.0 (new, in `kora-ffi` only; `cli`
feature only for the bindgen binary). Apple system frameworks: SwiftUI,
Foundation (`URLSession`). XcodeGen 2.49.1 as a checksum-pinned build tool.
No Swift package dependencies.

**Storage**: N/A. Nothing is persisted (spec FR-022); the preview session is
ephemeral.

**Testing**: `cargo test` (existing commands, plus `kora-ffi` unit tests);
Swift Testing for `KoraKit` on the Mac host and the iOS simulator; XCUITest
for the iPhone app; Python `unittest` for `scripts/apple.py` and the guard;
manual device checks in [quickstart.md](quickstart.md)

**Target Platform**: iPhone on iOS 17.0+ and Mac on macOS 14.0+, Apple Silicon
(arm64) only; builds need an Apple Silicon Mac. The Rust core still builds on
Linux.

**Project Type**: Native mobile and desktop apps over a shared Rust library

**Performance Goals**: No budgets (N-02 sets them from this slice). SC-008
records launch and preview times as the first baseline. The preview holds at
most 25 MiB of feed bytes.

**Constraints**:

- No network at launch, no persistence, and no logging of addresses, titles
  or bodies.
- `https` only, with no App Transport Security exceptions.
- No signing material in the repository or CI.
- The legacy CLI stays out of the graph.
- Generated code is never edited by hand.

**Scale/Scope**: 1 new crate (2 exports), 1 Swift package, 2 app targets plus
UI tests, 3 or 4 screens of system components, 1 script, 1 CI job, 4 PRs

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Check | Pre-research | Post-design |
| --- | --- | --- | --- |
| I. AGENTS.md governs: Non-negotiable boundaries | Rust owns rules (address checks, feed reading); Swift owns UI and transport. `kora-feed` stays pure and unchanged. No HTTP in the Rust graph. Legacy not imported. No account, telemetry or private-data logs; private addresses treated as credentials. No crypto or storage. | Pass | Pass: retrieval is in Swift ([R6](research.md#r6-retrieving-a-feed-for-the-preview-fr-019-to-fr-023)), errors carry no text ([R7](research.md#r7-keeping-addresses-and-content-out-of-errors-and-logs-fr-010-fr-023)), and the guard keeps legacy out |
| I. AGENTS.md governs: Changes and checks | Typed boundary, table-driven tests, documented checks; "Add real Apple checks when targets exist; include every required job in **CI Pass**" | Pass | Pass: `apple.py test` and the **Apple apps** job feed **CI Pass** ([contract](contracts/apple-build.md)) |
| I. AGENTS.md governs: Git and remote policy | Read-only Git; no commits, branches or PRs | Pass | Pass: `setup-plan.sh` printed a branch name and created none |
| II. Product truth and scope | Traces R-01, and in part R-02, R-11 and R-12, plus N-01, N-04 and N-05. iPad, Watch and CarPlay are excluded. No visual system is chosen. | Pass | Pass: system components only; brand tint and the Icon Composer bundle deferred to #86/#87 with mockups ([R8](research.md#r8-native-shell-without-a-visual-system-choice-fr-002-fr-005-fr-006), [R9](research.md#r9-app-icon-fr-003)) |
| III. Approval gates | Spec accepted 2026-12-16; plan and ADR-010 accepted 2026-12-16 (Approval table); tasks and implementation separately | Pass | Pass |
| IV. Evidence over claims | Every FR and SC has a named check below. Device, network-monitor, minimum-OS and failing-CI checks are manual evidence, marked Blocked until run. | Pass | Pass |
| V. Git and tracker boundaries | No issue, milestone or label edits | Pass | Pass |
| VI. Specs are not releases | `Unreleased` changelog entries only; no version bump | Pass | Pass |

**Policy changes that approving this plan approves** (none is a principle
violation, so Complexity Tracking is empty):

1. `scripts/check-boundaries.py`:
   - A second active package, `kora-ffi`, with direct dependencies `kora-feed`
     and `uniffi`.
   - One binary, `uniffi-bindgen`, only when its required features are
     `["bindgen"]`.
   - A new rule rejecting `panic = "abort"`.
2. `deny.toml`: `MPL-2.0` for the nine `uniffi*` crates and
   `Apache-2.0 WITH LLVM-exception` for `target-lexicon`
   ([R10](research.md#r10-dependency-and-licence-policy)).
3. Plan decision P1: arm64 only; no Intel Mac support
   ([R2](research.md#r2-rust-libraries-for-apple-platforms)).
4. AGENTS.md wording: "Only `crates/kora-feed` is active code today" and the
   "Apple targets, FFI… are planned" sentence change when the code lands. This
   is a policy-text edit the maintainer approves at review, as in spec 001.

## Project Structure

### Documentation (this feature)

```text
specs/002-apple-foundation/
├── spec.md
├── plan.md              # this file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── kora-ffi.md      # Rust ↔ Swift interface
│   ├── feed-preview.md  # preview retrieval transport
│   └── apple-build.md   # scripts/apple.py and the CI job
├── checklists/requirements.md
└── tasks.md             # /speckit-tasks, not created here
docs/adr/010-apple-app-foundation.md   # Proposed with this plan
```

### Source Code (repository root)

```text
Cargo.toml                         # members += crates/kora-ffi
deny.toml                          # + UniFFI licence exceptions
.gitignore                         # + generated Apple outputs, Local.xcconfig
crates/kora-ffi/
├── Cargo.toml                     # staticlib+cdylib+lib; features bindgen, fault-injection; publish = false
├── README.md                      # what is exported and why
└── src/
    ├── lib.rs                     # setup_scaffolding, KoraError, records, 2 exports, panic hook
    └── bin/uniffi-bindgen.rs      # required-features = ["bindgen"]
apple/
├── project.yml                    # XcodeGen: Kora, KoraMac, KoraUITests
├── Config/Kora.xcconfig           # KORA_BUNDLE_ID, #include? "Local.xcconfig"
├── KoraKit/
│   ├── Package.swift              # iOS 17, macOS 14; KoraFFI system library + KoraKit
│   ├── Sources/KoraFFI/           # generated header + module map (ignored)
│   ├── Sources/KoraKit/
│   │   ├── Generated/             # generated kora_ffi.swift (ignored)
│   │   ├── KoraBoundary.swift     # wrapper, error mapping, FeedRequest redaction
│   │   ├── PreviewFailure.swift   # categories and messages
│   │   ├── FeedPreviewService.swift   # URLSession transport and limits
│   │   └── PreviewModel.swift     # PreviewState machine
│   └── Tests/KoraKitTests/        # boundary, fault, redaction, transport, launch tests; Fixtures/ (ignored)
├── Shared/
│   ├── Assets.xcassets/AppIcon.appiconset/   # synced from brand/
│   ├── LibraryView.swift          # empty state
│   └── PreviewView.swift
├── Kora/KoraApp.swift             # iOS app entry
├── KoraMac/KoraMacApp.swift       # macOS app entry, window and menu commands; entitlements
└── KoraUITests/                   # launch, empty state, accessibility, invalid address
scripts/apple.py                   # tools | icons | build | test
scripts/test_apple.py
scripts/check-boundaries.py        # policy changes above
scripts/test_boundaries.py
.github/workflows/ci.yml           # + apple job; ci-pass needs it
```

**Structure Decision**: One new Rust crate keeps UniFFI out of `kora-feed`,
which stays a pure parser (ADR-007). On the Apple side, the package holds
everything testable without an app. The thin app targets hold only entry
points, windows and menus, and the shared views are compiled into both. This
is D5 as accepted.

### Delivery (D8: one PR per story, in this order)

1. **PR 1 (Story 2, P1)**: `kora-ffi`, guard and `deny.toml` changes, `KoraKit`
   with its tests on the Mac and the simulator, and the `build` and `test`
   commands for the package.
2. **PR 2 (Story 1, P1)**: `project.yml`, both apps, the empty state, icons, UI
   tests and Release checks. `test` grows to the full sequence.
3. **PR 3 (Story 3, P2)**: the **Apple apps** CI job and **CI Pass**,
   prerequisite messages, and the README, CONTRIBUTING and AGENTS.md command
   updates.
4. **PR 4 (Story 4, P3)**: the preview service, model, screen and their tests.

PRs 1 and 2 land Apple code before CI checks it; each records a local
`apple.py test` run as evidence. If the maintainer prefers, the CI job can move
into PR 1 as a revision.

## Complexity Tracking

No violations. The policy changes above are explicit approvals, not
exceptions to a principle.

## Architecture decisions

- [ADR-010](../../docs/adr/010-apple-app-foundation.md) (Accepted 2026-12-16): UniFFI
  bindings with an always-fallible, stateless, panic-unwinding boundary;
  `com.kafkade.kora` for both apps; iOS 17 and macOS 14, arm64 only;
  maintainer-owned local signing with unsigned CI; XcodeGen-generated project
  with a shared Swift package; one Apple CI job feeding **CI Pass**.
- Transport limits, error categories and the stamp mechanism are recorded in
  [research](research.md) and the contracts. They don't need an ADR, because
  they are local to replaceable components.

## Data, security, and recovery design *(mandatory)*

- **Migrations and compatibility**: No persisted data, so no migration.
  ADR-010 fixes the bundle identifier before any Keychain, iCloud or vault data
  exists. `kora-feed`'s public API is unchanged; `kora-ffi` is new. Generated
  bindings are regenerated, never migrated.
- **Failure and interruption handling**:
  - Exports are stateless and return complete values or typed errors.
  - A panic unwinds into a Swift error, with nothing to repair afterwards
    (tested).
  - A stale library or bindings fail the build with instructions, not at
    runtime.
  - The preview is cancelled on resubmission or on leaving the screen; quitting
    loses only memory.
  - Missing build prerequisites stop the build with the missing item named.
- **Security boundaries**:
  - **Across the language boundary**: only the entered address and its
    canonical form (`PreviewRequest.url`) cross as secrets. Swift wraps the
    canonical form at once in a redacting `FeedRequest`. Feed bytes go in; the
    title and episode title, date and duration come out. Errors carry no
    strings, and panic messages are suppressed in Rust and discarded in Swift.
  - **Network**: only `https`, with default trust evaluation. No cookies,
    cache or credential storage, and no authentication prompts. Bounded size,
    time and redirects. Only the entered host and its redirects are contacted.
  - **Sources**: no logging APIs in Swift sources (checked). The Mac app is
    sandboxed with outgoing connections only. No signing material in the
    repository or CI. Fixtures are the existing synthetic `kora-feed` ones.
- **Unchanged guarantees**:
  - `kora-feed` stays pure and its allowlist is unchanged.
  - Legacy stays out of the graph.
  - No publishing workflow and no `tags:` key.
  - Existing job names and **CI Pass** keep their names; **Apple apps** is
    added to **CI Pass**.
  - No telemetry or account.
  - The root Rust checks still run on Linux.

## Verification *(mandatory)*

Test names are planned; `/speckit-tasks` fixes them. Results and Evidence are
filled in during implementation. "Manual" rows follow
[quickstart.md](quickstart.md) and stay Blocked until the maintainer runs them.

| Criterion | Command or procedure | Result | Evidence |
| --- | --- | --- | --- |
| FR-001 | `python3 scripts/apple.py test` (simulator tests, unsigned generic iOS Release build, `vtool` minimum 17.0); manual: physical iPhone run; iOS 17 run (quickstart 8) | Pass (automated); device rows Blocked | `apple.py test`: KoraKit 20/20 and UI 6/6 on the 'kora tests' simulator (iOS 27.0, Xcode 27.3); unsigned generic-iOS Release build; `otool` minos 17.0. Blocked: physical iPhone run and iOS 17 runtime (quickstart 8), maintainer |
| FR-002 | `python3 scripts/apple.py test` (unsigned macOS Release build, `vtool` minimum 14.0); manual: Mac window, menu command, keyboard (quickstart 3, 8) | Pass (automated); manual rows Blocked | Unsigned macOS Release build; minos 14.0; Debug Mac app launched and quit cleanly with sandbox and network-client entitlements. Blocked: keyboard, menu command and VoiceOver walkthrough (quickstart 3), maintainer |
| FR-003 | `python3 scripts/apple.py icons --check`; Release check `CFBundleDisplayName == kora`; manual: Home Screen and Dock appearance (quickstart 2) | Pass (automated); appearance Blocked | `icons --check` passed; Release check display name `kora` on both apps; `actool` built `AppIcon.icns`. Blocked: Home Screen and Dock appearance (quickstart 2) |
| FR-004 | KoraKit test `launchMakesNoRequests`; UI test `testLaunchShowsEmptyLibraryWithoutAlerts`; manual network monitor (quickstart 1) | Pass (automated); monitor Blocked | `launchMakesNoRequests` and `testLaunchShowsEmptyLibraryWithoutAlerts` passed. Blocked: network monitor capture (quickstart 1) |
| FR-005 | UI test `testEmptyStateSaysNothingIsSaved` (text present; no library, playback or sync controls) | Pass | `testEmptyStateSaysNothingIsSaved` passed |
| FR-006 | UI test `testAccessibilityLabels` and `XCUIApplication.performAccessibilityAudit()` on the empty and preview screens; manual: VoiceOver, largest text, dark mode, Reduce Motion, Mac keyboard (quickstart 3) | Pass except contrast; manual Blocked | `testAccessibilityLabels`, `testAccessibilityAudit` and `testPreviewScreenAccessibilityAudit` passed for every audit type except contrast. The system accent is under the threshold, and the tint is deferred to #86/#87 (Revisions). Blocked: VoiceOver, largest text and Mac keyboard walkthrough (quickstart 3) |
| FR-007 | Review: Swift sources use no XML parser and no address or credential logic; `apple.py` source check (no `XMLParser`, `URLComponents` credential checks) | Pass | Swift sources contain no XML parsing or address rules; `KoraBoundary` calls `preparePreview` and `readFeedPreview` |
| FR-008 | `cargo test -p kora-ffi --locked`; `apple.py build` generated-Swift check (every export `throws`); KoraKit tests `boundaryErrorsMapToCategories` | Pass | `cargo test -p kora-ffi` 5 passed in each build; `apple.py build` rejected a non-throwing export (`coreVersion`) in T057; `boundaryErrorsMapToCategories` passed |
| FR-009 | KoraKit test `panicBecomesInternalFaultAndNextCallSucceeds` on the Mac and the simulator; Release sentinel-absence check with its Debug positive control; guard test `rejects_panic_abort` | Pass | `panicBecomesInternalFaultAndNextCallSucceeds` passed on the Mac and the simulator; `sentinel_panics_and_the_next_call_succeeds` passed; Release check: sentinel absent from both apps and present in the Debug library; `test_panic_abort_is_rejected` passed |
| FR-010 | `cargo test -p kora-ffi --locked errors_carry_no_text`; KoraKit test `feedRequestRedactsAddress` (`description`, `debugDescription`, `String(reflecting:)`, `dump`) and `failureMessagesNeverContainAddress` | Pass | `errors_carry_no_text`, `feedRequestRedactsAddress` and `failureMessagesNeverContainAddress` passed |
| FR-011 | `apple.py build` regenerates bindings; stamp check in the Xcode phase and in `test`; `scripts/test_apple.py` stamp tests; quickstart negative check | Pass | Bindings regenerate on every build; stamp tests passed; the Xcode build stopped with 'Rust bindings are stale' after a Rust edit (T057) |
| FR-012 | `python3 scripts/check-boundaries.py`; `python3 -m unittest discover -s scripts` (new cases: `kora-ffi` allowlist, bindgen binary rule, legacy path rejected) | Pass | `check-boundaries.py` passed; `test_invalid_ffi_packages_are_rejected` includes the legacy package |
| FR-013 | ADR-010 accepted before #88 work | Pass | ADR-010 accepted 2026-12-16 |
| FR-014 | `scripts/test_apple.py` bundle-identifier table; quickstart negative check | Pass | `BundleIdentifierTests` passed; `KORA_BUNDLE_ID=com.kafkade.other` was refused (T057) |
| FR-015 | Review of the tracked project spec and xcconfig (empty `DEVELOPMENT_TEAM`, no profiles); CI builds use `CODE_SIGNING_ALLOWED=NO`; `git ls-files` shows no `.mobileprovision`, `.p12` or `.cer` | Pass | `DEVELOPMENT_TEAM` is empty in the tracked xcconfig; CI and Release builds use `CODE_SIGNING_ALLOWED=NO`; no signing material is tracked |
| FR-016 | `python3 scripts/apple.py tools && python3 scripts/apple.py test` in a clean clone; prerequisite messages (`scripts/test_apple.py`) | Pass (local); second machine Blocked | Clean-state `apple.py tools && apple.py test` exited 0 (T044); `PrerequisiteTests` passed. Blocked: second machine or account (SC-001) |
| FR-017 | CI run shows **Apple apps** in **CI Pass** `needs`; actionlint and zizmor pass; manual failing-branch check (quickstart 9) | Pending CI run | **Apple apps** job added to `ci-pass` needs; actionlint and zizmor pass. Blocked until the maintainer pushes: first CI run and failing-branch check (quickstart 9) |
| FR-018 | All commands in AGENTS.md "Changes and checks" on macOS and in CI's Linux jobs | Pass | All AGENTS.md checks passed on macOS (T058); Linux jobs pending the first CI run |
| FR-019 | `cargo test -p kora-ffi --locked prepare_preview` (contract table); KoraKit test `invalidAddressMakesNoRequest`; UI test `testInvalidAddressShowsReason` | Pass | `prepare_preview_follows_the_contract_table`, `invalidAddressMakesNoRequest` and `testInvalidAddressShowsReason` passed |
| FR-020 | KoraKit tests `previewShowsFixtureEpisodes`, `sizeLimit`, `timeouts`, `redirectLimitAndScheme` (stub transport) | Pass | `previewShowsFixtureEpisodes` (4 fixtures), `sizeLimit`, `timeouts` and `redirectLimitAndScheme` passed; a live public feed (2.2 MB, 355 episodes) previewed in 0.46 s (T053) |
| FR-021 | KoraKit test `eachFailureHasItsOwnMessage` (one stubbed condition per category in the transport contract) | Pass | `eachFailureHasItsOwnMessage` passed |
| FR-022 | KoraKit test `sessionIsEphemeral` (no cache, cookies or credentials); manual container inspection (quickstart 5, 6) | Pass (automated); inspection Blocked | `sessionIsEphemeral` and `nothingPersists` passed. Blocked: container inspection on device and Mac (quickstart 5, 6) |
| FR-023 | `apple.py` Swift source check (no `print`, `NSLog`, `os_log`, `Logger`); guard (no logging crate in the Rust graph) | Pass | The Swift source check found nothing and caught an injected `print(` (T057); there is no logging crate in the Rust graph (guard) |
| SC-001 | Manual: quickstart 10 on a second account or Mac | Blocked | Maintainer: quickstart 10 |
| SC-002 | Manual: quickstart 1 on iPhone and Mac | Blocked | Maintainer: quickstart 1 |
| SC-003 | `apple.py test` output: each export has a success and an error test; the fault test passes on the Mac and the simulator; CI history | Pass (local); CI history pending | Every export has success and error tests (Rust and Swift); the fault test passes on the Mac and the simulator |
| SC-004 | Same as FR-009, repeated in every CI run | Pass (local) | Three fault and recovery rounds pass on both platforms; CI repeats every run |
| SC-005 | KoraKit test `previewShowsFixtureEpisodes` over every `crates/kora-feed/tests/fixtures/feeds` fixture that parses, comparing title and episode count with the Rust expectations; FR-021 test | Pass | `fixtureParity` (7 fixtures) and `previewShowsFixtureEpisodes` match the Rust expectations |
| SC-006 | Manual: quickstart 5 | Blocked | Maintainer: quickstart 5 |
| SC-007 | Manual: quickstart 9; guard test for the legacy path | Partly Pass; CI Blocked | Guard legacy test passed. Blocked: failing-branch CI check (quickstart 9) |
| SC-008 | Manual: quickstart 7 (record numbers only) | Blocked | Maintainer: quickstart 7 |
| Repository checks | All commands in AGENTS.md "Changes and checks", plus `python3 scripts/apple.py test` on macOS | Pass | fmt; both test runs (62 passed each); clippy; build; boundaries; 19 Python tests; cargo-deny 0.22.3; actionlint; zizmor; markdownlint 0 issues; `apple.py test` (T044, T053) |

## Revisions

<!-- Append approved changes to the plan here instead of rewriting it. -->

### 2026-12-16: `stamp --check` command

Approved by the maintainer after task generation. The build contract now lists
`python3 scripts/apple.py stamp --check`, the command the Xcode "Check Rust
bindings" phase and `test` use to detect stale bindings (FR-011; tasks T010
and T030). No requirement or ADR changes.

### 2026-12-16: implementation details

Found during implementation. None changes a requirement or ADR-010; the
contracts were updated to match.

- **Generated names**: `crates/kora-ffi/uniffi.toml` names the Swift module
  `KoraKit` and the C module `KoraFFI`, so the generated files are
  `KoraKit.swift`, `KoraFFI.h` and `module.modulemap`.
- **Python version**: `scripts/apple.py` runs on the macOS system Python 3.9,
  because the Xcode "Check Rust bindings" phase calls `/usr/bin/python3`.
- **Script sandboxing**: Xcode has no per-phase setting, so
  `ENABLE_USER_SCRIPT_SANDBOXING` is off for each app target rather than for
  one phase (T030). The only script phase is the bindings check.
- **Product names**: both app targets have `PRODUCT_NAME = kora`, so menus, the
  Dock and the bundles read "kora"; the Swift module names are `Kora` and
  `KoraMac`.
- **Mac icon**: `actool` ignores a `platform: macos` single-size entry, so the
  Mac icon uses the traditional `512x512@2x` slot with the 1024 px master.
- **Library minimum OS**: Rust's prebuilt standard library objects declare
  macOS 11.0. The Release check therefore requires kora's own minimum and
  nothing newer, instead of an exact match. Older objects link safely.
- **Preview transport**: the session never follows redirects; `fetch` follows
  each one so it can check every hop. Authentication challenges get the
  system's default handling instead of being cancelled, so credentials embedded
  in a private feed's address still work, still with no credential storage or
  prompt ([contract](contracts/feed-preview.md)).
- **Accessibility audit**: `performAccessibilityAudit` flagged the system
  accent blue as "contrast nearly passed" for both buttons. Passing needs an
  app tint, a visual choice deferred to #86/#87 with mockups, so the UI tests
  audit every type except contrast. A comment says to restore `.all` once a tint
  is approved.
- **Empty state layout**: `ContentUnavailableView` limited Dynamic Type, so the
  empty state is a scrolling `VStack` of system text and a
  `.borderedProminent` button. The prominent style gives a full-size tap
  target, which the audit required.
- **Mac toolbar**: the preview toolbar button is text-only, to avoid choosing a
  symbol.
- **Simulator**: tests create and reuse a dedicated `kora tests` simulator on the
  newest iOS runtime, so they cannot disturb other projects' runs on shared
  devices.
- **Licences**: `deny.toml` also sets `allow-wildcard-paths`, because the
  workspace's path dependency counts as a wildcard.

## Approval

<!--
  Only the maintainer approves. Implementation needs its own explicit
  authorization, recorded as a separate row.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-16 | Plan | Accepted by the maintainer, including the listed policy changes: the `kora-ffi` guard rules, the UniFFI licence exceptions, arm64 only (P1) and the AGENTS.md wording change at review. ADR-010 stays Proposed until the maintainer accepts it explicitly. Tasks and implementation not yet authorized. |
| 2026-12-16 | ADR | ADR-010 accepted by the maintainer. |
| 2026-12-16 | Implement | Authorized by the maintainer (`/speckit-implement`). |
