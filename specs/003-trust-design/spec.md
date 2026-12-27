# Feature Specification: Trust design for the encrypted vault, devices and sync

**Feature Branch**: None. Spec Kit's Git extension is not installed; the maintainer
chooses any branch.

**Created**: 2026-12-19

**Status**: Accepted

**Input**: User description: "#81 — spike(privacy): prove vault keys, device
recovery and sync conflict semantics"

## User Scenarios & Testing *(mandatory)*

This is a design spike. It produces decisions, a threat model and a working
prototype that proves them on a real iPhone and Mac; it ships no listener
feature. The stories describe the guarantees listeners will rely on once the
vault (#82), sync (#83), backup (#84) and deletion (#85) are built, and what
the spike must demonstrate for each.

The guarantee behind all of them: a listener's history, habits and patterns are
never shared with kafkade or any third party, for any purpose. They are kept
encrypted and readable only on the listener's own devices. The only thing that
ever leaves is what the listener deliberately chooses to share, one item at a
time (Story 6).

### User Story 1 - Know what kora protects, and what it can't (Priority: P1)

A listener (and the maintainer reviewing a release) can read one plain account
of what kora keeps private, from whom, and where the protection stops: the
library and listening activity on the device, private feed addresses, sync and
backups, and what feed hosts, redirectors, a search directory, Apple and a
person holding an unlocked device can still see.

**Why this priority**: Every later protection gate (R-07, R-08, R-09, R-13,
N-04) is checked against this threat model. Without it, "encrypted" has no
testable meaning.

**Independent Test**: Review the threat model against the asset and exposure
list in this spec. Every asset has a named protection, an attacker it resists,
and a residual risk, and every exposure is classified as kora telemetry (must
be none) or unavoidable transport metadata.

**Acceptance Scenarios**:

1. **Given** the threat model, **When** the maintainer checks it against
   PRODUCT.md and ADR-008, **Then** every private asset (library, subscriptions,
   private feed addresses, queue, progress, played state, history, keys,
   backups, sync records, temporary and failure files, logs) has a protection
   and a stated residual risk.
2. **Given** the network and cloud exposures, **When** they are listed, **Then**
   feed hosts, redirectors, any search directory and Apple's view of iCloud
   records (counts, sizes, timing) are each described separately from kora
   telemetry, which is none.
3. **Given** the limits section, **When** a listener reads it, **Then** it
   states plainly that an unlocked or compromised device, readable audio files,
   earlier backups and copies already held by a removed device are outside what
   the vault can protect.

---

### User Story 2 - My library is unreadable without my key (Priority: P1)

On iPhone and Mac, kora's private library state lives only in an encrypted
vault. Without the right key nothing private can be read, and a missing or
wrong key never produces a fresh empty library or a plaintext copy. The phone
can keep saving progress while locked during playback, with the trade-off this
requires measured and stated.

**Why this priority**: R-07 forbids a provisional plaintext database, so the
vault design gates the library (#78) and everything after it. The protection
class trade-off can only be chosen from measurements on a device.

**Independent Test**: Run the prototype on a physical iPhone and Mac through a
scripted session that stores synthetic sentinel titles and addresses, then
search every file the app wrote (including journals, temporary and crash-path
files) for the sentinels, and repeat with missing, wrong and corrupted keys.

**Acceptance Scenarios**:

1. **Given** a prototype vault with synthetic private data, **When** every file
   in the app's storage is searched for the sentinel values, **Then** none is
   found in readable form, including journals, temporary files and files left
   by a simulated crash.
2. **Given** the vault's key is missing or wrong, **When** the app opens,
   **Then** it reports that the library is locked or unavailable, keeps the
   existing ciphertext untouched, and never creates a replacement vault or a
   plaintext fallback.
3. **Given** corrupted or truncated vault data, **When** the app opens it,
   **Then** it reports the damage and preserves the data for recovery instead of
   discarding it.
4. **Given** playback continuing with the iPhone locked, **When** the
   prototype saves progress at each candidate protection level, **Then** the
   results (works, fails, delayed) and what each level exposes are recorded
   before a level is chosen.
5. **Given** the stored keys, **When** the storage is inspected, **Then** no
   usable vault key is stored next to the ciphertext it protects.

---

### User Story 3 - Add my other device, and recover after losing one (Priority: P1)

A listener turns on iCloud sync on their iPhone, then sets up their Mac; the
Mac joins only after it is authorized, with no kora account. If they lose a
device, remove it, sign out of iCloud, switch Apple accounts or reinstall,
kora behaves predictably and tells them what happened. If every device and
every recovery means is lost, kora says clearly that the library cannot be
recovered, rather than implying anyone else can restore it.

**Why this priority**: Onboarding and recovery decide the key hierarchy that
the vault (#82), sync (#83) and backup (#84) all build on; changing it after
data exists means migrating every vault.

**Independent Test**: With the prototype on a real iPhone and Mac using the
maintainer's iCloud account, walk each lifecycle event in the table below and
record the expected versus observed result.

**Acceptance Scenarios**:

1. **Given** a vault on one device, **When** a second device signed into the
   same Apple account is set up, **Then** it can read the vault only after the
   authorization step chosen in D1, and no kora account or kora server is
   involved.
2. **Given** a device is removed by the listener and has left their iCloud
   Keychain, **When** the remaining devices continue, **Then** data written
   afterwards cannot be decrypted with anything the removed device held, and
   kora told the listener that leaving iCloud Keychain is required.
3. **Given** the listener signs out of iCloud or switches to another Apple
   account, **When** kora runs, **Then** the local library stays usable or
   locked according to the documented rule, sync stops, and no data crosses
   into the other account.
4. **Given** the app is deleted and reinstalled, **When** it starts, **Then**
   it recovers the existing vault through the chosen recovery path or says why
   it cannot, and never silently starts an empty library over the old one.
5. **Given** every authorized device and recovery means is lost, **When** the
   listener tries to recover, **Then** kora explains that the library cannot be
   recovered and that neither kafkade nor Apple can restore it.

---

### User Story 4 - Edits from two devices merge the same way everywhere (Priority: P2)

A listener uses kora on iPhone and Mac, sometimes offline. Subscriptions, the
Up Next queue, progress, played state and deletions merge to the same result
on every device, whatever order the changes arrive in. Seeking back on
purpose is respected, and playing on one device never starts playback on the
other.

**Why this priority**: Sync (#83) and the library model (#78) both depend on
these rules. They follow the P1 stories because they need no key decisions,
but they must be settled before #78 stores state.

**Independent Test**: Feed a deterministic simulator every interleaving (or a
large random sample) of synthetic edit sequences from two or three devices,
including offline replay and duplicates, and check that all devices reach the
same state and that it matches the rule table.

**Acceptance Scenarios**:

1. **Given** two devices played the same episode offline to different
   positions, **When** they sync, **Then** the furthest position wins, unless
   the later change was an explicit backward seek, which wins.
2. **Given** one device marks an episode played and another, later, marks it
   unplayed, **When** they sync, **Then** the later explicit change wins on
   both.
3. **Given** concurrent queue edits (one device adds two episodes, the other
   reorders and removes one), **When** they sync, **Then** both devices show
   the same queue, no episode is duplicated, and a removal is not undone by an
   older move.
4. **Given** a subscription removed on one device and its settings edited on
   another, **When** they sync, **Then** the outcome follows the documented
   rule on both devices, and re-subscribing later creates no duplicates.
5. **Given** the same change delivered twice, or a device returning after a
   long time offline, **When** it is applied, **Then** the result is the same
   as applying it once.
6. **Given** one device is playing, **When** another device receives the
   synced progress, **Then** it updates the position without starting
   playback.

---

### User Story 5 - Deleting means what it says (Priority: P2)

A listener can wipe kora from one device, delete their synced data from
iCloud, remove a device, or delete downloaded audio, and each action says
exactly what it removes, what confirms it, and what may survive elsewhere
(earlier backups, OS backups, a removed device's copy, Apple's retention).

**Why this priority**: R-13 requires honest deletion, and the tombstone rules
are part of the sync model. It follows the merge rules it depends on.

**Independent Test**: Review the deletion matrix against the prototype's
behavior for each action, including offline devices, interrupted deletion and
unavailable iCloud, and inspect the server-visible records after a cloud
deletion.

**Acceptance Scenarios**:

1. **Given** each deletion action, **When** the matrix is read, **Then** it
   states what is removed locally, what is removed from iCloud, what is
   confirmed and how, and what earlier backups, OS backups, removed devices
   and Apple may still hold.
2. **Given** a cloud deletion with one device offline, **When** that device
   returns, **Then** it does not resurrect deleted data, and a local wipe never
   reports a cloud deletion that did not happen.
3. **Given** the prototype's iCloud records, **When** they are inspected after
   normal use and after deletion, **Then** no private title, address, history
   or key appears in any server-visible field.

---

### User Story 6 - Share one show or episode, and nothing else (Priority: P2)

A listener shares the episode they're listening to, or a show they like, with a
friend through the system share sheet. The share contains only that item: its
title and a public link to it. It never reveals the listener's other shows,
history, queue, habits or devices, never carries a private feed's credential,
and kora adds no tracking parameter, redirect or identifier. Sharing the current
listening position is possible only when the listener explicitly includes it
for that share.

**Why this priority**: Sharing is how listeners recommend shows, and it is the
one deliberate exception to "nothing leaves the device". Its boundary has to be
defined with the threat model, before any share feature is built (#86).

**Independent Test**: Share synthetic public and private shows and episodes in
the prototype, capture exactly what the share sheet receives, and compare it
with the share contract.

**Acceptance Scenarios**:

1. **Given** an episode from a public feed, **When** the listener shares it,
   **Then** the shared content is the episode's title, its show's title and the
   publisher's public link, and nothing else.
2. **Given** an episode from a private feed (whose address carries a
   credential), **When** the listener shares it, **Then** the private address
   and its credential are never included; kora shares a public link if the
   publisher provides one, or only the titles, and says so.
3. **Given** any share, **When** its content is inspected, **Then** it contains
   no kora identifier, tracking parameter, kora-run redirect or shortener,
   device or account detail, and no information about other shows, the queue or
   listening history.
4. **Given** the listener chooses to include the current position, **When**
   they share, **Then** only that one position is added, for that share only;
   the default is not to include it.
5. **Given** a share was made, **When** kora's storage, sync records and
   diagnostics are inspected, **Then** no record of the share was kept outside
   the encrypted vault, and nothing was sent anywhere except through the share
   sheet the listener used.

---

### Edge Cases

- The device passcode is turned off or changed while the vault exists.
- iCloud Keychain is disabled, or the Apple account has no trusted devices.
- The listener restores an old OS backup of a device onto new hardware.
- Two devices are set up from scratch at the same time on the same account.
- A device is removed while it is offline, then comes back online.
- Clocks on the two devices disagree by minutes or days.
- The vault is opened while a migration or sync write was interrupted.
- iCloud storage is full, or Apple's service is unavailable for days.
- An episode's identity changes upstream while devices hold conflicting edits
  for it (identities follow ADR-009 and are never derived from source data).
- The listener uses kora on one device only, with sync never enabled.
- A publisher's own episode link contains its own analytics redirect: kora
  shares the publisher's link as published and adds nothing, and the threat
  model notes the publisher's redirect as a publisher exposure.
- An episode has no public link at all, or its only address is a private feed.
- The listener shares several items in a row; each share stays independent and
  nothing links them together.

## Requirements *(mandatory)*

### Functional Requirements

#### Threat model (Story 1)

- **FR-001**: The spike MUST produce a written threat model covering every
  private asset (library, subscriptions, private feed addresses, queue,
  progress, played state, history, keys, backups, sync records, temporary,
  journal and failure files, diagnostics and logs), each with its protection,
  the attackers it resists and its residual risk.
- **FR-002**: The threat model MUST classify network and cloud exposure
  separately: feed hosts, redirectors, any search directory, and Apple's view
  of iCloud record counts, sizes and timing, distinct from kora telemetry,
  which is none.
- **FR-003**: The threat model MUST state the limits PRODUCT.md and ADR-008
  name: unlocked or compromised devices, readable downloaded audio and tags,
  earlier and OS backups, copies held by removed devices, Apple-side retention,
  and the user's own FileVault and passcode choices.

#### Encrypted vault (Story 2)

- **FR-004**: The spike MUST select audited, maintained implementations for
  encryption and encrypted storage, and record why; no custom cryptography.
- **FR-005**: The design MUST keep every private value encrypted at rest,
  including journals, temporary files and files left after a crash, with no
  plaintext fallback.
- **FR-006**: A missing, wrong or unavailable key MUST leave the existing
  ciphertext untouched and MUST NOT create a replacement vault.
- **FR-007**: Corrupted or truncated vault data MUST be reported and preserved,
  not discarded.
- **FR-008**: A usable vault key MUST NOT be stored beside the ciphertext it
  protects; keys live only in the platform keystore or are derived from
  something stored there.
- **FR-009**: The spike MUST measure saving progress while the iPhone is locked
  during playback at each candidate data protection level, and record the
  results and exposure before D4 is decided.
- **FR-010**: The design MUST define a versioned key hierarchy that allows key
  rotation without re-encrypting downloaded audio, which has OS protection
  only.

#### Devices, recovery and accounts (Story 3)

- **FR-011**: The design MUST define how a new device is authorized to read a
  vault (D1), without a kora account or kora server.
- **FR-012**: The design MUST define device removal so that, once the removed
  device has also left the listener's iCloud Keychain (removed from the Apple
  account or signed out of iCloud), data written afterwards cannot be decrypted
  with anything that device held. kora MUST tell the listener about this
  precondition when they remove a device.
- **FR-013**: The design MUST define behavior for iCloud sign-out, Apple
  account switch, iCloud Keychain off, reinstall and restore from an OS backup,
  including which keys are synchronized, which stay on one device, and how each
  behaves in the platform's own backups.
- **FR-014**: The design MUST define recovery after losing devices (D1),
  and state plainly the outcome when every recovery means is lost.
- **FR-015**: The prototype MUST demonstrate onboarding, removal, sign-out and
  reinstall on a physical iPhone and Mac using the maintainer's Apple account.

#### Merge and deletion rules (Stories 4 and 5)

- **FR-016**: The spike MUST specify deterministic merge rules for
  subscriptions, subscription settings, the Up Next queue, progress, explicit
  backward seeks, played state and deletions, such that every device reaches
  the same state regardless of delivery order or duplication.
- **FR-017**: Progress MUST merge to the furthest position, except that a later
  explicit backward seek wins; played/unplayed MUST follow the later explicit
  change. Synced progress MUST never start playback on another device.
- **FR-018**: Merge rules MUST NOT depend on device clocks being correct.
- **FR-019**: The spike MUST specify tombstones for deletions, how long they
  are kept, and what a device returning after that period does instead of
  replaying (D3).
- **FR-020**: The spike MUST produce a deletion matrix for local wipe,
  downloaded-audio deletion, device removal and cloud deletion: what each
  removes, how it is confirmed, how it fails and retries, and what may survive
  elsewhere.
- **FR-021**: Synced records MUST carry only client-encrypted payloads and the
  minimum unencrypted metadata needed to sync; the spike MUST list that
  metadata and verify on real records that nothing private appears in it.

#### Outputs

- **FR-022**: Each lasting decision MUST be recorded as an ADR (status
  Proposed until the maintainer accepts it), and ADR-008 MUST be updated to
  point to them.
- **FR-023**: The prototype MUST NOT ship in any Release build of the apps
  and MUST NOT become the vault by accident; #82 decides what of it to keep (D5).

#### Listening privacy and sharing (Story 6)

- **FR-024**: Listening history, habits and patterns, and anything derived from
  them (statistics, play counts, inferred interests), MUST be stored only
  encrypted in the vault, readable only on the listener's authorized devices,
  and MUST NOT be sent to kafkade or any third party for any purpose, including
  analytics, diagnostics, crash reports, recommendations or advertising.
- **FR-025**: The design MUST define a share contract: a share contains only
  the chosen show or episode's titles and the publisher's public link, plus the
  current position only when the listener explicitly includes it for that
  share.
- **FR-026**: A share MUST NOT contain a private feed address or credential,
  any kora-added identifier, tracking parameter, redirect or shortener, any
  device or account detail, or any information about other shows, the queue or
  history.
- **FR-027**: Sharing MUST go only through the platform share mechanism the
  listener invokes; kora MUST NOT send the share, or any record of it, to any
  service, and any memory of past shares MUST live only in the encrypted vault.
- **FR-028**: The threat model MUST cover sharing: what the recipient and the
  receiving app learn, and that a publisher's own link may carry the
  publisher's analytics.

### Key Entities

- **Vault**: The encrypted store of a listener's private library state on one
  device. It has a version, belongs to one key hierarchy and is never
  recreated silently.
- **Key hierarchy**: The keys that protect the vault, sync records and backups,
  how they relate, where each lives (device-only or synchronized), and how
  each is rotated.
- **Authorized device**: A device allowed to read and write a listener's synced
  vault; it can be added and removed.
- **Recovery means**: Whatever lets a listener regain their library after
  losing devices (D1); its loss is stated as permanent.
- **Change**: One edit to subscriptions, queue, progress, played state or
  settings, carrying enough ordering information to merge deterministically
  without trusting clocks.
- **Tombstone**: The record that something was deleted, kept long enough for
  offline devices to learn of it.
- **Exposure**: Information an outside party can observe (feed host,
  redirector, directory, Apple), classified separately from kora telemetry.
- **Share**: One listener-chosen item handed to the platform share sheet: its
  titles, a public link, and optionally one position. It is independent of
  every other share and carries nothing about the listener.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: 100% of the assets and exposures listed in FR-001 and FR-002
  appear in the threat model with a protection and a residual risk, confirmed
  by maintainer review.
- **SC-002**: After a scripted prototype session on a physical iPhone and a
  Mac, including a simulated crash, a byte search of every file the app wrote
  finds 0 synthetic sentinel titles or addresses in readable form.
- **SC-003**: In every missing, wrong, corrupted and truncated key or data
  case tried, the prototype creates 0 replacement vaults and 0 plaintext
  copies, and the original ciphertext is unchanged.
- **SC-004**: Across at least 10,000 randomized delivery orders, duplications
  and offline replays of synthetic edits from up to three devices, 100% of
  runs end with identical state on every device, matching the rule table.
- **SC-005**: Each lifecycle event in Story 3 is walked on real devices and
  recorded with expected versus observed results; any mismatch is either fixed
  in the design or recorded as an accepted limit.
- **SC-006**: Inspecting the prototype's iCloud records after use and after
  cloud deletion finds 0 private titles, addresses, history entries or keys in
  any server-visible field.
- **SC-007**: Locked-playback measurements exist for every candidate data
  protection level before D4 is decided.
- **SC-008**: The maintainer accepts or rejects each resulting ADR; #82, #83,
  #84 and #85 can start with no open trust question.
- **SC-009**: For every synthetic share case (public episode, public show,
  private feed, no public link, with and without position), the content the
  share sheet receives matches the share contract exactly, with 0 private
  addresses, identifiers or tracking parameters.
- **SC-010**: An audit of every network destination the prototype contacts and
  every field it writes outside the vault finds 0 listening history, habit or
  pattern data leaving the listener's devices, other than the encrypted sync
  records in the listener's own iCloud.

## Assumptions

- The maintainer has a paid Apple Developer Program membership and can enable
  iCloud with a development container for `com.kafkade.kora` (ADR-010) for the
  prototype; until then, iCloud-dependent checks are Blocked, not passed.
- Evidence comes from the maintainer's own iPhone and Mac and Apple account;
  no other person's data or devices are used. All test data is synthetic.
- Advanced Data Protection is not assumed to be on; the design must hold with
  it off, and is not weakened when it is on.
- Downloaded audio keeps OS protection only, with opaque filenames whose
  mapping lives in the vault (ADR-008); this spike does not revisit that.
- The prototype's screens are a developer harness, not product UI. Listener
  onboarding, recovery and deletion screens belong to #84, #85 and #86, and any
  visual choice there is shown to the maintainer as rendered mockups first.
- Stable show and episode identities follow ADR-009.
- kora's alpha plays podcasts only (PRODUCT.md); music is out of scope. The
  share and privacy rules are written for any item kora plays, so they would
  apply unchanged if music were ever added.
- The share screen itself is built in #86; this spike defines and verifies the
  share contract with the prototype harness.

## Traceability *(mandatory)*

- **Release requirements**: R-07 (encrypted local working state), R-08
  (encrypted iCloud continuity), R-09 (encrypted backup and recovery), R-13
  (deletion and device control), N-04 (sensitive-data boundaries); informs R-06
  (queue and resume) and N-01 (exposure classification). Sharing is a new rule
  requested by the maintainer on 2026-12-19 and added to R-10 and N-04 of the
  alpha contract (D6).
- **Issue**: #81 (prerequisites #75, #76, #77; unblocks #82, then #78, #83,
  #84, #85)
- **Related ADRs**: [ADR-006](../../docs/adr/006-apple-first-podcast-pivot.md),
  [ADR-007](../../docs/adr/007-shared-core-and-dormant-cli.md),
  [ADR-008](../../docs/adr/008-encrypted-vault-and-icloud.md) (requirements this
  spike must prove), [ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md),
  [ADR-010](../../docs/adr/010-apple-app-foundation.md)

## Current behavior and evidence *(mandatory)*

Checked on 2026-12-19 at commit `c673e87`.

| Surface | Current behavior | Source |
| --- | --- | --- |
| Persistence | None. The apps store nothing; the preview session is ephemeral and tests assert no preview data reaches defaults or app files. | [spec 002](../002-apple-foundation/spec.md) FR-022; `PreviewModelTests.nothingPersists` |
| Cryptography and keys | None in the active graph: no encryption crate, Keychain use or key management. The boundary guard allows only `kora-feed` and `kora-ffi` with fixed dependencies. | [check-boundaries.py](../../scripts/check-boundaries.py); [Cargo.toml](../../Cargo.toml) |
| iCloud | No CloudKit container, entitlement or sync code; the Mac app's sandbox allows outgoing network only. | [KoraMac.entitlements](../../apple/KoraMac/KoraMac.entitlements) |
| Identity | Stable caller-allocated show and episode IDs and conservative refresh matching exist in the shared parser; nothing stores them yet. | [ADR-009](../../docs/adr/009-podcast-identity-and-reconciliation.md); `kora-feed` `identity.rs` |
| Requirements | ADR-008 lists what must be proven; the alpha contract still lists "crypto implementation, Keychain policy" as undecided. | [ADR-008](../../docs/adr/008-encrypted-vault-and-icloud.md); [release-alpha.md](../../docs/release-alpha.md) "Status and evidence" |
| Legacy | The dormant CLI stores session, config and favourites as plaintext files; it is not a model for the vault. | `legacy/cli/src/core/{session,config,favorites}.rs`; ADR-004 (legacy only) |

## Data, security, and recovery *(mandatory)*

- **Persisted data and migrations**: The spike defines the vault's key
  hierarchy and format versioning, the sync change and tombstone model, and the
  backup key path. The prototype's data is synthetic and disposable; no
  listener data exists to migrate. Getting the key hierarchy right now avoids a
  migration of every vault later.
- **Encryption, keys, and secrets**: This is the subject of the spike: audited
  implementations only, keys never beside ciphertext, no silent replacement
  vault and no plaintext fallback (ADR-008). The prototype uses synthetic keys
  and data on the maintainer's devices; no real secret is logged or committed.
- **Interruption and recovery**: The design must specify behavior for an
  interrupted write, migration, sync, restore and deletion, and the prototype
  must exercise a simulated crash (FR-005, FR-007).
- **Privacy**: No kora telemetry. Prototype diagnostics contain no titles,
  addresses, history or key material; synthetic sentinels make leaks
  detectable. The threat model separates unavoidable transport and iCloud
  metadata from telemetry (FR-002, FR-021).

## Out of scope

- Building the production vault (#82), library (#78), sync engine (#83),
  backup and restore (#84) or deletion features (#85). The spike proves designs
  they implement.
- Listener-facing onboarding, recovery, deletion and share screens (#84, #85,
  #86).
- Any non-iCloud transport or kora server (A-05).
- Importing historical listening state from other apps (A-04).
- Encrypting downloaded audio with an app cipher (ADR-008 keeps OS protection).

## Decisions

### D1: Key distribution, device onboarding and recovery

- **Options**:
  - A: The vault key is kept in iCloud Keychain, which Apple end-to-end
    encrypts, so the listener's devices receive it automatically; recovery
    follows the Apple account and device passcode. Removing a device rotates
    the key.
  - B: Each device holds its own key; a new device must be approved from an
    existing one (for example by scanning a code), and the listener must save a
    recovery key to survive losing every device.
  - C: A as the default, plus an optional recovery key the listener can save,
    so a library can be restored even without iCloud Keychain.
- **Recommendation**: C. It gives the smoothest setup on Apple devices without
  a kora account, keeps the data end-to-end encrypted by kora (Apple holds only
  the synchronized key material, protected by Keychain's own end-to-end
  encryption), and offers sovereign recovery to listeners who want it. B is
  stronger against an Apple-account takeover but makes every second device a
  ceremony and turns a lost recovery key into data loss. The threat model must
  state the residual trust in iCloud Keychain that A and C carry.
- **Status**: Accepted 2026-12-19: option C (maintainer)

### D2: Merge model

- **Options**:
  - A: Per-type rules (FR-017) over an ordered change log with logical clocks:
    furthest progress unless a later explicit backward seek; latest explicit
    played state; queue edits merged as positioned inserts, moves and removals
    in which a removal is not undone by an older move; deletions as tombstones.
  - B: A general-purpose replicated data structure library for the whole
    library state.
  - C: Last change wins per record, by timestamp.
- **Recommendation**: A. It encodes the product rules directly, is small enough
  to verify exhaustively (SC-004), and doesn't trust clocks. B adds a large
  dependency whose generic semantics still need podcast-specific rules on top.
  C loses edits and depends on clocks (FR-018).
- **Status**: Accepted 2026-12-19: option A (maintainer)

### D3: Tombstone retention and long-offline devices

- **Options**:
  - A: Keep tombstones until every authorized device has acknowledged them, or
    for 90 days, whichever comes first; a device offline longer must re-download
    the whole vault and cannot replay its old changes.
  - B: Keep tombstones forever.
  - C: Keep tombstones for 30 days.
- **Recommendation**: A. It bounds storage and metadata while making the
  long-offline case explicit and safe, rather than risking resurrection. The
  90-day figure is reviewed with the prototype's record sizes.
- **Status**: Accepted 2026-12-19: option A (maintainer)

### D4: Data protection level for the vault on iPhone

- **Options**:
  - A: Readable after the first unlock since restart, so progress saves while
    the phone is locked during playback.
  - B: Readable only while unlocked, with progress queued in a separate
    encrypted holding area until the next unlock.
  - C: Decide after FR-009's measurements, between A and B.
- **Recommendation**: C, expecting A. Locked playback is a core podcast
  journey (R-04), and A is Apple's standard for that; B's holding area adds a
  second encrypted store to get right. The measurements and the threat model
  must confirm the trade-off before it is chosen.
- **Status**: Accepted 2026-12-19: option C (maintainer)

### D5: Where the prototype lives

- **Options**:
  - A: In the repository as a development-only harness (a Debug-only app
    target and an unpublished experimental crate) excluded from Release builds
    and the active boundary's shipped graph, so evidence is reproducible; #82
    keeps or replaces it.
  - B: Directly as the first version of the production vault crate.
  - C: Outside the repository, discarded after the spike.
- **Recommendation**: A. Evidence stays reproducible and reviewable, and the
  prototype can't become the vault by accident (FR-023, ADR-007's "no unused
  storage framework"). B blurs the spike's decisions with production code
  before they are accepted; C loses the evidence.
- **Status**: Accepted 2026-12-19: option A (maintainer)

### D6: Where sharing goes in the alpha contract

- **Options**:
  - A: Add the share journey to R-10 (accessible native journeys) and the share
    contract's privacy rule to N-04 (sensitive-data boundaries).
  - B: Add a new requirement, R-14, for sharing.
  - C: Keep sharing out of the alpha gates; define the contract now and build
    it after alpha.
- **Recommendation**: A. Sharing is a journey like the others, and its privacy
  rule is a data boundary, so both fit existing gates without renumbering. The
  contract edit is made when this spec is accepted.
- **Status**: Accepted 2026-12-19: option A (maintainer)

## Approval

<!--
  Only the maintainer approves. Add a row only when the maintainer states the
  approval in the session, then update **Status** at the top
  (Draft → Accepted → Implemented). Accepting a spec doesn't authorize
  planning or implementation.
-->

| Date | Gate | Decision |
| --- | --- | --- |
| 2026-12-19 | Spec | Accepted by the maintainer, with D1 C, D2 A, D3 A, D4 C, D5 A and D6 A. Planning not yet authorized. |
| 2026-12-19 | Revision | FR-012 and Story 3 scenario 2 gain the iCloud Keychain precondition, accepted with the plan (plan "Spec impact" item 1). |
| 2026-12-26 | Revision | D1 C changed by ADR-016, accepted by the maintainer: kora adopts the shared kafkade vault format, so the root key stays on the device unless the listener turns on iCloud Keychain, and a second device joins with the recovery code or a device QR code (plan Revision 5). |
