# Architecture Decision Records

This directory contains Architecture Decision Records (ADRs) for kora.

ADRs document significant technical decisions made during the project's development.
Each record captures the context, decision, and consequences so future contributors
understand why things are built the way they are.

## Index

| ADR | Title | Status |
|-----|-------|--------|
| [ADR-001](001-audio-pipeline-threading.md) | Audio Pipeline Threading Model | Legacy CLI only |
| [ADR-002](002-single-crate-structure.md) | Single Crate with Module Boundaries | Superseded by ADR-007 |
| [ADR-003](003-provider-trait-design.md) | Provider Trait Design | Legacy CLI only |
| [ADR-004](004-session-persistence-toml.md) | Session Persistence via TOML | Legacy only; ADR-008 governs Apple |
| [ADR-005](005-ring-buffer-rtrb.md) | Ring Buffer Selection (rtrb) | Legacy CLI only |
| [ADR-006](006-apple-first-podcast-pivot.md) | Apple-first podcast pivot | Accepted direction |
| [ADR-007](007-shared-core-and-dormant-cli.md) | Shared core and dormant CLI | Accepted boundary |
| [ADR-008](008-encrypted-vault-and-icloud.md) | Encrypted vault and iCloud | Accepted requirements; implementation pending |
| [ADR-009](009-podcast-identity-and-reconciliation.md) | Podcast identity and refresh reconciliation | Accepted; implementation pending; amended by ADR-019 |
| [ADR-010](010-apple-app-foundation.md) | Apple app foundation | Accepted; implementation pending |
| [ADR-011](011-vault-storage-and-cryptography.md) | Vault storage and cryptography | Accepted; partly superseded by ADR-016 |
| [ADR-012](012-keys-devices-and-recovery.md) | Keys, devices and recovery | Accepted; partly superseded by ADR-016 |
| [ADR-013](013-merge-rules-tombstones-and-deletion.md) | Merge rules, tombstones and deletion | Accepted; device evidence pending; amended by ADR-019 |
| [ADR-014](014-vault-data-protection-level.md) | Data protection level for the vault | Accepted; measurement pending; amended by ADR-016 |
| [ADR-015](015-listening-privacy-and-sharing.md) | Listening privacy and the share contract | Accepted; device evidence pending |
| [ADR-016](016-shared-vault-format.md) | The shared kafkade vault format | Accepted; implementation pending |
| [ADR-017](017-library-core-and-storage-boundary.md) | Library core and storage boundary | Accepted; implementation pending |
| [ADR-018](018-encrypted-library-store.md) | Encrypted library store on kafkade-core | Accepted; implementation pending |
| [ADR-019](019-joining-identities-across-devices.md) | Joining identities across devices | Accepted; production code with sync (#83) |
