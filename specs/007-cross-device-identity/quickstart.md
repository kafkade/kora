# Quickstart: validating the same show or episode across devices

How to check this feature once it is built. Everything runs on the host with
made-up data; no device or iCloud account is needed. Commands are run from the
repository root.

## Automated checks

| Check | Command | Passes when |
| --- | --- | --- |
| Matching between devices | `cargo test -p kora-feed --locked --test match_known` | `match_known` agrees with `reconcile` on the shared fixtures and is symmetric ([joining.md](contracts/joining.md)) |
| Join fixtures | `cargo test -p kora-trust-lab --locked --test merge_simulator join_` | Every fixture in [simulator.md](contracts/simulator.md) § Fixtures gives its expected result in every delivery order |
| Seeded histories | `cargo test -p kora-trust-lab --locked --test merge_simulator` | P1 to P6 hold for 10,000 seeds (the default); a failure names its seed |
| Replay one seed | `KORA_MERGE_SEED=<seed> cargo test -p kora-trust-lab --locked --test merge_simulator` | The failing seed reproduces |
| Larger run, once | `KORA_MERGE_SEEDS=100000 cargo test -p kora-trust-lab --locked --release --test merge_simulator` | P1 to P6 hold; record the time in plan.md § Verification |
| Repository checks | Every command in AGENTS.md § Changes and checks | All pass |

## Reviews

| Review | Passes when |
| --- | --- |
| ADR-019 | The maintainer accepts it; ADR-009 and ADR-013 point to it |
| Saved format (SC-005) | Spec 006's Revision 5 adds `identity_join` and the `episode.show` rule to migration step 1, and nothing in step 1 would have to change an identity for sync |
| #105's acceptance | Each checkbox maps to a passing row in plan.md § Verification |
