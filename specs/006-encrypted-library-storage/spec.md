# Feature Specification: Encrypted library storage on kafkade-core

**Feature Branch**: `006-encrypted-library-storage`

**Created**: 2026-12-28

**Status**: Accepted

**Revised**: plan Revision 2 (accepted 2026-12-29) changed the Input line,
FR-001, FR-004, FR-008, FR-016, the Assumptions and Current behavior below, for
kafkade-core v0.3.0; the text before them is in
[plan.md § Revision 2](plan.md#revision-2-proposed-2026-12-29-not-yet-accepted).

**Input**: User description: "#82 — feat(vault): encrypt private on-device library
state and credentials", as kora's Phase 1 pilot of kafkade-core (kafkade-core#26),
adopting its v0.3.0 release.

## User Scenarios & Testing *(mandatory)*

kora's library (spec 004) lives in memory and is forgotten when kora closes. This
feature keeps it on the device, always encrypted, through the shared code in
[kafkade-core](https://github.com/kafkade/kafkade-core) that every kafkade app uses
([ADR-016](../../docs/adr/016-shared-vault-format.md)). It is kora's pilot in
kafkade-core's Phase 1, whose exit is that every app encrypts by default through the
shared code and passes the shared checks.

It covers the local library only. Sync (#83), backups and the recovery code (#84),
and deletion (#85) come later; under ADR-016 no sync key or recovery code exists
until sync is turned on.

Definitions used below:

- **Library**: everything spec 004 keeps: shows, their addresses (including private
  feed addresses, which are credentials), episodes, Up Next, played state and
  positions.
- **Shared checks**: kafkade-core's four Phase 1 checks: C1 nothing readable at
  rest; C2 no key in files or text; C3 an interruption leaves a library that opens,
  needs repair or is refused, never missing or replaced; C4 nothing readable after
  an interruption.

### User Story 1 - The library is still there tomorrow (Priority: P1)

The listener builds a library, closes kora, restarts the phone and opens kora again,
with or without a connection. Everything is as they left it. Nothing tells them it
will be forgotten.

**Why this priority**: Without it kora isn't usable daily, and R-03, R-06 and N-03
can't pass. It is spec 004's Story 7, moved here.

**Independent Test**: On iPhone and Mac, build a library with shows, a private feed,
Up Next, played episodes and positions; close kora, restart the device, reopen with
networking off, and compare every value.

**Acceptance Scenarios**:

1. **Given** a library with shows, a queue, played episodes and positions, **When**
   kora is closed and reopened offline, **Then** all of it is there.
2. **Given** a device that has restarted and been unlocked once, **When** kora opens,
   **Then** the library opens without asking for anything more than the device
   already did (D2).
3. **Given** a removed show, **When** kora reopens and refreshes, **Then** the show
   stays removed.
4. **Given** a build that saves, **When** the listener uses it, **Then** no text says
   that nothing is saved, and kora says the library lives only on this device until
   backups exist.
5. **Given** a first launch, **When** kora opens, **Then** it creates a new, empty,
   encrypted library once, and never again while that library exists.

---

### User Story 2 - An interruption never loses or replaces the library (Priority: P1)

kora can be stopped at any moment: the system ends it, the battery dies, it crashes.
Every change is either complete or absent when kora returns, and earlier data is
intact.

**Why this priority**: An encrypted library that a crash can empty or replace is
worse than none. It is shared check C3.

**Independent Test**: Run each change, an import and a refresh in a child process,
stop it at scripted points and at repeatable moments during writing, reopen, and
compare with the state before or after the change.

**Acceptance Scenarios**:

1. **Given** kora stops during a change, an import or a refresh, **When** it reopens,
   **Then** each change is complete or absent, and earlier data is intact.
2. **Given** a stop left an unfinished write behind, **When** kora reopens and the
   key is confirmed correct, **Then** the write is repaired and the listener is told
   it was; if the key isn't confirmed, nothing is repaired or changed.
3. **Given** a stop during the very first creation of the library, **When** kora
   reopens, **Then** it either opens that library or creates it, and never leaves
   two.

---

### User Story 3 - A library that can't be opened is reported, never replaced (Priority: P1)

Sometimes the library can't be opened: its key is missing or wrong, a file is
damaged, the device hasn't been unlocked since it restarted, or a newer kora made it.
kora says which, and leaves the files and key exactly as they were.

**Why this priority**: "A missing key never means a new library" (ADR-016). Silently
starting over would lose the listener's library and private feed addresses.

**Independent Test**: For each case, prepare a library in that state, open kora, and
compare its folder and key items byte for byte before and after.

**Acceptance Scenarios**:

1. **Given** each case in the vault format's local library table, **When** kora
   opens, **Then** it shows that case's own message and changes no file or key.
2. **Given** a library from a newer kora, **When** an older build opens it, **Then**
   it says so and doesn't open or change it.
3. **Given** a library that can't be opened, **When** the listener reads the message,
   **Then** it says what they can do, as chosen in D3, and never offers to start an
   empty library in its place.

---

### User Story 4 - Nothing readable on the device or in the system's copies (Priority: P1)

Titles, addresses, searches and listening state are never readable outside kora:
not in its files, temporary files, journals, preferences, device backups or the
iPhone app switcher's picture.

**Why this priority**: It is the privacy promise (N-04, PRODUCT.md) and shared checks
C1, C2 and C4.

**Independent Test**: After a scripted session with made-up markers, and after
interrupted ones, scan kora's container and temporary folders for the markers and
the keys; check the library folder's protection and backup exclusion; look at the
app switcher.

**Acceptance Scenarios**:

1. **Given** a scripted session, **When** kora's storage is scanned, **Then** no
   marker or key is found anywhere (C1, C2).
2. **Given** an interrupted session, **When** the leftovers are scanned, **Then** no
   marker is readable (C4).
3. **Given** the library's folder, **When** its settings are read back, **Then** it
   has the chosen protection level and is excluded from device backups.
4. **Given** kora in the iPhone app switcher, **When** the system shows its
   picture, **Then** the picture shows no library content.

---

### Edge Cases

- The device is locked when the system wakes kora in the background: the library
  opens if the device has been unlocked since restart, as the protection level
  allows; otherwise kora reports it and tries again when it can.
- The listener restores a device from an iCloud or computer backup: the library and
  its key aren't in it, so kora starts with a new, empty library and says why. It
  doesn't find an old library's files without a key, because the folder is excluded
  from backups. Restoring the same device from its own encrypted backup can bring
  the key item back without the folder: that is the case below.
- Two copies of kora open the same library on the Mac: one waits or reports "busy";
  neither damages it.
- The device is out of space during a change: the change fails, is absent, and the
  library still opens.
- The key item exists but the library folder doesn't: kora reports a missing library
  and doesn't create a new one over the key.
- A library made by a development build before this feature: no such library can
  exist, because spec 004's builds save nothing.

## Requirements *(mandatory)*

### Functional Requirements

#### Shared code

- **FR-001**: kora MUST keep its library only through kafkade-core's shared storage
  and keys, at the release the plan names (v0.3.0 or later), with the Standard key
  policy (ADR-016). It MUST NOT contain its own encryption, key derivation or key
  storage code, or any unencrypted way to save the library, including in tests.
- **FR-002**: The library MUST implement spec 004's storage boundary and pass its
  conformance suite unchanged, so no rule or screen changes when saving arrives.

#### Keeping the library (Story 1)

- **FR-003**: Every show, episode, matching detail, Up Next entry, played state and
  position MUST be intact after closing, restarting the device and reopening
  offline, on both apps.
- **FR-004**: kora MUST create a library only when none exists and no key item for
  one exists, and never while either exists. One exception, to leave no unused
  secret behind: when a first creation that had already saved a new key item was
  interrupted, kora MAY reuse that key item for the next attempt, only when
  kora's own record on this device says that creation is unfinished for the same
  library, and an inspection made after the failed attempt finds none of the
  library's files (the shared code's leftovers don't count). That key may have
  encrypted only the shared code's unpublished temporary database, which holds no
  library content. Otherwise kora opens or refuses, never creates, and never
  makes a second key beside an existing one.
- **FR-005**: Once this feature ships, spec 004's notice MUST be removed, and kora
  MUST say where the listener first sees their library that it lives only on this
  device until backups (#84) exist.

#### Interruptions (Story 2)

- **FR-006**: Every change MUST be saved completely or not at all, including across
  an abrupt stop, and earlier data MUST stay intact (C3).
- **FR-007**: An unfinished write MUST be repaired only after the key is confirmed
  correct, and the listener MUST be told it happened.

#### Refusals (Story 3)

- **FR-008**: Every case in the vault format's
  [local library](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md#local-library)
  table that must be refused MUST show its own message in plain words and leave the
  library's files and key items exactly as they were. One exception, which the
  shared code can't yet avoid: a library that needs an unfinished write rolled back
  before kora can tell it is newer or not kora's is refused after that
  rollback, which loses no saved data, and its message says
  the rollback happened (reported upstream, FR-018). kora also refuses a library
  whose key check is newer than it knows (row L11), though the format allows
  opening it, and leaves that key check alone: without a key check kora can read,
  it can't confirm the key before writing.
- **FR-009**: kora MUST NEVER create, reset or replace a library because one can't be
  opened, and MUST offer only the actions chosen in D3.
- **FR-010**: A library made by a newer kora MUST be refused by an older one with its
  own message.

#### Nothing readable (Story 4)

- **FR-011**: kora MUST pass the four shared checks, C1 to C4, on creating, opening,
  each kind of change, an import and a refresh, including stops inside them.
- **FR-012**: Private feed addresses MUST be stored only inside the encrypted
  library. No message, log, error or report MAY contain an address, title, search,
  listening state, key or key bytes.
- **FR-013**: The library's folder MUST use the protection level from ADR-014 as
  confirmed by measurement, MUST be excluded from device backups, and both MUST be
  read back and checked at every launch.
- **FR-014**: The library's key items MUST stay on this device and never sync, until
  sync (#83) makes a different choice.
- **FR-015**: The iPhone app switcher's picture MUST NOT show library content. On the
  Mac, the window stays excluded from state restoration (spec 004). This settles the
  library part of #106; other system copies stay with #106.
- **FR-016**: SQLite's temporary storage MUST stay in memory, as kafkade-core's shared
  store sets and checks from v0.2.2 on (D4). kora MUST NOT change it on a library's
  connection, and MUST show the vault format's refusals L19 and L20 like any other.

#### Prerequisites and evidence

- **FR-017**: No build that saves a library MAY ship before spec 004's FR-041 is met:
  #105 (the same show or episode on two devices) closed with its ADR accepted.
- **FR-018**: Each case kora meets that kafkade-core doesn't cover MUST be reported on
  kafkade-core's pilot gate (kafkade-core#25).

### Key Entities

- **Library**: kora's encrypted local store of shows, episodes and listening state,
  identified by a library ID from the shared code. One per device in this feature.
- **Library key items**: the keys and key header the shared code keeps on this
  device for the library. Never in files or text, never synced here.
- **Library folder**: where the library's files live, with its protection level and
  backup exclusion.
- **Refusal**: a case in which the library can't be opened, with its own message and
  no change to files or key items.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After closing and reopening offline, and after a device restart, 100% of
  shows, episodes, queue order, played states and positions are intact on both apps.
- **SC-002**: Across at least 1,000 abrupt stops during changes, imports and
  refreshes, every reopened library is readable, or needs a repair that keeps all
  committed data, and holds each change completely or not at all; none is missing or
  replaced.
- **SC-003**: Every refusal case leaves the library's files and key items identical,
  byte for byte, to before kora opened, except FR-008's rollback case. A refusal
  is decided before kora writes anything; a failure while kora creates a library,
  or after it has accepted one and begun its upkeep, isn't a refusal, and changes
  only what the plan lists for the step that failed and those before it.
- **SC-004**: Scans after a scripted session and after interrupted ones find zero
  readable markers and zero keys in kora's storage, temporary folders and journals.
- **SC-005**: The library folder's protection level and backup exclusion read back as
  required on every launch tested, on iPhone and Mac, and on a physical device as
  well as the simulator.
- **SC-006**: kafkade-core's pilot gate (kafkade-core#25) records kora as passing the
  shared checks.
- **SC-007**: Opening a library of 200 shows and 50,000 episodes is measured on the
  maintainer's iPhone and Mac and recorded as an N-02 baseline. No budget is claimed.

## Assumptions

- kafkade-core v0.3.0 (released 2026-12-29) provides safe creation, inspection and
  opening of an encrypted library, keys and key headers, device-only Keychain items, file
  protection with backup exclusion, the app-switcher cover, and the shared checks.
  Any gap is reported upstream rather than built in kora (FR-001, FR-018).
- Spec 004's Stage 1 is built first: its storage boundary and conformance suite
  (PR 1) and its library object (PR 2) exist before this feature's code. This spec
  can be planned before then.
- No kora build has ever saved a library, so nothing migrates.
- One library per device. Several libraries, or switching between them, aren't
  needed for alpha.
- Losing the device, or erasing it, loses the library until backups (#84) or sync
  (#83) exist. Subscription export (spec 004), once it ships, is the only copy
  until then.
- rook's pilot (rook#157, rook#158) is a reference for adoption, not code to copy.
- The protection level follows ADR-014 (`completeUntilFirstUserAuthentication`, so
  locked playback can save progress), confirmed by measurement on a device.

## Traceability *(mandatory)*

- **Release requirements**: R-07 and N-04 (encrypted private state); with spec 004,
  completes R-03, R-06 and N-03 (a library that survives reopening offline)
- **Issue**: [#82](https://github.com/kafkade/kora/issues/82); kafkade-core's Phase 1
  pilot ([kafkade-core#26](https://github.com/kafkade/kafkade-core/issues/26), gate
  kafkade-core#25); replaces spec 004's Story 7 (D1)
- **Related ADRs**: [ADR-008](../../docs/adr/008-encrypted-vault-and-icloud.md),
  [ADR-011](../../docs/adr/011-vault-storage-and-cryptography.md) and
  [ADR-012](../../docs/adr/012-keys-devices-and-recovery.md) (as amended by ADR-016),
  [ADR-014](../../docs/adr/014-vault-data-protection-level.md),
  [ADR-016](../../docs/adr/016-shared-vault-format.md),
  [ADR-017](../../docs/adr/017-library-core-and-storage-boundary.md) (on the spec 004
  branch until it merges)

## Current behavior and evidence *(mandatory)*

| Surface | Current behavior | Source |
| --- | --- | --- |
| Apps | Preview a show by address and save nothing | [PRODUCT.md](../../PRODUCT.md), spec 002 |
| Library | Planned in memory only, behind a storage boundary; not built yet | spec 004 plan, branch `004-podcast-library` |
| Encryption | None in kora. A development-only trust lab proved the design and is never linked by the apps | `crates/kora-trust-lab`, spec 003 |
| Shared code | kafkade-core v0.3.0: `kafkade-crypt`, `kafkade-store` (which, since v0.3.0, inspects a library without changing it and creates one that appears only once migrated), `kafkade-testkit`, and the `KafkadeKit` Swift package (`KafkadeKeychain`, `KafkadeProtection`) | [kafkade-core v0.3.0](https://github.com/kafkade/kafkade-core/releases/tag/v0.3.0) |
| Temporary files | Since v0.2.2, `kafkade-store` keeps SQLite's temporary storage in memory on every connection it opens and refuses database code that can't (vault format L19, L20) | kafkade-core#38 (closed 2026-12-29) |
| Other pilots | rook adopted v0.2.0 (merged) and is adopting v0.2.1 | rook#157, rook#158 |
| Identity across devices | Unsettled; must be settled before any build saves (spec 004 FR-041) | #105 (open) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: The first saved kora format: one encrypted
  library per device in the shared vault format, version 0, with kora's own schema
  version marked by the shared migration runner. Nothing exists to migrate. A newer
  library is refused by an older build.
- **Encryption, keys, and secrets**: Everything in the library, including private
  feed addresses, is encrypted at rest by the shared code. Keys live only in
  device-only Keychain items. A missing, wrong or unavailable key is reported and
  never replaced; there is no unencrypted fallback and no setting to turn
  encryption off.
- **Interruption and recovery**: Every change is all or nothing. An unfinished write
  is repaired only with a confirmed key. A library that can't be opened is left
  untouched. Losing the device loses the library until #84 and #83.
- **Privacy**: No address, title, search, listening state or key in messages, logs,
  errors, reports, temporary files, preferences, device backups or the app
  switcher's picture.

## Out of scope

- Sync, the sync key, device QR codes and iCloud Keychain (#83).
- Backups, restore, the recovery code and passwords (#84).
- Erasing the library, removing a device and cloud deletion (#85).
- Several libraries on one device.
- Downloaded audio, which has OS protection only (PRODUCT.md).
- Changing kafkade-core; gaps are reported upstream.

## Decisions

### D1: This spec replaces spec 004's Story 7

Spec 004 (accepted) holds the saving story as Story 7, with FR-037 to FR-041 and
SC-009 to SC-011, planned "in a revision".

- **Options**: A: this spec replaces them; spec 004 gets a revision pointing here, and
  its FR-041 stays as this spec's FR-017. B: keep both, with spec 004 Stage 2 planned
  separately.
- **Recommendation**: A. #82 needs its own spec (encryption and keys), and two specs
  for one store would drift.
- **Status**: Accepted 2026-12-29: option A (maintainer)

### D2: Asking for Face ID or the passcode to open the library

`KafkadeKeychain` can require Face ID or the device passcode, enforced by the system.

- **Options**: A: no; the device's own lock protects the library, as Apple's apps do.
  B: an optional setting, off by default. C: always.
- **Recommendation**: A for alpha. kora opens often and in the background (playback,
  progress), and C would block that; B can come later without changing the format.
- **Status**: Accepted 2026-12-29: option A (maintainer)

### D3: What kora offers when the library can't be opened

- **Options**: A: report the case and offer only what can't lose data: try again,
  and how to get help; erasing waits for #85. B: also offer "Erase and start a new
  library" after a typed confirmation.
- **Recommendation**: A. Erasing is #85's job, with its own safeguards; meanwhile,
  deleting the app is the listener's own escape.
- **Status**: Accepted 2026-12-29: option A (maintainer)

### D4: SQLite's temporary storage (kafkade-core#38)

SQLite's temporary files aren't encrypted. kafkade-core#38 is deciding whether the
shared store refuses or sets in-memory temporary storage.

- **Options**: A: wait for kafkade-core's release with #38, and adopt it. B: kora sets
  and checks in-memory temporary storage itself until then, and drops it when the
  shared store does it.
- **Recommendation**: A if #38 is released before kora's plan is accepted; otherwise
  B, reported upstream (FR-018).
- **Status**: Accepted 2026-12-29: option A (maintainer). kafkade-core v0.2.2
  handles it entirely: the shared store keeps SQLite's temporary storage in memory
  on every connection, checks that it held, and refuses database code that would
  write it to files (L19, L20). Temporary data is therefore never written to disk,
  encrypted or not, and kora adds no code of its own for it (FR-016).

## Approval

<!--
  Only the maintainer approves. Add a row only when the maintainer states the
  approval in the session, then update **Status** at the top
  (Draft → Accepted → Implemented). Accepting a spec doesn't authorize
  planning or implementation.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-29 | Spec | Accepted by the maintainer with the recommendations: D1 A, D2 A, D3 A; D4 A, handled by kafkade-core v0.2.2. Planning not yet authorized. |
| 2026-12-29 | Revision | FR-004 clarified (plan Q1): an interrupted first creation may finish with the key item it saved, under the stated conditions. Chosen by the maintainer as the option that leaves no unused secret behind. |
| 2026-12-29 | Revision | Accepted by the maintainer with plan Revision 2: proposed spec changes 1–4 and 6–8 as listed in plan.md § Revision 2 (change 5 dropped), on kafkade-core v0.3.0, with Q9 B. |
