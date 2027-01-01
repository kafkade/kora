# Feature Specification: Adopt kafkade-core v0.4.0

**Feature Branch**: `008-kafkade-core-v0-4`

**Created**: 2026-12-31

**Status**: Accepted

**Input**: User description: "start work on adopting kafkade-core v0.4.0", as a new
spec that moves kora to the release and proposes retiring the workarounds it
answers, each as a decision for the maintainer.

## User Scenarios & Testing *(mandatory)*

kora keeps its library encrypted on the device through kafkade-core's shared
store, Keychain and file-protection code, at v0.3.0
([spec 006](../006-encrypted-library-storage/spec.md),
[ADR-018](../../docs/adr/018-encrypted-library-store.md)). Adopting it, kora found
23 cases the shared code didn't cover and built its own way round each
([pilot report](../006-encrypted-library-storage/pilot-report.md), P1–P23).
kafkade-core v0.4.0, released 2026-12-31, answers several of them, and breaks
apps in four ways: store errors carry a SQLite failure category, Keychain stores
must say whether an item exists and list an app's items, `FaceID.none` is
renamed, and folder inspection reports an unreadable folder explicitly.

This feature moves kora to v0.4.0 with the library's behaviour unchanged, then
retires the workarounds v0.4.0 makes unnecessary where the maintainer chooses
to (D1–D4). The listener should notice nothing, except where a decision changes
what they see. The release changes no byte of the vault format: version 0, and
kora's data version 1, stay as they are.

### User Story 1 - The library opens and saves exactly as before (Priority: P1)

A listener updates kora. Their library opens as it did, with every show, episode,
Up Next entry and played state, and every change still saves completely or not
at all. Every refusal still names the same cause and offers the same actions,
and still changes nothing in the library or its key item, except spec 006
FR-008's one rollback case. Taking the library's lease may create its empty file
(D1), as the vault format allows.

**Why this priority**: The update must never cost the listener their library or
change what a refusal says. Every other story builds on it.

**Independent Test**: With a library made by the current build (v0.3.0), install
the v0.4.0 build, open it, and compare every show, episode, Up Next entry and
played state; run spec 006's refusal and repair cases and compare each message,
category and file, byte for byte.

**Acceptance Scenarios**:

1. **Given** a library saved by the v0.3.0 build, **When** the v0.4.0 build
   opens it, **Then** it opens with no notice, and holds the same shows,
   episodes, Up Next entries, played state and positions.
2. **Given** each refusal case in spec 006's refusal table, **When** the v0.4.0
   build meets it, **Then** it shows the same refusal, with the same actions,
   and leaves the library's files and key item as they were, adding at most
   the empty lease file (spec 006 FR-008's rollback case excepted, as now).
3. **Given** another kora process holds the library, **When** kora tries to
   open it, **Then** it reports "busy" as now, never a damaged or failed
   library.
4. **Given** the disk is full or the library is read-only, **When** kora saves,
   **Then** the listener sees the same "can't write" category as now.

---

### User Story 2 - A library behind an unfinished write is decided in one step (Priority: P2)

A listener's kora stopped while saving, and the library was then copied from a
newer kora or another app. When kora next opens, it rolls back the unfinished
write, finds the library isn't one it can use, and refuses it, saying the
rollback happened, as spec 006 FR-008 requires today. With v0.4.0 kora decides
from what the rollback restored, in the same open, instead of opening, closing
and inspecting the library again (D2).

**Why this priority**: The listener sees the same outcome, but kora stops
touching the library a second time while deciding, which narrows the window in
which anything else can change it. It retires part of pilot entry P9.

**Independent Test**: Make a library needing rollback that is newer than kora,
from another set, and kora's own; open each and compare the outcome and the
files with today's.

**Acceptance Scenarios**:

1. **Given** a kora library behind a matching unfinished write, **When** kora
   opens it, **Then** the write is rolled back and the library opens with the
   repaired-write notice, as now.
2. **Given** a newer or foreign library behind an unfinished write with a
   matching key check, **When** kora opens it, **Then** it is rolled back and
   refused with the rollback message, and opened only once while deciding.
3. **Given** the key check doesn't match, **When** kora opens it, **Then**
   nothing is rolled back and the library is refused unchanged, as now.

---

### User Story 3 - Two copies of kora never write one library at once (Priority: P2)

A listener on a Mac opens kora twice, or a test tool opens the library while
kora has it. Today kora's own lock file keeps a second kora out. With the shared
lease (D1), kora also holds the vault format's lease on the library itself, so
any kafkade tool that follows the format waits for it too.

**Why this priority**: kafkade-core now names the lease as how apps share a
library across processes. Holding it keeps kora safe beside future shared tools
(backups, sync), and retires pilot entries P11 and P20 where it applies.

**Independent Test**: Hold the library from a second process, through kora's lock
and through the lease separately; kora reports "busy" within its wait each time
and changes nothing.

**Acceptance Scenarios**:

1. **Given** another process holds the library's lease, **When** kora opens it,
   **Then** kora waits up to its limit, then reports "busy" and changes nothing.
2. **Given** kora stopped while holding the lease, **When** it opens again,
   **Then** the lease is free; nothing needs cleaning up.
3. **Given** a library folder holding the lease's file, **When** kora decides
   at launch, **Then** the file counts as the store's, never as a sign that a
   library exists or as an unknown file.

---

### User Story 4 - The app switcher never shows the library, even behind a dialog (Priority: P3)

On iPhone, the app switcher shows kora's name instead of the library while kora
isn't in use. Today kora covers the screen and its sheets, but no cover can sit
above a dialog, so kora closes the "Remove [show]?" confirmation when it stops
being active. With kafkade-core's shared cover (D4), one cover sits above every
sheet and dialog, so the confirmation can stay open.

**Why this priority**: The privacy result is the same; the gain is that a
confirmation no longer disappears when the listener glances at another app, and
kora stops keeping its own cover code.

**Independent Test**: Open a sheet, then the removal confirmation, and make kora
inactive; the switcher picture shows only kora's name, and on return the
confirmation is still there (if D4 A).

**Acceptance Scenarios**:

1. **Given** the Library, a sheet or the removal confirmation is showing,
   **When** kora becomes inactive, **Then** only kora's name is visible.
2. **Given** kora becomes active again, **When** the listener returns, **Then**
   the screen, sheet or confirmation they left is there.

---

### User Story 5 - The pilot record says what v0.4.0 fixed (Priority: P3)

The maintainer reports kora's pilot to kafkade-core (kafkade-core#25). The pilot
report says, entry by entry, what v0.4.0 fixed, what kora now uses instead of its
own way round, and what is still open, so kafkade-core can plan its next release
from it.

**Why this priority**: It carries the pilot's purpose forward, but changes
nothing the listener uses.

**Independent Test**: Each pilot entry P1–P23 has a v0.4.0 status that matches the
`v0.4.0` tag's source, and each entry kora retires names the change that retired
it.

**Acceptance Scenarios**:

1. **Given** the pilot report, **When** the maintainer reads entry P9, P11 or
   P12, **Then** it says what v0.4.0 changed and what kora did about it.

### Edge Cases

- Going back to a v0.3.0 build after the v0.4.0 build opened a library: the
  format is the same, so it opens, unless D1 A put the lease's file in the
  library's folder. A v0.3.0 build doesn't know that name and refuses the
  folder as unexpected files (spec 006 row A7), changing nothing. Going back
  isn't supported then.
- A SQLite failure in a category v0.4.0 adds later (its category list can grow)
  is reported as a plain failure, never as busy or damaged.
- The lease can't be taken because its file can't be made (read-only folder,
  full disk): kora refuses with the same category it gives today for that
  folder, and changes nothing.
- An interrupted creation can leave the folder holding only the lease's file:
  that is "no library file", and creation continues as spec 006 row A18 says.
- On the iPhone Simulator, folder inspection reports no protection class, as
  now; an unreadable folder is reported as unreadable, never as empty.
- A key item with no library left behind (P3) stays where it is: listing
  items doesn't make kora delete or reuse a key (D3).

## Requirements *(mandatory)*

### Functional Requirements

#### Moving to v0.4.0 (always)

- **FR-001**: kora MUST use kafkade-core v0.4.0 for its shared Rust and Swift
  code, from that tag only, every package at the same version (ADR-016,
  ADR-018).
- **FR-002**: Every library kora v0.3.0 builds can open MUST open in the v0.4.0
  build with the same content. Neither the vault format version nor kora's
  data version changes, so the v0.3.0 build can still read what the v0.4.0
  build saves, unless D1 A's lease file is in the folder (see Edge Cases).
- **FR-003**: Every storage failure MUST reach the listener in the same
  category as today: busy, can't write (full disk or read-only), damaged, or
  failed, with the same message and actions. A failure category kora doesn't
  know MUST be "failed". No error, log or diagnostic MAY hold SQL text, a path
  beyond what spec 006 allows, or key material.
- **FR-004**: Every Keychain store kora defines, including its test and probe
  stores, MUST answer whether an item exists and list an app's items as the
  shared interface requires, without prompting and without reading key bytes.
- **FR-005**: kora's library key item MUST keep its settings: this device only,
  readable after first unlock, no Face ID, never synced (spec 006 Keychain
  item). Only the setting's name changes.
- **FR-006**: An unreadable library folder MUST be reported as unreadable, from
  the shared inspection's own result, never inferred from an empty report
  (retires P12's inference). A readable folder keeps today's rules: on iPhone
  every entry has the required protection class, and on both every entry is
  excluded from backups.
- **FR-007**: Every spec 006 refusal, repair and interruption check, and every
  spec 004 and 006 automated test, MUST pass on v0.4.0 before anything else in
  this spec changes behaviour.

#### Retiring workarounds (per decision)

- **FR-008**: If D1 is A: while it has a library, kora MUST also hold the vault
  format's lease on that library: exclusive while inspecting, creating,
  repairing or removing it, and shared while it is open, each taking waiting at
  most as long as kora's lock does (5 seconds). kora's own lock stays, because it is taken before
  kora knows which library it has (spec 006 contracts/launch.md "The lock").
  The lease's file MUST count as the store's in every folder check, and be
  excluded from backups and protected like the library's other files. Taking
  the lease may create its empty file and nothing else: that file is the only
  thing a refusal may add, and it never changes the library's files or key
  item.
- **FR-009**: If D2 is A: a library needing an unfinished write rolled back MUST
  be decided from what the rollback restored, in the same open, without
  opening or inspecting it a second time. Every outcome stays as spec 006
  FR-008 states it, including its one exception: the refusal after a rollback
  changes the library, and says so.
- **FR-010**: If D3 is A: kora MUST NOT list Keychain items at launch, or delete
  or reuse a key because a list found it; listing exists only so its stores
  conform. Finding orphaned key items stays with erasing (#85).
- **FR-011**: If D4 is A: on iPhone, kora MUST cover every scene with the shared
  cover, above every sheet and dialog, while the scene isn't active, showing
  only kora's name, and MUST stop closing the removal confirmation when it
  becomes inactive. VoiceOver MUST reach only the cover while it shows.
  Nothing changes on the Mac.
- **FR-012**: kora's tests of its launch decision (spec 006 table B) MAY add
  cases built from the shared store's test support (P18); its tests over real
  libraries MUST stay.

#### Record

- **FR-013**: The pilot report MUST give each entry P1–P23 a v0.4.0 status
  checked against the `v0.4.0` tag's source, and say for each entry this spec
  retires what replaced it. New cases found while adopting v0.4.0 MUST be added
  as new entries (spec 006 FR-018).
- **FR-014**: Documents that state kora's current kafkade-core version MUST say
  v0.4.0. Statements of what an earlier version did stay as history.

### Key Entities

- **Lease**: the vault format's hold on one library's path, shared or
  exclusive, across processes on one device; an empty file beside the library,
  released when the process ends. Holds nothing secret.
- **Storage failure category**: busy, can't write, damaged or failed: what the
  listener is told. Read from the shared store's SQLite failure code, so each
  category is today's.
- **Pilot entry**: a case kafkade-core didn't cover, what kora did instead, and
  its status in each release.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: A library saved by the v0.3.0 build, with at least 20 shows, 1,000
  episodes, an Up Next of 10 and some played episodes, opens in the v0.4.0
  build with every item identical (and, if D1 is B, back in the v0.3.0 build
  after the v0.4.0 build saved to it).
- **SC-002**: Every row of spec 006's refusal table, run on v0.4.0, gives the
  same refusal, the same key items, and the same files byte for byte as on
  v0.3.0, apart from at most one empty `library.db.lease`; spec 006 FR-008's
  rollback row excepted, whose restored header and schema match.
- **SC-003**: Every spec 004 and spec 006 automated check, including
  `python3 scripts/apple.py test` with its stopped-write sequence and storage
  scans, passes on v0.4.0.
- **SC-004**: With the library held by another process 100 times, kora reports
  "busy" every time and never a damaged or failed library (if D1 A, through
  the lease as well as kora's lock).
- **SC-005**: On iPhone, with each of the Library, a sheet and the removal
  confirmation showing, the app switcher picture shows only kora's name in
  every case (if D4 A, with the confirmation still open on return).
- **SC-006**: Every pilot entry P1–P23 has a v0.4.0 status, and each status
  checked against the tag's source agrees with it.

## Assumptions

- kafkade-core v0.4.0 is released by tag (`v0.4.0`, 2026-12-31) and changes no
  vault format byte; SQLCipher stays at least 4.21.0; its minimum Rust (1.91),
  iOS (17) and macOS (14) are within kora's.
- kora uses SQLite's statement cache through its own SQLite dependency, so
  v0.4.0 turning off the shared store's default SQLite features changes nothing
  kora relies on; the plan confirms it.
- No kora library holds real listeners' data yet, so FR-002's compatibility
  is proven on the maintainer's test libraries and fixtures.
- Spec 006's pending device checks and pilot report stay on v0.3.0, its pilot
  baseline (D5).
- Swift and Rust move together: one build never mixes v0.3.0 and v0.4.0.

## Traceability *(mandatory)*

- **Release requirements**: [R-07](../../docs/release-alpha.md#r-07) (encrypted
  local working state); R-01 for the Apple build. No gate changes status here.
- **Issue**: None yet; continues #82 (the encrypted vault, kafkade-core pilot)
  and reports to kafkade/kafkade-core#25 (the pilot gate).
- **Related ADRs**: [ADR-016](../../docs/adr/016-shared-vault-format.md),
  [ADR-018](../../docs/adr/018-encrypted-library-store.md)

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Versions | kafkade-crypt, kafkade-store and kafkade-testkit at tag `v0.3.0`; the Swift package at exactly `0.3.0` | `Cargo.toml`, `apple/KoraKit/Package.swift`, `Package.resolved` |
| Store errors | kora reads SQLite's extended code from the runner's errors: busy or locked is "busy", full or read-only is "can't write" | `crates/kora-store/src/lib.rs`, `store.rs` |
| Rollback | A library needing rollback is opened with repair, closed, inspected again, then accepted or refused with `rolled_back` set | `crates/kora-store/src/store.rs`; spec 006 FR-008; P9 |
| Cross-process | kora's own lock file, `library.lock` in kora's folder, an exclusive lock taken before reading anything, held while the process has the library, five-second wait | `apple/KoraKit/Sources/KoraKit/LibraryLock.swift`; spec 006 contracts/launch.md; P11 |
| Keychain | kora's stores (`SystemKeychain`, the probe's `FileKeychain`, the tests' `LoggingKeychain`) save, read and delete; the key item uses `FaceID.none` | `LibraryItems.swift`, `KoraKitProbe/main.swift`, `VaultSupport.swift` |
| Folder protection | An empty or rootless inspection counts as unreadable | `apple/KoraKit/Sources/KoraKit/FolderProtection.swift`; P12 |
| Cover | kora's own cover over the root view and each sheet; the removal confirmation closes when kora becomes inactive | `apple/Shared/KoraSheet.swift`, `LibraryView.swift`, `apple/KoraUITests/CoverTests.swift` |
| Pilot | 23 entries, statuses against v0.3.0 | `specs/006-encrypted-library-storage/pilot-report.md` |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: Unchanged: v0.4.0 changes no vault format
  byte, and kora's schema and data version stay. If D1 is A, a new empty file,
  the lease, sits beside the library; it holds nothing, and a v0.3.0 build
  refuses the folder as unexpected files, so going back to it isn't supported.
- **Encryption, keys, and secrets**: Unchanged: the same key, key item and
  settings (FR-005); no plaintext fallback; a missing key is still refused,
  never replaced. Listing Keychain items reads names only, and kora doesn't
  use it at launch (D3).
- **Interruption and recovery**: Unchanged outcomes: an unfinished write is
  rolled back with a matching key check, and FR-008's exception stays. A lease
  ends with its process, so a stop leaves nothing to clean up.
- **Privacy**: Errors carry categories and SQLite codes only, never SQL text;
  nothing new is logged, sent or exported.

## Out of scope

- Sync, backups and erasing (#83–#85), including what to do with orphaned key
  items.
- Using `KeyHeader::verify`, password settings or recovery codes: kora has no
  password or Face ID unlock yet.
- Replacing kora's own lock, which covers launch before a library is known.
- Spec 006's open Revision 6, its device evidence and its posting of the pilot
  report, which stay on v0.3.0.
- Any vault format or schema change.

## Decisions

### D1: Hold the shared lease (P11, P20)

- **Options**: A: hold the vault format's lease on the library inside kora's
  own lock (exclusive while inspecting, creating, repairing or removing; shared
  while open); a new empty file beside the library. B: keep only kora's lock;
  the lease goes unused.
- **Trade-off**: with A, a v0.3.0 build refuses a folder holding the lease's
  file as unexpected files (spec 006 row A7), so going back to it isn't
  supported; no listener has a library yet, only the maintainer's test
  devices.
- **Recommendation**: A. kafkade-core now says apps share a library by holding
  the lease, so a future shared backup or sync tool will wait for kora. kora's
  lock must stay either way, since it guards launch before the library is
  known.
- **Status**: A, chosen by the maintainer on 2026-12-31

### D2: Decide after a rollback in the same open (P9)

- **Options**: A: classify from what the rollback restored, in the same open
  (`Opened::header`); the outcome and FR-008's exception are unchanged. B: keep
  opening, closing and inspecting again.
- **Recommendation**: A. Same listener outcome, one fewer pass over the library,
  and the shared code's intended path. It doesn't remove FR-008's exception:
  v0.4.0 still rolls back before it can classify.
- **Status**: A, chosen by the maintainer on 2026-12-31

### D3: Listing Keychain items (P3)

- **Options**: A: implement `exists` and `list` in kora's stores only, and use
  neither at launch; orphaned key items stay with #85. B: also list items at
  launch and report orphaned key items in Get help, deleting nothing.
- **Recommendation**: A. Launch already reads the one key item it needs, and
  telling a listener about a key they can't use, before erasing exists, adds a
  message with no action.
- **Status**: A, chosen by the maintainer on 2026-12-31

### D4: The shared cover (spec 006 FR-015)

- **Options**: A: use kafkade-core's cover window on iPhone, one above every
  sheet and dialog, and stop closing the removal confirmation; kora keeps only
  the picture it shows. B: keep kora's own cover, and keep closing the
  confirmation.
- **Recommendation**: A. The same privacy, a confirmation that survives a
  glance at another app, and one less piece of kora-only protection code.
- **Status**: A, chosen by the maintainer on 2026-12-31

### D5: Where spec 006's device evidence runs

- **Options**: A: spec 006's pending device checks finish on v0.3.0, its pilot
  baseline; this spec repeats only what v0.4.0 changes (launch, refusals,
  rollback, busy, cover) on devices. B: hold spec 006's device checks and run
  them all on v0.4.0 once this lands.
- **Recommendation**: A. The pilot reports kora on v0.3.0, and the checks
  already under way stay valid for it; this spec's own checks cover the
  difference.
- **Status**: A, chosen by the maintainer on 2026-12-31

## Revisions

### Revision 1 (accepted 2026-12-31)

From `/speckit-analyze` on 2026-12-31:

1. **C1**: with D1 A, taking the lease creates its empty file
   (vault format: "Taking the lease may create the lease's file and nothing
   else"), so a refusal may now add that one file. The summary, US1
   acceptance 2, FR-008 and SC-002 say so; every other file and the key item
   stay byte for byte.
2. **A1**: FR-008's wait is per taking, at most 5 seconds, as kora's lock.
3. **I1**, **I2**: "spec 006 FR-008" where the rollback exception is meant; the
   failure category is read from SQLite's code.

## Approval

<!--
  Only the maintainer approves. Add a row only when the maintainer states the
  approval in the session, then update **Status** at the top
  (Draft → Accepted → Implemented). Accepting a spec doesn't authorize
  planning or implementation.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-31 | Spec | Accepted by the maintainer, with D1–D5 as option A. Planning requested (`/speckit-plan`); tasks and implementation not yet authorized. |
| 2026-12-31 | Revision 1 | Accepted by the maintainer ("apply all" after `/speckit-analyze`), with implementation authorized (`/speckit-implement`). |
