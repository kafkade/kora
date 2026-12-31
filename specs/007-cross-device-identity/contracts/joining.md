# Contract: recognizing and joining

The rules every device follows, and the one new function in `kora-feed`. Names
follow [data-model.md](../data-model.md); decisions are in
[research.md](../research.md) R1 to R5.

## Recognizing

A device runs recognition after each refresh and whenever it learns of a show or
episode record from another device.

| Step | Rule |
| --- | --- |
| 1. Shows | Two live shows match when any address of one has the same `equivalence_key` as any address of the other, or both have the same non-empty `podcast:guid` (FR-001) |
| 2. Episodes | For two shows that are one (the same show, or a match from step 1), their episodes are compared with `match_known` (below); each pair it returns matches (FR-002). Replaced identities are resolved first, so only survivors and their matching details are compared |
| 3. Ambiguity | Anything `match_known` leaves unmatched stays separate (FR-003) |
| 4. Recording | Each match whose two identities don't already resolve to one survivor is recorded as a `Join` change: show joins first, then their episodes |

A device never re-checks a `Join` another device made; it applies it (R3).

## Joining

| Rule | Detail |
| --- | --- |
| Survivor | `survivor(id)` is the lowest identity in its component (R1); every device computes the same one in any order (FR-005) |
| Late changes | A change naming a replaced identity applies to its survivor (FR-006) |
| State | Combined as data-model.md § Combined state (FR-007, FR-008) |
| Addresses | A joined show keeps every absorbed show's addresses and `podcast:guid` (FR-009) |
| Finality | No join is undone; a refresh matches the feed to the survivor (FR-010) |
| Idempotence | Recording or receiving a `Join` whose identities already resolve to one survivor changes nothing |

## `kora_feed::identity::match_known`

| Item | Contract |
| --- | --- |
| Signature | `pub fn match_known(left: &[KnownEpisode], right: &[KnownEpisode]) -> Vec<(EpisodeId, EpisodeId)>` |
| Purity | No I/O, allocation of identities, clock or randomness, like `reconcile` |
| Tiers | Publisher identifier, then equivalent audio address, then normalized title with the publication day; each tier considers only identities still unmatched on both sides; a key shared by more than one candidate on either side matches nothing at that tier, as in `reconcile` |
| Result | Pairs `(left id, right id)`, each identity at most once, in `left`'s order |
| Shared code | Uses the same tier code as `reconcile`, so the two can't drift; a test runs `reconcile` and `match_known` over the same fixtures and requires the same pairs |
| Symmetry | `match_known(a, b)` and `match_known(b, a)` give the same pairs, swapped |

## What a `Join` reveals

Only `kind` and two random identities. Matching details travel only in sync's
encrypted records (FR-011, FR-013).
