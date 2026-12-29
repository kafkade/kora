# kora roadmap

The active target is a native **iPhone + Mac podcast alpha with encrypted iCloud
sync**. [PRODUCT.md](PRODUCT.md) defines the product;
[release-alpha.md](docs/release-alpha.md) defines R-01 through R-13 and N-01
through N-05. Capabilities are planned unless explicitly evidenced.

## Alpha

GitHub milestone: [Alpha — kora iPhone + Mac](https://github.com/kafkade/kora/milestone/8).
Tracking epic: [#74](https://github.com/kafkade/kora/issues/74).
Order of work: [#113](https://github.com/kafkade/kora/issues/113), the live,
prioritized queue across both milestones. A session handoff issue goes first
in it.

| Issue | Work | Contract |
|---|---|---|
| [#75](https://github.com/kafkade/kora/issues/75) | Reviewed foundation and dormant boundaries | N-05 |
| [#76](https://github.com/kafkade/kora/issues/76) | Native Apple shell and Rust bindings | R-01 |
| [#77](https://github.com/kafkade/kora/issues/77) | Real RSS/OPML portability and identity | R-02, R-03 |
| [#78](https://github.com/kafkade/kora/issues/78) | Offline library, queue and resume | R-03, R-06, N-03 |
| [#79](https://github.com/kafkade/kora/issues/79) | Reliable native playback | R-04, R-06 |
| [#80](https://github.com/kafkade/kora/issues/80) | Downloads and offline media | R-05, N-03, N-04 |
| [#81](https://github.com/kafkade/kora/issues/81) | Trust/key/conflict design spike | R-07, R-08, R-09, R-13, N-04 |
| [#104](https://github.com/kafkade/kora/issues/104) | Apply the shared vault and licence decisions | — |
| [#105](https://github.com/kafkade/kora/issues/105) | Recognize the same show or episode across devices | R-03, R-08 |
| [#82](https://github.com/kafkade/kora/issues/82) | Encrypted local vault | R-07, N-04 |
| [#83](https://github.com/kafkade/kora/issues/83) | Encrypted iCloud continuity | R-08, N-03, N-04 |
| [#84](https://github.com/kafkade/kora/issues/84) | Backup and recovery | R-09 |
| [#85](https://github.com/kafkade/kora/issues/85) | Wipe, cloud deletion and device removal | R-13, N-04 |
| [#86](https://github.com/kafkade/kora/issues/86) | Accessible native journeys | R-10, N-02 |
| [#106](https://github.com/kafkade/kora/issues/106) | Screen pictures the system keeps | R-07, N-04 |
| [#87](https://github.com/kafkade/kora/issues/87) | Select identity and integrate final assets | R-11 |
| [#110](https://github.com/kafkade/kora/issues/110) | Adopt the tinted kora mark in the apps | R-11 |
| [#88](https://github.com/kafkade/kora/issues/88) | Release evidence and distribution | R-12, N-01 through N-05 |

Work in dependency order: containment and Apple shell; feed portability and trust
proof; encrypted vault and library; native playback/downloads; backup, sync and
deletion; accessible daily use, approved identity and release evidence.

No dates or feature-complete claims are attached to this reframe. The GitHub
implementation issues remain open until reviewed work and acceptance evidence
exist.

## After alpha

GitHub milestone: [After alpha](https://github.com/kafkade/kora/milestone/9).

| Issue | Candidate work | Contract |
|---|---|---|
| [#89](https://github.com/kafkade/kora/issues/89) | CarPlay and entitlement | A-01 |
| [#90](https://github.com/kafkade/kora/issues/90) | Watch scope and companion | A-02 |
| [#91](https://github.com/kafkade/kora/issues/91) | Advanced speech polish | A-03 |
| [#92](https://github.com/kafkade/kora/issues/92) | Organization and historical migration | A-04 |
| [#93](https://github.com/kafkade/kora/issues/93) | Possible CLI/non-iCloud companion | A-05 |

CarPlay, Watch, advanced speech polish, richer organization/historical-state
migration and possible CLI/non-iCloud companions are separate follow-ups, not
hidden alpha gates. See [A-01 through A-05](docs/release-alpha.md#after-alpha).

## Historical terminal roadmap

The seven old Phase 0-6 milestones are retired, not declarations that all their
features shipped. Published CLI releases and Git history are preserved. The
[archived terminal roadmap](docs/archive/terminal-roadmap.md) is historical
evidence; it does not override the Apple-first contract.

## Infrastructure ownership

[kafkade/github-infra](https://github.com/kafkade/github-infra/tree/main/repos/kora)
owns repository settings, labels and current milestones. Remote planning edits
need state adoption before any later infrastructure apply; see its kora adoption
notes. The required check remains **CI Pass**. This reframe does not apply
infrastructure or change registry/signing secrets.
