# ADR-007: Shared podcast core and a dormant terminal player

## Status

Accepted. Supersedes [ADR-002](002-single-crate-structure.md) for active development.
The workspace boundary is implemented; the Apple/domain/vault components below
remain planned.

## Context

RSS/OPML/chapter parsing is reusable, but it was coupled to blocking HTTP, desktop
Track conversion and plaintext state. The desktop controller also imports CPAL,
DSP and music-oriented features. It is not a suitable native-app boundary.

## Decision

Use a Cargo workspace with the small, non-publishable `crates/kora-feed` library.
It accepts supplied bytes/strings and contains parsing, source metadata and
chapter helpers only. `ParsedFeed`, `ParsedEpisode` and `OpmlEntry` are provisional
outputs, **not** stable identities or the future persisted library schema.
They contain no positions, played state or downloaded paths.

The independent `legacy/cli` package retains its original serializable
`PodcastFeed`, `PodcastEpisode` and `PodcastState`, HTTP/TOML and Track adapters.
It maps parsed outputs into those legacy types. OPML export consumes `OpmlEntry`.
Optional chapter serde derives preserve old TOML compatibility without making
the active default feature set a legacy persistence schema. There is one shared
parser implementation, not separate Apple/terminal XML logic.

Move all music/radio, TUI, CPAL/Symphonia/DSP, IPC, daemon and desktop controls into
legacy. It has its own workspace/ignored lock and target directory, `publish =
false`, and is excluded from root commands. Freeze legacy dependencies outside
active Dependabot and alpha CI. Compatibility is best-effort, not an alpha gate:
v0.2.0 remains the last published CLI. The relocation was checked with
`cargo check --manifest-path legacy/cli/Cargo.toml`; that does not promise future
shared-parser API compatibility.

The active graph guard checks allowed direct dependencies, package publication,
workspace membership and absence of resolved paths under legacy. All active
packages have `publish = false`. Archive the old workflow and release helper
outside runnable workflow paths; never execute or restore them.

## Apple boundary to build

- SwiftUI provides native iPhone/macOS interfaces using platform conventions.
- Rust owns shared podcast rules, durable-state logic, encryption and sync
  reconciliation, introduced through useful tested vertical slices.
- Swift owns AVFoundation playback, Apple lifecycle/media integration, Keychain
  adapters and CloudKit/background transport scheduling.
- The first Apple-shell issue must choose/test a panic-safe generated binding
  boundary and supported deployment versions. No unused FFI/storage framework
  is added to pretend that this work exists.
- Start with native playback, not the legacy callback/DSP pipeline. Verify
  speech-friendly rate, seeking, memory, routes and locked/background playback.

## Consequences

Root CI validates portable parsing and boundaries without audio devices or CLI
artifacts, preserving **CI Pass**. This is not Apple release validation: real
native jobs must be added when targets exist and included in that aggregate.

The [parser limitations](../../crates/kora-feed/README.md) are explicit alpha
work: real OPML, identity/reconciliation and chapter correctness precede a durable
library. No copied parser state becomes the vault by accident.

The existing registry secret remains untouched and unused. The owner should review
revoking the unused publishing credential at its issuer, then remove its IaC
reference in a separate reviewed change. Do not read the value or delete it via
an incidental infrastructure apply.
