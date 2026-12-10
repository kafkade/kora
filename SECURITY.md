# Security policy

## Current scope

kora is being reframed as an iPhone/Mac podcast app. The Apple apps, encrypted
vault, recovery and iCloud sync are not implemented or independently audited.
Do not entrust production credentials to a parser prototype or infer encryption
from a roadmap. [ADR-008](docs/adr/008-encrypted-vault-and-icloud.md) records the
required trust boundary.

The active development workspace accepts reports. v0.2.0 is a historical
terminal-player prerelease; `legacy/cli` is dormant, has plaintext local state,
and is not promised ongoing security maintenance. Published history is retained,
not reclassified as a secure Apple product.

## Private reporting

Do not open a public issue with an exploitable vulnerability or private data.
Use [GitHub private vulnerability reporting](https://github.com/kafkade/kora/security/advisories/new).
Provide the affected revision/surface, impact, reproducible steps and sanitized
evidence. Never send live keys, private subscription exports or feed credentials.
Disclosure and remediation timing are coordinated with the maintainer.

Relevant areas include untrusted feed/media parsing, resource exhaustion,
credentials and log redaction, storage/temp files, FFI/panics, key lifecycle,
backup/restore, cloud/account isolation, sync conflicts and deletion.

## Privacy claims

No kora telemetry does not hide requests from feed hosts, redirects, chosen
directories or Apple's transport metadata. Downloaded audio has OS protection,
not an additional app cipher; opaque names do not conceal embedded tags from a
reader of the audio. See [PRODUCT.md](PRODUCT.md#protection-and-its-limits).
