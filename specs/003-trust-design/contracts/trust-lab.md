# Contract: trust lab (D5 A, FR-023)

The prototype: a Rust crate with host tests and a development-only Apple
harness. Never part of the shipped apps.

## Rust: `crates/kora-trust-lab`

`publish = false`; UniFFI namespace `kora_trust_lab`; not a dependency of
`kora-ffi` or `kora-feed` (guard). Modules and their host tests:

| Module | Proves | Tests |
| --- | --- | --- |
| `vault` | Explicit create; open without create; `unavailable` on missing/wrong key; `damaged` on corruption; no temp files; refuses to open unless SQLCipher is active with the expected provider | `vault_*`, `vault_refuses_plain_sqlite` (FR-005 to FR-007) |
| `keys` | Derivations, rotation, recovery envelope round trip, wrong recovery key | `keys_*` (FR-008, FR-010, FR-014) |
| `envelope` | Seal/open; padding buckets; tamper, swap, truncation, wrong-version and rollback rejection | `envelope_*` (FR-021) |
| `vectors` | Primitive vectors (RFC 8439, XChaCha20-Poly1305 draft, Wycheproof) for the exact crate versions; golden format vectors for the envelope, padding and derivations, valid and invalid | `vectors_*` (FR-004) |
| `merge` | Rule table; simulator properties | `merge_rules_*`, `merge_simulator` (SC-004) |
| `share` | Share payload cases | `share_*` (SC-009) |
| `scan` | Sentinel search over a directory tree (bytes, UTF-8 and UTF-16) | `scan_*` |

Every export is fallible, like `kora-ffi` (ADR-010).

## Apple: `apple/TrustLab`

- Targets `KoraTrustLab` (iOS) and `KoraTrustLabMac`, scheme `KoraTrustLab`,
  bundle ID `com.kafkade.kora.trustlab`, Debug configuration only.
- Links only the lab's own library and bindings; the `Kora` and `KoraMac`
  targets never do.
- Screens are a developer harness (lists of experiments and results), not
  product UI.

Experiments:

| Experiment | Records |
| --- | --- |
| Scripted session with sentinels, then simulated crash | Files written; scan result (SC-002) |
| Key failure cases | Vault state per case; ciphertext unchanged (SC-003) |
| Locked playback per protection level | Save success, failure and delay per 10-second tick (FR-009, SC-007) |
| `cipher_memory_security` cost | Open, write and query timings and memory with it on and off |
| Keychain behavior | Item presence after sign-out, account switch, reinstall, OS-backup restore |
| Sync walk-through | Each key lifecycle event, expected vs observed (SC-005) |
| Record inspection | Every visible field of every record, scanned for sentinels (SC-006) |
| Share cases | Exact share sheet items (SC-009) |
| Network audit | Every destination contacted (SC-010) |

## Commands

- `cargo test -p kora-trust-lab --locked` (also inside the existing root test
  commands).
- `python3 scripts/apple.py lab` builds the lab library, bindings and harness
  project targets; `apple.py test` additionally does an unsigned simulator
  build of `KoraTrustLab` so it keeps compiling, and confirms the Release
  `Kora` and `KoraMac` apps contain no `kora_trust_lab` symbols.
- `python3 scripts/trust_scan.py <directory> <sentinels-file>` scans an exported
  app container (wraps the same rules as `scan`).
