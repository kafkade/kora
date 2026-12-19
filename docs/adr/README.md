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
| [ADR-009](009-podcast-identity-and-reconciliation.md) | Podcast identity and refresh reconciliation | Accepted; implementation pending |
| [ADR-010](010-apple-app-foundation.md) | Apple app foundation | Accepted; implementation pending |
