# Contract: merge rules (D2 A)

Deterministic rules for every synced value. Every device applies the same
function to the same set of changes and reaches the same state, whatever the
delivery order and however often a change arrives (FR-016). Change shapes are
in [data-model.md](../data-model.md#change-sync-operation).

## Ordering

- Each change carries a Lamport clock `(counter, device_id)`. Order is by
  `counter`, then `device_id` (bytewise). Wall time is never used (FR-018).
- A device sets its counter to `max(local, every seen counter) + 1` for each
  new change.
- "Later" in this document always means later in this order.

## Rules

| Value | Rule | Spec |
| --- | --- | --- |
| Progress | Let `S` be the latest `Seek`. Result = `max(S.position, positions of Advance later than S)`; with no `Seek`, the maximum `Advance` | FR-017, Story 4 scenario 1 |
| Played state | Latest of `MarkPlayed` / `MarkUnplayed` | FR-017, scenario 2 |
| Queue membership | Latest of `QueueInsert` / `QueueRemove` for the episode; `QueueMove` never changes membership | Story 4 scenario 3 |
| Queue position | Index from the latest `QueueInsert` / `QueueMove` after the latest membership change; sort by index, then episode ID | scenario 3 |
| Subscription | Latest of `Subscribe` / `Unsubscribe`; identity by show ID (ADR-009), so re-subscribing never duplicates | scenario 4 |
| Show settings | Per field, latest `SetShowSetting` | scenario 4 |
| Duplicates | A change ID already applied is ignored | scenario 5 |
| Playback | No rule starts playback; received progress only updates position | FR-017, scenario 6 |

## Properties checked by the simulator (SC-004)

1. **Convergence**: all devices end in the same state.
2. **Order independence**: every sampled permutation gives the same state.
3. **Idempotence**: duplicating any change changes nothing.
4. **Rule table**: the final state equals the rule table applied directly to
   the full change set.
5. **Horizon**: after tombstones older than the horizon are dropped, a device
   that missed them and returns within the horizon still converges; one beyond
   it must take a snapshot (R6).

At least 10,000 seeded runs, histories from up to three devices including
offline stretches; a failing seed is printed so it can be replayed.
