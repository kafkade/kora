# kora product context

## Purpose and audience

kora is a listener-owned podcast app for iPhone and Mac, by kafkade. It is for
people who want a dependable daily alternative to Pocket Casts, Overcast and
Apple Podcasts without surrendering their library or discovery choices.

Keep the name **kora**. Naming exploration is closed. The approved identity is
the listening fold (C), paper `#FFFCF0` on deep teal `#1C6C66`, with ember `#AF3029`.
Source remains public under AGPL-3.0-only, with the names policy in
`TRADEMARKS.md`.

## Alpha promise

Native iPhone and macOS first, with opt-in client-encrypted iCloud sync.
Import subscriptions, browse episodes, play and seek reliably, use a simple Up
Next queue, download for offline listening, and continue on the other device.
Support pitch-preserving speed, sleep timer, available chapters and system media
controls. Fast, accessible native interaction matters more than feature counts.

Subscription OPML migration is a release gate. Historical queue order, saves,
playlists/filters, history and playback-position import are nice-to-have follow-ups,
not blockers. A new library's own queue, progress and cross-device continuity
are alpha requirements.

The [alpha contract](docs/release-alpha.md) defines acceptance, not this aspirational
summary. Today the active code is the shared parsers, the library rules, a
tested Swift/Rust boundary and native iPhone and Mac apps that add, browse,
refresh and remove shows in a library held in memory only, which is forgotten
when kora closes; the terminal CLI is dormant. Saving the library, playback,
downloads, encrypted persistence and sync are not implemented.

## Listener sovereignty

- No kora account, telemetry, analytics SDKs, tracking or sale of listening activity.
- No app-inserted sponsored discovery. Adding URLs/importing subscriptions is
  sufficient for alpha; any later directory search must be user-directed.
- Local library access and downloaded playback work without iCloud or internet.
  Fetching new feeds and streaming still require their source network.
- iCloud is optional, uses the listener's Apple account, and is the first sync
  transport, not a reason to require an app account or a hosted kora relay.
- Encryption at rest is always on, with no setting to turn it off. Every
  backup is encrypted. Portable subscription OPML is the only plaintext
  exception: an unencrypted copy the listener explicitly chooses, after a
  warning that anyone with the file can read it, and an informed choice before
  exporting private URLs.

## Protection and its limits

Encrypt private on-device library state, listening activity and private-feed
credentials, plus sync payloads and backups. Working stores, journals and
temporary/failure paths are part of that boundary. Key lifecycle, recovery and
deletion must be proven, not inferred from a CloudKit entitlement.

Downloaded audio has **OS protection, not an additional app cipher**. Use opaque,
non-derivable filenames; the title/path mapping belongs in the encrypted vault.
Specify media exclusion from device backup before shipping. iOS file-protection
classes must accommodate the agreed locked/background behavior. On macOS,
permissions are not disk encryption: protection at rest also depends on the
user enabling FileVault. Audio contents and embedded tags can reveal a show to
someone who can read the files; an unlocked/compromised device is not made safe
by the vault.

No kora telemetry is not network anonymity. Feed/enclosure hosts and analytics
redirectors can observe IP addresses, requested shows and access timing.
An explicitly used directory sees search requests. Apple can see CloudKit
record counts, sizes and timing even when payloads are client-encrypted.
Do not log private URLs, titles, activity, keys or secret-bearing error text.

Distinguish local wipe, cloud-data deletion, downloaded-file deletion and device
removal. Explain failures and what backups, disconnected devices, already-held
copies and Apple-side retention may preserve. Never promise remote erasure of
previously decrypted data. See [ADR-008](docs/adr/008-encrypted-vault-and-icloud.md).

kora will use the shared [kafkade vault format](https://github.com/kafkade/kafkade-core/blob/main/docs/vault-format.md)
for its library, sync, keys, recovery and backups
([ADR-016](docs/adr/016-shared-vault-format.md)). The sync key stays on the
listener's devices unless they choose to keep it in iCloud Keychain; a second
device joins with the recovery code or a QR code from a device already set up.

## Platforms and boundaries

SwiftUI provides native interfaces; Rust owns shared podcast rules, durable-state
logic, encryption and reconciliation as those components are built. Swift owns
Apple frameworks, Keychain access, transport scheduling and native playback.
AVFoundation is the initial playback direction, not a port of the CLI DSP engine.

CarPlay and Apple Watch follow alpha. Watch remote control versus standalone
listening remains a future decision. Linux/Windows apps, music/radio, TUI,
visualizers/EQ/lyrics, custom DSP, a CLI companion and non-iCloud transport are
not alpha deliverables. Do not revive the whole terminal player to obtain one
podcast feature.

## Design context

Use the established [kafkade app system](https://github.com/kafkade/brand/blob/main/docs/app-system.md),
closest to toku and kento: a flat, precise geometric mark, a functional ember
dot, one distinct registered tile colour, lowercase outlined Space Grotesk
wordmark and **by kafkade** endorsement. Native app UI uses system typography.
No microphones/waveforms as category shorthand, gradients, shadows or ornamental
references to the musical instrument behind the name.

Logo exploration must show rendered options beside siblings and at 60/29/16 px.
Neither shape nor colour is approved by creating a contact sheet. No app UI
visual system is being selected in the logo round.

The first two logo rounds were rejected: utility symbols and clever explanations
did not establish an identity. The mark should convey storytelling or listening,
or succeed as compelling expressive abstraction. Visual references supplied by
the owner: Pocket Casts, Apple Podcasts, Hark Audio, Nintendo Switch, tonies and
Claude. Use their clarity and character as calibration, not their actual marks.
Direction sketches can precede exact SVG; they do not waive the final family rules.

The owner approved **C with the paper/control palette** from round five.
Its curved, turning silhouette holds the ember: a voice within an unfolding story.
The name retains the earlier project's reference to the West African kora and its
connection with musicians and storytellers. The mark is abstract, not an instrument
illustration. [Brand guidelines](brand/brand-guidelines.md) own the exact geometry,
palette, assets and regeneration.

Purple, E and the later alternative fills did not advance. Orange and ember felt
too similar despite the paper seat; do not confuse numerical contrast with perceived
separation. No app UI colour system is selected by approving the brand.

**A is retained as an unassigned reserve concept** for a possible future app or
redesign, not discarded or allocated now. Its source sketch and provenance remain
in the central brand archive. It is not a second kora identity; future reuse needs
separate approval.
