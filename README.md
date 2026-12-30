# kora

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/assets/kora-lockup-horizontal-night.svg">
  <img src="brand/assets/kora-lockup-horizontal-paper.svg" width="420" alt="kora, by kafkade">
</picture>

A listener-owned podcast app for iPhone and Mac, by kafkade.

**Status: Apple-first alpha development, not an available Apple app.** This
repository was a Rust terminal music/radio player. Its published CLI history is
preserved; it is no longer the product roadmap.

The alpha targets native SwiftUI apps, reliable podcast playback and downloads,
subscription import/export, an encrypted private library, and opt-in
end-to-end encrypted iCloud continuity. Local listening will not require iCloud
or a kora account. No telemetry, activity sales, or app-inserted sponsored discovery.

## What exists today

- `crates/kora-feed/`: provisional RSS/Atom, OPML and chapter parsers with tests.
  These are not a production-ready library, vault, playback engine or sync system.
- `crates/kora-library/`: the library rules (shows, episodes, refresh, Up Next,
  played state, resume and search) over an in-memory store
  ([spec 004](specs/004-podcast-library/spec.md)).
- `crates/kora-ffi/` and `apple/`: native iPhone and Mac apps over a tested,
  panic-safe Swift/Rust boundary ([spec 002](specs/002-apple-foundation/spec.md)).
  They add shows from their feed address, browse, refresh and remove them; the
  library is held in memory and forgotten when kora closes. They don't save,
  play, download or sync anything yet.
- `crates/kora-trust-lab/`: the trust-design prototype for the encrypted vault,
  keys, merging and sharing ([spec 003](specs/003-trust-design/spec.md)). It is
  development-only and never part of the apps.
- `legacy/cli/`: dormant desktop player, outside the active workspace and releases.
- Product contract, alpha gates and architecture decisions; the library,
  playback, downloads, encrypted storage and iCloud implementation remain to be
  built.
- `brand/`: the approved identity and generated assets. The apps use the
  generated icon; the Icon Composer bundle is still to come (#87).

## Start here

| Document | Purpose |
|---|---|
| [PRODUCT.md](PRODUCT.md) | Audience, priorities, privacy boundaries and non-goals |
| [Alpha contract](docs/release-alpha.md) | Numbered requirements and release evidence |
| [ROADMAP.md](ROADMAP.md) | Milestones, issues and implementation order |
| [ADRs](docs/adr/README.md) | The pivot, code boundaries and trust design |
| [CONTRIBUTING.md](CONTRIBUTING.md) | Current checks and contribution guidance |
| [AGENTS.md](AGENTS.md) | Canonical coding-agent and Git policy |
| [Brand guidelines](brand/brand-guidelines.md) | Approved mark, colours, assets and regeneration |

CarPlay, Apple Watch, advanced speech processing, richer organization, historical
listening-state migration, and a possible CLI companion follow alpha.
Subscription migration is required now; importing old queues or history is not.

## Development

Use current stable Rust, Python 3.11+ and Node.js/npm for Markdown lint. No audio
device, ALSA, Xcode or network service is needed to test the current Rust code
after dependencies have been obtained.

```sh
cargo test --workspace --all-features --locked
python3 scripts/check-boundaries.py
```

The Apple apps need an Apple Silicon Mac with Xcode 26.0 or later:

```sh
python3 scripts/apple.py tools
python3 scripts/apple.py test
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for all checks and for running the apps.
There is deliberately no root executable, Apple distribution path or automated
publishing workflow.

## The name and mark

kora takes its name from the [West African instrument](https://www.metmuseum.org/art/collection/search/501115),
associated with musicians and storytellers. The mark is a listening curve opening
into a fold, with an ember for the voice at its centre: **a voice held within an
unfolding story**. Paper on deep teal gives kora its place in the kafkade family.

## History and licence

[v0.2.0](https://github.com/kafkade/kora/releases/tag/v0.2.0) is a historical
terminal-player prerelease, not an iPhone/Mac app release. The
[terminal roadmap](docs/archive/terminal-roadmap.md) and
[changelog](CHANGELOG.md) retain that history.

Licensed under [AGPL-3.0-only](LICENSE) since 2026-12-26, following kafkade's
[licensing decision](https://github.com/kafkade/kafkade-core/blob/main/docs/licensing.md): anyone who distributes a changed
version must offer its source. The kora name, mark and icon aren't part of the
licence; see the [names policy](TRADEMARKS.md). Releases made before the change,
including v0.2.0, stay available under MIT OR Apache-2.0. Material from
elsewhere keeps its own terms ([THIRD_PARTY.md](THIRD_PARTY.md)). Issues and
ideas are welcome; outside code isn't accepted yet
([why](https://github.com/kafkade/kafkade-core/blob/main/docs/licensing.md#what-it-costs)).
