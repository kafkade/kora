# Quickstart: validating feed and subscription portability

How to prove each story works once it's implemented. Details are in
[data-model.md](data-model.md) and [contracts/](contracts/). Results are
recorded in the plan's Verification table.

## Prerequisites

- Current stable Rust (edition 2024), as in [CONTRIBUTING.md](../../CONTRIBUTING.md).
- No network access, audio device or Apple tooling is needed: everything runs
  in `crates/kora-feed`.
- Fixtures under `crates/kora-feed/tests/fixtures/` contain only synthetic data
  and `example.*` hosts.

## Story 1: Import (P1)

```sh
cargo test -p kora-feed --locked --test opml_import
```

Expected:

- Each format fixture (single-line, attributes on separate lines, nested,
  entities, duplicates, Overcast-shaped) produces the imported, duplicate and
  skipped lists recorded beside it.
- Every malformed fixture (non-XML, HTML, JSON, truncated, wrong root) returns
  an error.
- The generated 5,000-outline export imports every entry.
- The Pocket Casts fixture test is ignored until the maintainer adds the
  sanitized export. Then it runs with the same command.

## Story 2: Export (P2)

```sh
cargo test -p kora-feed --locked --test opml_export --test address
```

Expected:

- The private-address table flags exactly the listed rows.
- The export preview names the private entries.
- Leave-out output contains none of their addresses.
- Include output round-trips through import with identical titles and
  addresses.

## Story 3: Add a show and read episodes (P3)

```sh
cargo test -p kora-feed --locked --test address --test feed_read
```

Expected:

- Entered-address rows produce the listed canonical form or rejection reason.
- RSS and Atom fixtures list only audio episodes, each with its own chapters
  in time order.
- A count-mismatch fixture yields no chapters rather than wrong ones.
- Malformed feeds return `FeedError` with no address in the error's `Debug` or
  `Display` output.

## Story 4: Identity (P4)

```sh
cargo test -p kora-feed --locked --test reconcile
```

Expected:

- Each before-and-after fixture pair (changed enclosure, edited title,
  reordering, no GUIDs, duplicate GUIDs, removed episode, `new-feed-url`)
  produces the recorded matched, new and missing sets.
- There are no duplicate episodes, and every episode with a stable publisher
  ID keeps its `EpisodeId`.

## Whole change

Run the repository checks from [AGENTS.md](../../AGENTS.md), "Changes and
checks", including `python3 scripts/check-boundaries.py` after the allowlist
change. For information only, also run:

```sh
cargo check --manifest-path legacy/cli/Cargo.toml
```

A failure there is expected and is recorded, not fixed
([research R8](research.md#r8-legacy-terminal-player)).
