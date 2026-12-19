# Feature Specification: Native Apple foundation

**Feature Branch**: None. Spec Kit's Git extension is not installed; the maintainer
chooses any branch.

**Created**: 2026-12-16

**Status**: Accepted

**Input**: User description: "Next: issue #76 (R-01), native iPhone and Mac apps
over a tested, panic-safe Swift/Rust boundary. It needs a Spec Kit feature
(Swift/Rust boundary, open decisions: binding technology, bundle IDs, OS
versions, signing ownership, Apple CI jobs that feed CI Pass)."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Open kora on my iPhone and my Mac (Priority: P1)

A listener installs a development build of kora on an iPhone and on a Mac and
opens it. Each is a native app for its platform, named **kora** with the
approved icon. It opens straight to an honest empty library that says what this
build can do and that nothing is saved yet. There is no account, sign-in,
tracking or notification prompt, and it works with no network connection.

**Why this priority**: Every later alpha journey (library, playback, downloads,
sync) needs native apps to live in. R-01 is the first alpha gate and the
prerequisite for #78, #79, #80, #86 and #88.

**Independent Test**: Build and launch each app on an iPhone simulator, a
physical iPhone and a Mac with networking disabled; confirm the name, icon,
empty state and absence of prompts, and observe no network traffic.

**Acceptance Scenarios**:

1. **Given** a fresh install on an iPhone, **When** the listener opens kora,
   **Then** it shows the lowercase name **kora**, the approved icon (light,
   dark and tinted) and an empty library that states nothing is saved yet.
2. **Given** a fresh install on a Mac, **When** the listener opens kora,
   **Then** it opens a resizable Mac window with standard menu-bar commands, and
   every control on the screen can be reached and used with the keyboard.
3. **Given** a device with networking disabled, **When** kora launches, **Then**
   it reaches the same usable screen and makes no network request.
4. **Given** a first launch, **When** kora opens, **Then** it asks for no
   account, sign-in, tracking, notification or iCloud permission.
5. **Given** VoiceOver, the largest Dynamic Type size, dark mode or reduced
   motion, **When** the listener uses the screens in this feature, **Then** each
   control has a meaningful label, text is not truncated into meaninglessness,
   and no status depends on colour alone.

---

### User Story 2 - Shared podcast rules work safely inside the apps (Priority: P1)

The rules kora already has (checking a feed address, reading a feed, reading
and writing OPML, matching refreshed episodes) run inside both apps from the one
shared implementation. Whatever the shared code receives, the app gets either a
result or a specific error it can show. A fault inside the shared code becomes
an error report, never a crash, and the app keeps working afterwards.

**Why this priority**: This is the "tested, panic-safe boundary" R-01 requires,
and every later feature crosses it. Getting the error and fault contract right
now avoids redesigning each feature's error handling later.

**Independent Test**: Run the boundary test suites on iPhone simulator and Mac.
They call each exposed operation with valid fixtures, invalid input and a
deliberately faulting test-only operation, then confirm the next call still
succeeds.

**Acceptance Scenarios**:

1. **Given** a sanitized fixture feed, **When** an app asks the shared code to
   read it, **Then** the app receives the same show and episode data as the
   shared code's own tests expect for that fixture.
2. **Given** malformed, truncated or non-feed input, **When** an app asks the
   shared code to read it, **Then** the app receives a specific error and no
   partial result.
3. **Given** a test-only operation that faults inside the shared code, **When**
   an app calls it, **Then** the app receives an error, does not terminate, and
   a following normal call succeeds.
4. **Given** an error caused by a private feed address, **When** it reaches the
   app, **Then** neither its message nor its details contain the address or its
   credential.
5. **Given** a change to the shared code's exposed operations, **When** the
   generated app-side interface has not been regenerated, **Then** a required
   check fails and names the stale interface.

---

### User Story 3 - Build, test and gate both apps reproducibly (Priority: P2)

A contributor with a supported Mac follows the documented commands in a clean
checkout and builds and tests the shared code, the boundary, the iPhone app and
the Mac app, with no undocumented steps and no signing account. Pull requests
and pushes to `main` run the same Apple checks, and **CI Pass** fails whenever
one of them fails.

**Why this priority**: Without reproducible commands and required checks, R-01
and R-12 evidence cannot be trusted and regressions reach `main` unnoticed. It
follows Stories 1 and 2 because there must be something to build first.

**Independent Test**: In a fresh clone on a supported Mac, run only the
documented commands and record results. Review the CI configuration to confirm
every Apple job feeds **CI Pass**, then have the maintainer push a deliberately
failing change on a throwaway branch and confirm **CI Pass** fails.

**Acceptance Scenarios**:

1. **Given** a clean clone on a Mac with the documented Xcode and tools,
   **When** the contributor runs the documented commands, **Then** both apps
   build and every test passes, with no signing team or credentials needed.
2. **Given** a Mac missing a documented prerequisite, **When** the contributor
   runs the commands, **Then** they stop with a message that names the missing
   prerequisite.
3. **Given** a pull request, **When** CI runs, **Then** it builds and tests the
   iPhone app on a simulator and the Mac app, and **CI Pass** requires those
   jobs to succeed.
4. **Given** a change that pulls the dormant desktop player or its dependencies
   into the apps' shared code, **When** the boundary guard runs, **Then** it
   fails.
5. **Given** a developer signing with a different Apple team, **When** they
   build for a physical device, **Then** the build uses a distinct development
   identifier and never the permanent kora identifier.

---

### User Story 4 - Preview a show by its address (Priority: P3)

The listener types or pastes a podcast feed address. kora checks it, retrieves
the feed and shows the show's title and its episodes (title, date, duration).
If anything goes wrong it says what happened in plain words. The preview is
clearly labelled as not saved: closing the app forgets it.

**Why this priority**: It proves the boundary with a real, useful journey: the
app retrieves bytes and the shared code reads them (ADR-007's "useful tested
vertical slice"). It is the first visible step toward adding a show by address
(R-02), but saving subscriptions needs the library (#78) and encrypted vault
(#82). It depends on Decision D7.

**Independent Test**: Serve sanitized fixture feeds from a local test server,
preview each by address, and compare the displayed show and episode count with
the fixture's expected values. Repeat with each failure condition, relaunch,
and confirm nothing from the preview remains on the device.

**Acceptance Scenarios**:

1. **Given** a valid public feed address, **When** the listener previews it,
   **Then** kora shows the show title and every audio episode with its title,
   publication date and duration where the feed supplies them.
2. **Given** text that is not a usable feed address, **When** the listener
   submits it, **Then** kora explains why before making any network request.
3. **Given** no connection, a timeout, a server error, an oversized response or
   a document that is not a feed, **When** the listener previews it, **Then**
   kora shows a specific message for that case and remains usable.
4. **Given** a private feed address, **When** the preview fails, **Then** the
   message and any diagnostics name the show or the problem, never the address
   or its credential.
5. **Given** a completed preview, **When** the listener quits and reopens kora,
   **Then** the library is empty and no feed content, address or history from
   the preview is stored on the device.

---

### Edge Cases

- The listener launches kora in airplane mode, or on a Mac with no iCloud
  account: launch succeeds with no prompt or error.
- The shared code faults repeatedly in one session: each call returns an error;
  no fault leaves the shared code unusable for the next call.
- A feed is very large or never stops sending: retrieval stops at a documented
  size or time limit and reports it, without exhausting memory.
- A feed redirects to another host or to a non-web scheme: only web redirects
  are followed, up to a limit, and the final address is not displayed if it
  carries a credential.
- A feed uses plain `http`: refused in this feature with a clear message (see
  Assumptions).
- The listener backgrounds or quits the app during a preview: nothing is
  written; reopening shows the empty library.
- Dates and durations use the device's locale and time zone.
- The device's OS is older than the supported minimum: the app cannot be
  installed, and the documentation states the minimum.
- Generated boundary code is edited by hand or out of date: a check fails.
- A contributor without Rust's Apple targets or the pinned Xcode runs the
  documented command: it fails early and names what to install.

## Requirements *(mandatory)*

### Functional Requirements

#### Native apps (Story 1)

- **FR-001**: kora MUST provide a native iPhone app that builds and runs on the
  iPhone simulator and on a physical iPhone at the minimum OS chosen in D3.
- **FR-002**: kora MUST provide a native Mac app that follows Mac conventions
  (resizable windows, menu-bar commands, full keyboard operation) at the
  minimum macOS chosen in D3.
- **FR-003**: Both apps MUST display the name **kora** in lowercase and use the
  approved icon sources generated by the brand build, never hand-edited
  copies.
- **FR-004**: Launching either app MUST NOT make network requests or ask for an
  account, sign-in, tracking, notification or iCloud permission, and MUST work
  without a network connection.
- **FR-005**: The empty state MUST state truthfully what the build can do and
  that nothing is saved yet. It MUST NOT present library, playback, download or
  sync features as available.
- **FR-006**: The screens in this feature MUST work with VoiceOver, Dynamic
  Type, light and dark mode, reduced motion and Mac keyboard navigation. The
  full journey audit remains with #86.

#### Shared boundary (Story 2)

- **FR-007**: The apps MUST use the shared core for every podcast rule it
  already implements (address checking, feed reading, OPML, reconciliation)
  and MUST NOT reimplement those rules natively.
- **FR-008**: Every operation exposed across the boundary MUST return either a
  result or a typed error that the app can map to a message.
- **FR-009**: A fault inside the shared code during any exposed operation MUST
  reach the app as an error, MUST NOT terminate the app, and MUST NOT prevent
  later calls from succeeding. Tests on both platforms MUST demonstrate this
  with a fault-injection operation that is absent from release builds.
- **FR-010**: Errors crossing the boundary MUST NOT contain private feed
  addresses, credentials, feed content or other secret-bearing text.
- **FR-011**: The app-side interface MUST be generated from the shared core's
  declarations, not maintained by hand. A required check MUST fail when it is
  stale.
- **FR-012**: The code linked into the apps MUST NOT include the dormant
  desktop player or its dependencies. The active-boundary guard MUST approve
  any new boundary package and its dependencies explicitly and MUST keep
  failing when legacy code enters the graph.

#### Build, identity and checks (Story 3)

- **FR-013**: The bundle identifiers, minimum OS versions, signing ownership
  and target layout MUST be recorded in an ADR before any distribution work
  (#88).
- **FR-014**: Builds signed by a team other than the maintainer's MUST use a
  distinct development identifier and MUST NOT sign with the permanent kora
  identifier.
- **FR-015**: The repository and CI MUST NOT contain signing certificates,
  provisioning profiles, team-specific secrets or credentials. CI builds MUST
  NOT require signing.
- **FR-016**: Documented local commands MUST build and test the shared core,
  the boundary, the iPhone app and the Mac app from a clean checkout, with
  pinned and listed prerequisites, and MUST fail early with a clear message
  when one is missing.
- **FR-017**: CI MUST build and test both apps on every pull request and push
  to `main`, and **CI Pass** MUST fail when any required Apple job fails, is
  cancelled or is skipped.
- **FR-018**: The existing root checks (format, tests, clippy, build, boundary
  guard and its tests, Markdown lint) MUST keep passing, and the core MUST stay
  buildable without Apple tools.

#### Show preview by address (Story 4, subject to D7)

- **FR-019**: The listener MUST be able to enter a feed address; the shared
  core MUST check it before any request and explain a rejection.
- **FR-020**: The app MUST retrieve the feed using the platform's networking
  with documented size, time and redirect limits, and MUST show the show title
  and episode list read by the shared core.
- **FR-021**: Each failure category (no connection, timeout, server error,
  oversized, not a feed, malformed) MUST produce its own message, and the app
  MUST remain usable.
- **FR-022**: The preview MUST NOT store anything on the device: no
  subscription, feed content, response cache, address history or log entry.
  The screen MUST say that previews are not saved.
- **FR-023**: The apps MUST NOT log feed addresses, show or episode titles,
  response bodies or secret-bearing errors.

### Key Entities

- **Boundary operation**: A shared-core capability the apps can call. It has
  inputs, a result and a set of typed errors; it never returns secrets in
  errors.
- **Boundary error**: A category the app can present (invalid address, not a
  feed, malformed, too large, internal fault) plus safe context such as an
  entry position or show title. It never carries addresses or raw content.
- **Show preview**: Transient source metadata for one feed (show title and
  episodes with title, date and duration). It has no kora identity, because
  identities are allocated only when the library stores a show (ADR-009), and
  it is discarded when the app closes.
- **App identity record**: The decided bundle identifiers, development
  override, minimum OS versions, signing owner and target layout, recorded in
  an ADR.
- **Required Apple check**: A CI job that builds or tests an app and feeds
  **CI Pass**.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a fresh clone on a supported Mac, the documented commands build
  and test both apps with zero undocumented steps and zero signing setup,
  confirmed by the maintainer on a second machine or clean user account.
- **SC-002**: With networking disabled, both apps reach the empty library on
  launch with zero network requests and zero permission prompts, confirmed with
  a network monitor on a physical iPhone and a Mac.
- **SC-003**: Every exposed boundary operation has at least one success test and
  one error test, and the fault-injection test passes on iPhone simulator and
  Mac in every CI run.
- **SC-004**: After a forced fault, the next boundary call succeeds in 100% of
  test runs; zero test runs end in an app crash.
- **SC-005**: For each sanitized fixture feed, the preview shows the expected
  show title and exact episode count, and each listed failure category shows its
  own message.
- **SC-006**: After previews and a relaunch, an inspection of the app's data
  container finds zero feed content, addresses or preview history.
- **SC-007**: A deliberately failing Apple job on a throwaway branch turns
  **CI Pass** red, and the boundary guard's tests show it rejects a legacy
  package in the app graph.
- **SC-008**: Launch time and preview time on the maintainer's iPhone and Mac
  are measured and recorded as the first N-02 baseline. No budget is set or
  claimed in this feature.

## Assumptions

- Only iPhone and Mac are targeted. iPad, Apple Watch, CarPlay, Apple TV and
  Vision Pro are not alpha targets; an iPhone app running on iPad is not tested.
- The maintainer has, or will obtain, an Apple Developer Program membership
  before device distribution or iCloud work. This feature needs only simulator,
  unsigned macOS and locally signed development builds.
- Physical-device evidence comes from the maintainer's own iPhone and Mac. CI
  covers the simulator and macOS; GitHub-hosted macOS runners with a pinned
  Xcode are available.
- Plain-`http` feeds are refused in the preview with a clear message. Whether
  and how to allow them is decided with feed refresh and downloads (#78, #80),
  where its privacy cost can be weighed.
- The interface is English-only for alpha; text is written so it can be
  localized later.
- The approved app icon sources are those generated by `brand/build.py`. Icon
  changes in progress belong to the brand work (R-11, #87), not this feature.
- Prerequisite #75 (dormant boundaries) is satisfied in the code; any remaining
  tracker clean-up there does not block this feature.

## Traceability *(mandatory)*

- **Release requirements**: R-01 (native foundation, panic-safe boundary, OS
  versions and bundle IDs). R-12, in part: real Apple build/test jobs and local
  commands feeding **CI Pass**; signing, entitlements and distribution stay with
  #88. R-02, in part: previewing by address only; adding a subscription stays
  pending on #78 and #82. R-11, in part: integrating the generated icon sources.
  N-01 (no network at launch, no telemetry), N-04 (no secrets in errors or
  logs), N-05 (active graph and **CI Pass**).
- **Issue**: #76 (prerequisite #75)
- **Related ADRs**: [ADR-006](../../docs/adr/006-apple-first-podcast-pivot.md),
  [ADR-007](../../docs/adr/007-shared-core-and-dormant-cli.md),
  [ADR-008](../../docs/adr/008-encrypted-vault-and-icloud.md),
  [ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md). A new
  ADR records D1-D6 when planning accepts them (FR-013).

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-16 at commit `0c79801`.

| Surface | Current behavior | Source |
| --- | --- | --- |
| Apple apps | None. The repository has no Apple project, Swift sources or app targets. | Repository tree; `git ls-files` finds no `.swift` or Xcode project files |
| Rust workspace | One member, `crates/kora-feed`; `legacy/cli` is excluded. | [Cargo.toml](../../Cargo.toml) |
| Shared core API | Pure functions over supplied bytes: `FeedAddress::parse`, `parse_feed_bytes`, `import_opml`, `preview_export`/`export_opml`, `reconcile`. Errors are typed enums. No production `unwrap`, `expect` or `panic!` was found, but third-party parsers are not proven panic-free. | [kora-feed src](../../crates/kora-feed/src/); `grep` over `src/` |
| Feed retrieval | None in active code. `kora-feed` has no HTTP dependency by design. | [kora-feed Cargo.toml](../../crates/kora-feed/Cargo.toml); AGENTS.md |
| Boundary guard | Allows exactly one active package (`kora-feed`) with four direct dependencies and rejects any executable target. A binding package, or a binding generator shipped as a binary, needs an explicit policy change. | [check-boundaries.py](../../scripts/check-boundaries.py) lines 13-17, 38-51 |
| CI | `validate` runs Rust checks on Ubuntu and macOS runners; `boundaries` and `docs` follow. **CI Pass** needs those three. No Xcode build, simulator or app test exists. | [ci.yml](../../.github/workflows/ci.yml) |
| Identity and signing | No bundle identifier, deployment target, team or signing configuration is recorded. | [release-alpha.md](../../docs/release-alpha.md) "Status and evidence" |
| App icon | Generated light, dark and tinted 1024 px sources exist. | [brand/assets/app-icon](../../brand/assets/app-icon/) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: None. No database, file, cache or
  preference is written; network responses are kept in memory only. The bundle
  identifier is effectively permanent: future Keychain items, iCloud
  containers and the encrypted vault will be tied to it, so D2 is decided
  before any persisted data exists.
- **Encryption, keys, and secrets**: No keys or Keychain use in this feature,
  and nothing is persisted, so there is no plaintext fallback to guard against.
  Private feed addresses are treated as credentials: never logged, displayed in
  errors or stored. No signing material in the repository or CI.
- **Interruption and recovery**: Quitting or suspending during a preview loses
  only the transient preview. Shared-core operations hold no state between
  calls, so a fault cannot leave corrupted state behind; the next call starts
  fresh.
- **Privacy**: Launch makes no request. A preview contacts only the host the
  listener entered and any web redirects; that host sees the device's IP
  address, the requested feed and timing (N-01). No analytics, crash-reporting
  SDKs or kora services are added. OS crash reports remain under the user's
  Apple settings and must not contain addresses because errors never carry
  them.

## Out of scope

- Subscribing, storing shows or episodes, and allocating identities (#78), and
  encryption at rest or Keychain (#82).
- OPML import and export screens and the full add-by-address journey (#86).
- Playback, Now Playing and audio sessions (#79); downloads (#80).
- iCloud, CloudKit containers and entitlements (#83).
- Distribution signing, TestFlight, App Store metadata and privacy disclosures
  (#88).
- iPad, Watch, CarPlay, Apple TV and Vision Pro.
- Choosing an app UI visual system. The screens here use standard system
  components and type. Any visual choice that arises in planning is presented
  to the maintainer as rendered mockups before it is made.
- Performance budgets: this feature only records the first baseline (N-02).
- Compatibility with the dormant terminal player.

## Decisions

### D1: Binding technology

- **Options**: A: UniFFI, generating Swift bindings from annotations in a
  dedicated binding crate (used by kafkade's rook); B: swift-bridge; C: a
  hand-written C interface with generated headers and hand-written Swift
  wrappers.
- **Recommendation**: A. It is widely used, generates the Swift side from one
  declaration, turns Rust errors into Swift errors and catches panics at the
  boundary. Its panic catching only helps when the Swift side can receive an
  error, so the plan must make every exposed operation fallible, keep the
  shared library unwinding on panic (not aborting), and prove both with the
  FR-009 tests. B is less widely used; C puts memory and panic safety in hand
  code, which is what R-01 asks us to avoid.
- **Status**: Accepted 2026-12-16: option A (maintainer)

### D2: Bundle identifiers

- **Options**: A: `com.kafkade.kora` for both the iPhone and Mac apps, child
  identifiers for tests and future extensions (`com.kafkade.kora.<name>`), and a
  documented non-`com.kafkade` development override for other signing teams;
  B: separate identifiers per platform (`com.kafkade.kora` and
  `com.kafkade.kora.mac`); C: defer and use a temporary identifier.
- **Recommendation**: A. It follows the `com.kafkade.<app>` convention, lets one
  App Store record and one iCloud container serve both devices, and keeps the
  identifier that future Keychain and vault data will depend on stable from
  day one. C forces a data migration later.
- **Status**: Accepted 2026-12-16: option A (maintainer)

### D3: Minimum OS versions

- **Options**: A: iOS 17 and macOS 14 (matching rook); B: iOS 18 and macOS 15;
  C: only the current major releases.
- **Recommendation**: A. It gives SwiftUI's current data-flow model on both
  platforms, matches the family, and covers older devices a listener might use
  for podcasts. Raising a minimum later is easy; lowering one is not. The plan
  confirms no needed playback, background or CloudKit API requires more, and
  device evidence comes from the maintainer's current devices plus the minimum
  version on the simulator.
- **Status**: Accepted 2026-12-16: option A (maintainer)

### D4: Signing ownership

- **Options**: A: the maintainer's Apple Developer team owns all signing. The
  repository records no team identifier; local builds use automatic signing; CI
  builds unsigned. B: CI signs with stored certificates.
- **Recommendation**: A. It keeps credentials out of the repository and CI and
  matches R-12's maintainer-controlled distribution. Signed CI builds can be
  reconsidered in #88 with an explicit credentials review.
- **Status**: Accepted 2026-12-16: option A (maintainer)

### D5: App target layout

- **Options**: A: separate iPhone and Mac app targets sharing a local Swift
  package for app logic and the generated bindings, with the Xcode project
  generated from a checked-in text specification (pinned generator, as rook
  does); B: the same targets with a checked-in Xcode project; C: one
  multiplatform SwiftUI target; D: an iPad-style app on the Mac.
- **Recommendation**: A. Separate targets give each platform its own
  conventions and settings, the package keeps shared Swift code testable on its
  own, and a text project specification keeps reviews readable. B avoids a tool
  but produces hard-to-review project-file diffs; C mixes platform settings in
  one target; D gives a less native Mac app.
- **Status**: Accepted 2026-12-16: option A (maintainer)

### D6: Apple CI jobs

- **Options**: A: one macOS job on a pinned Xcode that builds the shared library
  for Apple targets, checks the generated bindings are current, and builds and
  tests the iPhone simulator and Mac apps; it runs on every pull request and
  push to `main` and feeds **CI Pass**. B: separate iPhone and Mac jobs in
  parallel. C: run Apple jobs only when Apple or shared-core paths change.
- **Recommendation**: A. It is the simplest correct gate, reuses one Rust build,
  and avoids skipped required checks. B costs more runner time for little gain
  at this size; C adds path-classification logic that must not let a skipped
  job pass, worth revisiting only if macOS minutes become a problem.
- **Status**: Accepted 2026-12-16: option A (maintainer)

### D7: How to prove the boundary in the apps

- **Options**: A: the show preview by address (Story 4): the app retrieves the
  feed, the shared core reads it, nothing is saved; B: read a bundled sanitized
  fixture feed only, with no network; C: the shell only, with boundary tests but
  no visible use.
- **Recommendation**: A. It is a useful vertical slice (ADR-007), exercises the
  real division of work (Swift retrieves, Rust reads) and the error contract on
  real failures, and starts R-02's add-by-address journey without persisting
  anything. B proves less; C risks building a boundary no screen uses. If A
  feels too large, B keeps Stories 1-3 intact.
- **Status**: Accepted 2026-12-16: option A (maintainer)

### D8: Delivery slices

- **Options**: A: one spec, delivered as one PR per story in order: boundary
  package and its tests with the guard update (Story 2), app shells and local
  commands (Story 1), Apple CI (Story 3), preview (Story 4); B: one PR for
  Stories 1-3 and one for Story 4.
- **Recommendation**: A. Each PR stays reviewable and independently testable,
  and the boundary contract lands before any screen depends on it.
- **Status**: Accepted 2026-12-16: option A (maintainer)

## Approval

<!--
  Only the maintainer approves. Add a row only when the maintainer states the
  approval in the session, then update **Status** at the top
  (Draft → Accepted → Implemented). Accepting a spec doesn't authorize
  planning or implementation.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-16 | Spec | Accepted by the maintainer, with D1-D8 decided as option A. Planning not yet authorized. |
