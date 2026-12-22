# Contract: deletion matrix (Story 5, FR-020)

What each deletion action removes, how it is confirmed, how it fails, and what
may survive. The prototype exercises each row; the final wording for listeners
comes with #85.

| Action | Removes | Confirmed by | If it fails or is interrupted | May survive |
| --- | --- | --- | --- | --- |
| Local wipe | This device's vault, DLK and (if sync is off) device-only RK | Vault file and Keychain items absent on reopen | Restartable; never reports cloud deletion | Synced data in iCloud; other devices; earlier OS backups (vault is ciphertext, DLK is `ThisDeviceOnly`); kora backups the listener made |
| Delete downloaded audio | Audio files and their vault mapping entries | Files absent; mapping entries gone | Restartable; partial deletions listed | OS backups (if media isn't excluded, decided in #80); copies the listener moved elsewhere |
| Remove a device | The device's authorization; rotates RK and the recovery envelope (key lifecycle) | Registry record shows `removed`; new RK version in use | Rotation retried; the listener is told the device keeps everything it already had | Everything the removed device already held; and, until it leaves the listener's iCloud Keychain, new keys too (research R4) |
| Delete cloud data | The `kora` zone (all records) after writing a deletion marker other devices honor | CloudKit confirms the zone deletion; a fresh fetch finds nothing | Reported as not deleted; retried; never shown as done early | Devices' local vaults (until wiped); kora backups; Apple-side retention outside kora's control |

## Rules

- A local wipe never claims cloud deletion (Story 5 scenario 2).
- A device returning after cloud deletion sees the marker and doesn't upload
  its local state again without an explicit choice.
- Tombstones (merge rules) prevent an offline device from resurrecting removed
  subscriptions or queue entries.
- kora never promises remote erasure of copies already held (ADR-008).
