# Data model: The same show or episode across devices

Entities this feature adds or changes. Rules come from [research.md](research.md);
the spec's requirements are cited where they apply. Nothing here is saved until
spec 006 PR 3; nothing is synced until #83.

## Identity (unchanged)

16 random bytes, allocated by kora for each new show and episode (ADR-009,
FR-013). Compared as an unsigned big-endian number to pick a survivor (R1).

## Join

The fact that two identities of the same kind are one show or one episode.

| Field | Rule |
| --- | --- |
| `kind` | `show` or `episode` |
| `a`, `b` | Two different identities of that kind; order doesn't matter |

- Joins form a grow-only set: once any device records one, it stays (FR-010).
- A device records a `Join` only when recognition (contracts
  [joining.md](contracts/joining.md) § Recognizing) finds it; it accepts every
  `Join` another device made without re-checking (R3).
- An episode `Join` is only recorded between episodes of one show, or of two shows
  already joined (FR-002).

## Resolution

| Field | Rule |
| --- | --- |
| `survivor(id)` | The lowest identity in `id`'s connected component of joins (R1); `id` itself when it was never joined |
| `replaced` | Every identity that isn't its own survivor |
| In snapshots | Every replaced→survivor pair, so a restored device resolves changes under any replaced identity |

Resolution is applied before any change is used, so a change naming a replaced
identity applies to its survivor (FR-006).

## Combined state

Per survivor, the state ADR-013's rules give over every change naming any identity
in its component (R2):

| State | Combination |
| --- | --- |
| Furthest progress | Maximum, unless a later explicit seek (by Lamport clock) |
| Played | Latest explicit mark |
| Up Next membership | Latest insert or remove |
| Up Next place | Latest insert or move |
| Subscription | Latest add or remove (FR-008) |
| Show settings | Latest per field |
| Show addresses, `podcast:guid` | Union of every absorbed show's (FR-009) |
| Episode matching details | The survivor's; a later refresh updates them, and recognition compares against the survivor (Revision 1, item 1) |

## Shared records (sync, #83)

What another device needs to recognize matches (R5, FR-011). Encrypted end to end
with everything else sync shares.

| Field | Rule |
| --- | --- |
| `Show.identity` | The show's identity |
| `Show.addresses` | Its current and earlier addresses; may carry credentials |
| `Show.podcast_guid` | Its published identifier, when present |
| `Episode.identity` | The episode's identity |
| `Episode.show` | Its show's identity |
| `Episode.keys` | Its matching details (`EpisodeKeys`: publisher identifier, audio address, normalized title, publication day) |

A `Join` travels as a change in ADR-013's log, with only `Join.kind`, `Join.a` and
`Join.b`.

A removed show's record, and its episodes' records, stay shared until ADR-013's
tombstone horizon, so a show added again on another device is still recognized and
joined. Keeping them is sync's (#83): a later, additive change to the saved library
that touches no identity (Revision 1, item 4).

## Saved library (spec 006 migration step 1, R7)

Proposed as spec 006 plan Revision 5 for the maintainer to accept; spec 006 PR 3
builds it.

### `identity_join` (new)

| Column | Rule |
| --- | --- |
| `replaced` | Primary key; 16 bytes; never the id of a row in `show` or `episode` |
| `survivor` | 16 bytes; the identity `replaced` resolves to; updated when a later join lowers it, so a lookup is one step |
| `kind` | `1` show, `2` episode; never changes meaning |

### `episode.show` (changed rule)

Was: "never changes (checked)". Becomes: changes only when a show join moves the
absorbed show's episodes to the survivor, in the same transaction.

### Applying a join locally

One transaction, complete or absent after a stop: move the absorbed show's
addresses (`show_address`, `feed_key`) and episodes to the survivor; for an
episode join, combine its `listening` and `queue_entry` rows by the table above;
record `identity_join` rows for every newly replaced identity and lower existing
`survivor` values; delete the absorbed `show` or `episode` row.

## Simulator model (trust lab)

Extends `crates/kora-trust-lab/src/merge.rs` (R8):

| Addition | Role |
| --- | --- |
| `Op::Join { kind, a, b }` | The `Join` change, encoded like the other operations |
| A per-device catalogue of found shows and episodes, each with its matching details and a hidden true identity | Lets devices find the same show or episode separately, and the oracle know which are the same |
| Recognition through `kora_feed::identity::match_known` | The real tiers, not a copy |
