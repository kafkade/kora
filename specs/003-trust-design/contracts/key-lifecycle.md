# Contract: key lifecycle (D1 C)

What happens to each key at each lifecycle event. The prototype walks every
row on a real iPhone and Mac (FR-015, SC-005); "Expected" is the design,
"Observed" is filled during implementation in the plan's Verification table.
Key definitions: [data-model.md](../data-model.md#keys-summary-full-table-in-the-key-lifecycle-contract);
reasons: [research R4](../research.md#r4-key-hierarchy-and-keychain-d1-c-fr-008-fr-011-to-fr-014).

Partly superseded on 2026-12-26 by
[ADR-016](../../../docs/adr/016-shared-vault-format.md) (plan Revision 5): in
the apps, the root key stays on the device unless the listener turns on iCloud
Keychain, a second device joins with the recovery code or a device QR code, and
no backup key exists. The rows below describe the prototype.

## Storage

| Key | Keychain item | Accessibility | Synchronized |
| --- | --- | --- | --- |
| DLK | service `com.kafkade.kora.vault`, account `dlk.v1` | `AfterFirstUnlockThisDeviceOnly` or `WhenUnlockedThisDeviceOnly` (D4) | Never |
| RK (sync off) | service `com.kafkade.kora.root`, account `rk.<version>` | `…ThisDeviceOnly` matching D4 | No |
| RK (sync on) | same | `AfterFirstUnlock` or `WhenUnlocked` (D4; synchronizable items can't be `ThisDeviceOnly`) | Yes (iCloud Keychain) |

Keys are generated in Rust from the OS random source and handed to the Swift
Keychain adapter; Rust never writes them to files. Labels contain no listener
data.

## Events

| Event | Expected |
| --- | --- |
| Create vault | Generate DLK; create vault explicitly; no RK until sync or recovery is enabled |
| Enable sync | Generate RK v1 (or promote the device-only RK to synchronizable); write a device registry record and, if a recovery key exists, its envelope |
| Create recovery key | Generate an age identity; show it once; store only its recipient (encrypted); write the envelope for the current RK |
| Set up a second device (same Apple account, iCloud Keychain on) | Synchronized RK appears; device registers itself; it builds its own vault (new DLK) from encrypted snapshots and changes |
| Second device, iCloud Keychain off | No RK arrives; kora explains, and offers recovery-key entry |
| Remove a device | kora marks it removed, tells the listener to also remove it from their Apple account (or sign it out of iCloud), then rotates RK to v+1 and rewrites the envelope. Data written afterwards uses RK v+1. **Effective only once the device has left the listener's iCloud Keychain** (research R4) |
| iCloud sign-out | Sync stops; the local vault (DLK) stays usable; synchronized RK may be removed or kept by the OS — sync resumes only after sign-in to the same account |
| Apple account switch | Detected by a changed user record; sync pauses; local vault stays; nothing is uploaded to the new account without an explicit choice |
| Reinstall | App data and DLK vault are gone or unusable; kora recovers through sync (RK from iCloud Keychain) or recovery key, never by silently starting empty over a detectable earlier vault |
| Restore OS backup to new hardware | DLK (`ThisDeviceOnly`) doesn't migrate, so the restored vault is `unavailable`; recover through sync or recovery key |
| Passcode removed | `…WhenPasscodeSet…` isn't used, so items survive; the threat model records the weaker device protection |
| Lose one device | Same as "remove a device" from another device |
| Lose every device, recovery key saved | New device + Apple account (CloudKit) + recovery key → unwrap RK from the envelope → restore |
| Lose every device and the recovery key, or iCloud Keychain and the recovery key | Unrecoverable; kora says neither kafkade nor Apple can restore it |
| iCloud serves an older root key or envelope (rollback attempt) | Refused: below the device's pinned version; sync pauses with an integrity message |
| Someone takes over the Apple account and iCloud Keychain | Can decrypt the synced library (accepted residual risk of D1 C, ADR-012); the threat model says so |
