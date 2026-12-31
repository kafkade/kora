# Contract: the merge simulator's join properties

What `crates/kora-trust-lab/tests/merge_simulator.rs` proves for this feature
(FR-015, SC-001 to SC-004). It extends spec 003's simulator; its existing
properties stay as they are. Research R8.

## Histories

Each seed builds a history of two or three devices:

- a hidden catalogue of shows and episodes, each with matching details;
- each device finds some shows and episodes on its own, giving each a new random
  identity (shows added separately, episodes found separately);
- listening changes on any identity (ADR-013's operations);
- recognition after each find and each delivery, recording `Join` changes;
- delivery of every change to every device in a shuffled order, with some devices
  offline for a stretch and changes made under identities that are replaced
  meanwhile.

**Matchable**: a catalogue show is matchable when two devices found it through
equivalent addresses or the same `podcast:guid`. A catalogue episode is matchable
when, within its show, its matching details are unique among the catalogue's
episodes at some tier (publisher identifier, audio address, or normalized title
with the day). The oracle computes this from the hidden catalogue, never from a
replica (Revision 1, item 2).

A device's refresh allocates for the catalogue episodes it hasn't found itself,
by catalogue entry, rather than running `reconcile` against its library, which
after sync also holds other devices' unjoined identities. That models spec 004's
one-device guarantee directly; the cross-device matching under test is
`match_known`'s, and #83's production code refreshes against its joined library
(plan Revision 2 item 2).

`KORA_MERGE_SEEDS` sets the number of seeds (default 10,000); `KORA_MERGE_SEED`
replays one. A failure names its seed.

## Properties

| # | Property | Requirement |
| --- | --- | --- |
| P1 | After full delivery, every device has the same state and the same survivors | FR-005, SC-001 |
| P2 | Every matchable catalogue show or episode appears exactly once on every device | FR-001, FR-002, SC-002 |
| P3 | No two identities of different catalogue entries ever resolve to one survivor | FR-003, SC-003 |
| P4 | Each device's state equals the oracle: ADR-013's rules replayed over every change, with identities mapped to their catalogue entry, for every entry P2 covers | FR-006, FR-007, FR-008, SC-004 |
| P5 | Applying joins incrementally (merging registers when a join arrives) equals replaying the log under the final resolution | R2 |
| P6 | Delivering a `Join` twice, or recognizing the same match on two devices, changes nothing the second time | Idempotence |

## Fixtures (table-driven)

Fixtures that change a feed's details between two devices' finds assert their
outcome directly and skip P2, whose matchability reads the catalogue's current
details; P1 and P3 to P6 still run (plan Revision 2 item 3).

Separate tests, each with two devices and every delivery order:

| Fixture | Expected |
| --- | --- |
| Same new episode with the same publisher identifier | Joined |
| Same episode without a publisher identifier, same audio address | Joined |
| Same episode by normalized title and day only | Joined |
| Two episodes sharing a title and day in one feed | Not joined (ambiguous) |
| A publisher identifier reused by two episodes | Not joined at that tier |
| One show through two different private addresses, no `podcast:guid` | Not joined |
| The same, with the same `podcast:guid` | Joined |
| Two alike episodes in shows that aren't joined | Not joined |
| Chain: A joins X and Y, B joins Y and Z | X, Y and Z resolve to the lowest |
| Show removed on one device, added again on another | Joined; the later subscription choice wins |
| One show from equivalent addresses | Joined |
| Re-find through an absorbed show's address | Resolves to the survivor; nothing allocated |
| A change under an identity replaced meanwhile | Applies to the survivor |
| The same match found on two devices | One join; the second changes nothing |
| A snapshot restored after a join | Late changes under replaced identities resolve |
