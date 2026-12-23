# kora threat model

## Status

**Draft**, written with spec 003 (the trust-design spike, #81). It describes
the design the spike is proving, not shipped behaviour: the apps don't yet
store a library, encrypt anything or sync. Host evidence exists from the
prototype crate `crates/kora-trust-lab`. Device and iCloud evidence is pending;
rows that depend on it say so. The final version comes with the spike's
close-out, and the protection gates R-07, R-08, R-09, R-13 and N-04 in the
[alpha contract](../release-alpha.md) are checked against it.

Sources: [PRODUCT.md](../../PRODUCT.md),
[ADR-008](../adr/008-encrypted-vault-and-icloud.md),
[ADR-011](../adr/011-vault-storage-and-cryptography.md) (storage and
cryptography), [ADR-012](../adr/012-keys-devices-and-recovery.md) (keys and
devices), [ADR-013](../adr/013-merge-rules-tombstones-and-deletion.md) (merging
and deletion), [ADR-014](../adr/014-vault-data-protection-level.md) (data
protection level) and [ADR-015](../adr/015-listening-privacy-and-sharing.md)
(listening privacy and sharing). The design details are in the
[spec 003 contracts](../../specs/003-trust-design/contracts/).

## What kora promises

A listener's library, history, habits and patterns are never shared with
kafkade or any third party, for any purpose. They are stored encrypted and are
readable only on the listener's own authorized devices. The only thing that
ever leaves on purpose is what the listener chooses to share, one item at a
time.

kora has no account, no server, no telemetry and no analytics. There is nothing
of kora's to send data to.

## Attackers and observers

| Who | Can | Doesn't have |
| --- | --- | --- |
| Someone holding a locked device, or a copy of its storage | Read every file the app wrote | The device passcode, or keys bound to the device's Secure Enclave |
| Someone with a copy of an OS backup | Read the backup's files | Keys marked `ThisDeviceOnly`, which a backup restores only to the same device |
| Apple, or someone who controls the listener's CloudKit data | Read, delete, replay or withhold any record in kora's container | kora's keys (they are in iCloud Keychain, which is end-to-end encrypted, not in CloudKit) |
| Someone who takes over the Apple account **and** its iCloud Keychain | Everything a new trusted device gets, including the root key | Nothing more is needed: see "Limits" |
| Feed hosts, enclosure hosts and redirectors | See requests to their own servers | Anything kora stores |
| A share recipient, and the app that receives the share | Read what the listener shared | Anything else |
| Malware on an unlocked device, or someone using it | Whatever the app can see | Outside what the vault can protect |

## Assets

Each private asset, how it is protected, what that resists, and what remains.
"Vault" means the SQLCipher database
([ADR-011](../adr/011-vault-storage-and-cryptography.md)), keyed by the
device-local key (DLK) held only in the Keychain.

| Asset | Protection | Resists | Residual risk |
| --- | --- | --- | --- |
| Library: shows and episodes | In the vault only | Storage copies, OS backups, lost devices while locked | Readable on an unlocked, compromised device |
| Subscriptions and their settings | In the vault; synced only inside encrypted records | As above, plus Apple and CloudKit | Record counts and timing are visible to Apple (see "Exposures") |
| Private feed addresses (credentials) | In the vault; never in a record field, file name, log, error, share or OPML export without an explicit choice | As above, plus accidental disclosure in diagnostics and shares | The feed host sees the address when kora fetches it, as any podcast app would |
| Up Next queue | In the vault; synced encrypted | As for subscriptions | As for subscriptions |
| Progress and played state | In the vault; synced encrypted. Synced progress never starts playback | As for subscriptions | As for subscriptions |
| Listening history, habits and anything derived from them | Only in the vault; never sent to anyone (FR-024) | Every observer listed above | Feed and enclosure hosts infer listening from download requests |
| Keys | Keychain only, never in a file. DLK: `ThisDeviceOnly`. Root key: device-only until sync is on, then iCloud Keychain. Derived keys: never stored | Storage copies, OS backups (DLK), Apple (CloudKit holds no key) | An Apple-account and iCloud Keychain takeover (see "Limits") |
| Recovery key (optional) | Shown to the listener once; only its public recipient is stored, inside encrypted records | Everyone without the listener's saved copy | Anyone who finds the listener's saved copy, with access to their CloudKit data |
| Backups (from #84) | Encrypted with a key derived from the root key, or to the recovery recipient | Anyone holding the backup file | Earlier backups stay readable with the keys of their time |
| Sync records | Client-encrypted (XChaCha20-Poly1305) and padded; only `kind` and `payload` fields | Apple and anyone controlling CloudKit: no titles, addresses, positions or keys are visible | Counts, size buckets, timing and `kind` are visible |
| Temporary, journal and crash files | The vault keeps temporary storage in memory; SQLCipher encrypts every page of the database and its WAL; a crash leaves only ciphertext | Storage copies | None found on host; device scan pending (SC-002) |
| Diagnostics and logs | kora logs no titles, addresses, positions or keys; errors carry no text | Log collection, crash reports | None by design; the network audit is pending (SC-010) |
| Downloaded audio | OS file protection only; opaque file names whose mapping is in the vault | Learning which episodes are on the device from file names | Audio and embedded tags reveal the show to anyone who can read the files |

Host evidence so far: a scripted session of synthetic sentinel values,
including a simulated crash, leaves no sentinel in any file
(`vault_files_hold_no_sentinel`); a missing, wrong or damaged key never creates
a vault or changes its bytes (`vault_*`); the envelope rejects tampering,
swapping, truncation and rollback (`envelope_*`).

## Exposures

Information outside parties can observe. kora telemetry is none in every row:
kora sends nothing of its own anywhere.

| Observer | Learns | When | kora telemetry | Mitigation or limit |
| --- | --- | --- | --- | --- |
| Feed host | The listener's IP address, which feeds are fetched, how often, and the credential in a private feed's address | Every refresh | None | Unavoidable for any podcast app; a VPN or iCloud Private Relay hides the IP address |
| Enclosure host and redirectors | IP address, which episodes are downloaded or streamed, and when; redirectors are often analytics services chosen by the publisher | Every download or stream | None | Unavoidable; the publisher chose the redirector. kora adds no tracking of its own |
| Search directory (if the listener searches) | The search terms and IP address | Each search the listener starts | None | Only when the listener searches; nothing is sent automatically |
| Apple (CloudKit) | That the account uses kora's container; the zone name; the number of records, each one's padded size bucket (1 KiB to 512 KiB) and `kind`; creation and modification times; which devices sync, from which network addresses | While sync is on | None | Padding hides exact sizes, not counts or timing. Titles, addresses, positions and keys are inside the encrypted payload |
| Apple (iCloud Keychain) | That kora items exist | While sync is on | None | Item contents are end-to-end encrypted by iCloud Keychain |
| Share recipient and receiving app | Only the shared item's titles, the publisher's public link, and the position if the listener included it | Each share | None | See "Sharing" |
| Publisher | Whatever its own link and analytics record when the recipient opens it | When a shared link is opened | None | kora shares the publisher's link as published and adds nothing |

## Limits

What the vault can't protect, stated plainly:

- **An unlocked or compromised device.** Someone using an unlocked device, or
  malware running on it, sees what the app sees.
- **Downloaded audio.** Audio files and their embedded tags have OS protection
  only. Anyone who can read the files can tell which show they are.
- **Earlier and OS backups.** A backup made earlier stays readable with the
  keys of its time. An OS backup holds the vault as ciphertext; the
  device-local key doesn't travel with it to other hardware, so a restore onto
  a new device recovers through sync or the recovery key.
- **Copies a removed device already holds.** Removing a device can't erase
  what it already decrypted. It is excluded from data written afterwards only
  once it has also left the listener's iCloud Keychain, by being removed from
  the Apple account or signed out of iCloud, because iCloud Keychain delivers
  the rotated root key to every device in it. kora tells the listener this
  when they remove a device (FR-012).
- **An Apple-account and iCloud Keychain takeover.** The root key sits in iCloud
  Keychain usable as is, which is what lets a second device join without a
  password. Someone who takes over the Apple account and its iCloud Keychain
  can therefore decrypt the synced library. The maintainer accepted this
  residual risk (spec decision D1 C, ADR-012). Apple's protections apply: a
  strong device passcode, two-factor authentication and, optionally, Advanced
  Data Protection.
- **Rollback on a device that never synced.** Devices pin the highest root-key
  and recovery-envelope versions they have seen and refuse older ones. A
  device that has never synced has no pin, so it can't detect an older key or
  envelope being served to it.
- **Apple-side retention.** Deleting kora's cloud data deletes the zone; what
  Apple retains afterwards is outside kora's control.
- **The listener's own settings.** Protection at rest depends on the device
  passcode on iPhone and FileVault on Mac. If the listener turns the passcode
  off, data protection is weaker; kora's Keychain items survive because kora
  doesn't use `WhenPasscodeSet` (key lifecycle contract).
- **Metadata.** No telemetry is not anonymity: the exposures above remain.

## Sharing

Sharing is the one deliberate way listening data leaves the device, one item at
a time, only when the listener asks
([share contract](../../specs/003-trust-design/contracts/share-contract.md)).

- **What the recipient and the receiving app learn**: the show's title, the
  episode's title when sharing an episode, the publisher's public link if one
  exists and isn't private, and the position ("at 12:34") only if the listener
  included it for that share. They also learn that the sender listens to that
  item.
- **What they never learn**: a private feed's address or credential, any kora
  identifier, link, redirect or tracking parameter, device, account, app
  version or locale details, or anything about other shows, the queue, history
  or earlier shares.
- **The publisher's own link**: kora shares it exactly as published. If the
  publisher's link goes through its own analytics redirect, the publisher
  learns when the recipient opens it. That is the publisher's exposure, not
  kora's, and kora adds nothing to it.
- **No record**: kora sends nothing itself; the share sheet's destination is
  the listener's choice. A share isn't logged, and any future "recently
  shared" list would live only in the vault.
- **Independence**: each share is built from that item alone, so several
  shares in a row can't be linked by anything kora adds.

Host evidence: `share_*` tests cover every case in the contract.

## Open items

- Device evidence: sentinel scan, key failures, locked-playback measurements
  and Keychain behaviour (spec 003 PR 2). ADR-014 is written from them.
- iCloud evidence: the key lifecycle walk-through, record inspection, the
  deletion matrix and the network audit (spec 003 PR 3).
- A construction review of the envelope, nonces, associated data and key
  derivation before sync ships (#83).
