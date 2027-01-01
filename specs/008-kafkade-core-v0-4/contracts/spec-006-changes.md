# Contract: what changes in spec 006's contracts

Spec 006's contracts stay authoritative; implementing this feature adds a note to
each file named here pointing to this one, as spec 004 did with spec 002's
contract. The behaviour the listener sees changes only in the iPhone cover row.

| Spec 006 contract | Change | Decision |
| --- | --- | --- |
| [launch.md](../../006-encrypted-library-storage/contracts/launch.md) "The lock" | kora's lock stays first; the library's lease is taken inside it ([lease.md](lease.md)) | D1 A |
| launch.md table A, folder names | The lease's file is neither a library file, a leftover nor an unexpected name (row A7 doesn't see it) | D1 A |
| launch.md "Steps", start again (rows A15, A21) | Removing the old folder first removes the lease's file, while Swift holds the library's lease through `hold_library_folder` | D1 A, plan Revision 2 |
| launch.md table B, row B11 | Decide B12–B16 from the header `open` restored, in the same open; on acceptance, maintain that open library instead of opening again. Outcomes unchanged | D2 A |
| [refusals.md](../../006-encrypted-library-storage/contracts/refusals.md) "Rules", the one exception | Unchanged: v0.4.0 still rolls back before it can classify; only the sentence "which kafkade-core v0.3.0 still can't avoid" names v0.4.0 too | D2 A |
| refusals.md, busy rows | Also `Busy` when the lease is held past its wait, and for the runner's `StoreError::Busy` | D1 A, R2 |
| Spec 006 FR-015 cover (iPhone) | One cover above every sheet and dialog; the removal confirmation stays open while kora is inactive | D4 A |
| Spec 006 FR-008 and SC-003, "refusals change nothing" | A refusal may also leave the library's empty lease file, created by taking the lease (vault format: "Taking the lease may create the lease's file and nothing else"); every other file and the key item stay byte for byte | D1 A |
| Spec 006 `Database key item` | `faceID` setting named `notRequired`; same item | FR-005 |

## Not changed

- Every refusal's message, category and actions.
- Every row of tables A and B other than B11's mechanics.
- The pointer, the key item, the folder's protection rules, the schema and the
  vault format version.
