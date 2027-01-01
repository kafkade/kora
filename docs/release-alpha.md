# iPhone + Mac alpha contract

## Status and evidence

This is the release contract, not a claim that the features exist. **No Apple
alpha is available.** The active code is the shared parsers, the library
rules, the encrypted library store, a Swift/Rust boundary and apps that keep
a library encrypted on the device, with no sync or backups yet. All gates below are pending until their linked [roadmap issues](../ROADMAP.md)
contain reproducible evidence reviewed by the maintainer.

Evidence means exact commands/results, app and OS versions, relevant device runs,
and sanitized fixtures/logs. Passing parser tests, a closed issue, an unsigned
shell or a documented design alone cannot satisfy an app or encryption gate.
[ADR-010](adr/010-apple-app-foundation.md) settles deployment versions, bundle
IDs, signing ownership and bindings technology. ADRs 011–016 settle the vault's
storage, cryptography, keys and Keychain use, and the shared vault format; their
implementation and the distribution method are still pending.

## Required capabilities

### R-01

**Native Apple foundation.** Build native SwiftUI apps for iPhone and macOS over
a tested, panic-safe Swift/Rust boundary. Record supported OS/device versions and
bundle IDs. Shared code must not pull in the dormant desktop stack.
[Spec 002](../specs/002-apple-foundation/spec.md) and
[ADR-010](adr/010-apple-app-foundation.md) record the decisions: bundle ID
`com.kafkade.kora`, iOS 17 and macOS 14, Apple Silicon. The apps, the UniFFI
boundary and their tests run locally and in the **Apple apps** CI job; the gate
stays pending until device runs and the maintainer's review are recorded.

### R-02

**Subscription portability.** Add a feed URL and import/export real subscription
OPML, including a sanitized Pocket Casts fixture. Gate minified/nested XML,
entity decoding, duplicates, malformed input, unsupported content and visible
errors. Credential-bearing URLs require explicit handling; no silent export.
The shared parser now reads and writes real OPML layouts and passes a sanitized
Pocket Casts fixture ([spec 001](../specs/001-feed-portability/spec.md)). The apps
can add a show by its address, trying a plain `http` address over `https` only
([spec 004](../specs/004-podcast-library/spec.md) PR 2), and import and export
subscription OPML, with a summary before importing and private addresses left
out of an export unless the listener includes them (spec 004 PR 3). The apps keep
the library encrypted on the device (spec 006); the gate stays pending until
its evidence is recorded.

### R-03

**Stable offline library.** Browse subscriptions and episodes and search the local
library. Separate source metadata from user state; define stable show/episode IDs,
refresh reconciliation and removal behavior. Changing enclosure URLs must not
duplicate episodes or erase edits. The provisional parser is not this schema.
Spec 004 Stage 1 builds the rules: the apps add, browse, refresh and remove
shows with stable kora-allocated IDs, matching episodes on refresh. The apps
keep the library encrypted on the device (spec 006), and search it by show and
episode title, ignoring capitals and accents, without the network (spec 004
PR 4). The gate stays pending until its evidence is recorded.

### R-04

**Reliable native playback.** Stream and play local downloads; play/pause,
skip/seek, pitch-preserving speed, sleep timer and available chapters. Verify
background/locked-phone playback, interruptions, route changes, Now Playing and
remote commands. Measure bounded memory, startup and seek behavior on long shows
and slow/interrupted connections; never call legacy resampling speech parity.

### R-05

**Dependable downloads.** Native background-capable transfers support progress,
cancellation, retry, HTTP validation and partial-file recovery. Publish completion
atomically. Verify offline playback, storage controls and eviction/deletion.
Use opaque filenames and an encrypted title mapping. Document OS backup exclusion
and file-protection behavior, including readable audio tags and FileVault limits.
No downloaded audio is sent through state sync.

### R-06

**Queue and resume.** A simple explicit Up Next queue, played state and useful
progress survive relaunch/offline operation. Distinguish forward progress from
explicit backward seeks; concurrent playback must not cause another device to
auto-play. Importing another app's historical queue/positions is not required.
The apps keep an Up Next queue built and reordered by hand, mark episodes
played or unplayed, and show where an episode stopped and the time left
([spec 004](../specs/004-podcast-library/spec.md) PR 4), saved encrypted on the
device (spec 006). The rules for progress and backward seeks exist in the
shared core, but nothing records progress until the player (#79), so the gate
stays pending.

### R-07

**Encrypted local working state.** Private library/activity/feed credentials are
encrypted at rest, including working database journals, temp files and failure
paths. Use an approved audited design and platform keystore adapters. Test
migration, locked/missing keys, corrupt data and crash recovery. No plaintext
fallback, silent replacement vault or keys stored beside ciphertext.
The trust-design spike proves the vault design on host and in the iOS
simulator: it fails closed, keeps temporary storage in memory and leaves only
ciphertext after a crash
([spec 003](../specs/003-trust-design/spec.md), ADR-011). The apps keep their
library in kafkade-core's encrypted store, refuse rather than replace a library
they can't open, and roll back a write stopped part way, in the iPhone
Simulator ([spec 006](../specs/006-encrypted-library-storage/spec.md)). They
use kafkade-core v0.4.0 and hold the shared vault format's lease on the library
while they have it ([spec 008](../specs/008-kafkade-core-v0-4/spec.md)). Device
evidence is pending, so the gate stays pending.

### R-08

**Opt-in encrypted iCloud continuity.** A real iPhone and Mac sync client-encrypted
state without a kora account/relay. Prove authenticated device onboarding,
conflicts, tombstones, pagination, retries/quotas and idempotent offline replay.
Test concurrent edits/seeks, disabled/unavailable iCloud, sign-out/account switch,
reinstall and revoked devices. Preserve a usable local library and truthful error
status. Inspect server-visible records and diagnostics for plaintext leakage.
Spec 003 settles the merge rules (10,000 simulated histories converge), the
record envelope and the key hierarchy on host (ADRs 011 to 013); the iCloud and
device evidence awaits the developer team and container. Since 2026-12-26 the
record format and key handling follow the shared kafkade vault format
([ADR-016](adr/016-shared-vault-format.md)): a second device joins with the
recovery code or a device QR code, and iCloud Keychain holds the key only if
the listener turns that on. The shared code isn't built yet. The gate stays
pending.

### R-09

**Encrypted backup and recovery.** Versioned authenticated backups restore to a
fresh library/device. Wrong keys, corrupt/truncated or incompatible archives and
interruption cannot destroy the current library. Explain lost-key outcomes and
prove recovery/device setup. OPML is an explicit plaintext subscription-only
exception, not an encrypted full backup.
Spec 003 proves the recovery envelope on host (age, ADR-012). Backups and the
recovery code now follow the shared kafkade vault format
([ADR-016](adr/016-shared-vault-format.md)): age with a passphrase around a
restricted tar archive, and a 30-character recovery code. Backups themselves
come with #84; the gate stays pending.

### R-10

**Accessible native journeys.** Add/import, browse, Up Next, player, downloads,
sync, recovery and sharing one show or episode work with clear loading, empty
and error states. Verify
VoiceOver, Dynamic Type, Mac keyboard access, reduced motion and light/dark mode;
status cannot depend only on colour. No app-account wall or forced discovery feed.

### R-11

**Approved identity.** The user selects a rendered mark/colour. Generate approved
family-consistent outlined wordmark/icon assets using the pinned shared tooling,
register the colour, verify sibling/small-size contrast and integrate correct
unmasked full-bleed Apple sources. Exploration is not approval.

### R-12

**Release and distribution evidence.** Add actual Apple build/test jobs and
document local commands when targets exist; include them in CI Pass. Verify
devices, entitlements, provisioned iCloud schema/container, signing, disclosures,
support/recovery docs and an intentional maintainer-controlled distribution path.
No automated publishing or dormant desktop artifacts.
The **Apple apps** CI job and `python3 scripts/apple.py test` now build and
test both apps unsigned and feed **CI Pass** (spec 002). Device, entitlement,
signing and distribution evidence remains.

### R-13

**Deletion and device control.** Distinguish local vault wipe, cloud-data deletion,
download removal and device removal. Test offline/revoked devices, tombstone
retention, retries, interrupted deletion, unavailable keys/iCloud and account
changes. Report cloud acknowledgement honestly. Explain prior backups, already-held
copies and Apple retention; no promise of retroactive remote erasure.
Spec 003's deletion matrix and its host rules (local wipe, audio deletion,
no resurrection, the cloud-deletion marker) are in ADR-013; the iCloud rows are
pending, and so is the gate.

## Non-functional gates

### N-01

**Sovereignty.** Audit dependencies and actual network behavior for no telemetry,
analytics SDKs, app accounts, hidden directory requests or sponsored discovery.
Document host/redirect/directory visibility and CloudKit metadata separately.

### N-02

**Responsiveness.** Measure startup, scrolling, playback start/seek and memory on
supported iPhone/Mac hardware and long libraries. Set budgets from the first
vertical slice, then enforce them; no invented performance numbers.

### N-03

**Offline resilience.** Relaunch, queue, downloads and playback work without
internet/iCloud. Retried feed/sync work must not erase local edits or require
successful cloud login to unlock a locally authorized library.

### N-04

**Sensitive-data boundaries.** Review local/cloud encryption, credentials, temp
files, logs, network metadata, opaque media storage, key access/recovery and
deletion against a written threat model. Inspect failure paths, not just happy
paths. No raw private feeds or personal libraries in fixtures/issues.
Listening history, habits and patterns stay encrypted on the listener's devices
and are never sent to kafkade or any third party for any purpose. A share
contains only the chosen item's titles and public link (and a position only
when the listener adds it), never a private feed address, kora identifier,
tracking parameter or anything about other listening
([spec 003](../specs/003-trust-design/spec.md), D6).
The written threat model is [docs/trust/threat-model.md](trust/threat-model.md)
(draft); the gate stays pending until its final review.

### N-05

**Build/release integrity.** Root Cargo commands include only active packages.
Boundary checks, format, tests, clippy, build and Markdown checks pass. Packages
cannot publish and no active workflow publishes the old CLI. Required aggregate
status remains **CI Pass**; future required Apple jobs must feed that aggregate.

## Daily-listening release exercise

On an iPhone and Mac, import a sanitized subscription export, refresh a show,
queue and play/seek an episode, change route, lock/background the phone, download
and relaunch offline. Enable encrypted iCloud sync and continue on the other
device. Exercise conflicting offline edits, a backward seek, disabled iCloud,
fresh-device recovery, a failed restore and explicit deletion. Record expected
versus observed results for every requirement; never use real secrets as evidence.

## After alpha

### A-01

CarPlay: obtain entitlement approval and verify driver-safe native journeys.

### A-02

Apple Watch: choose remote-only versus standalone/offline before implementation.

### A-03

Advanced speech polish: evaluate silence trimming and voice enhancement against
quality, latency and battery measurements.

### A-04

Saved episodes, playlists/smart filters, richer history and optional import of
historical queue order/saves/filters/history/positions. Investigate actual source
export capabilities before promising migration.

### A-05

A possible CLI companion and non-iCloud transport. Use the proven podcast/vault
contracts, not an automatic revival of music/radio/TUI or a speculative server.
