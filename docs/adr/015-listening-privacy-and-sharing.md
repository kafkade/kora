# ADR-015: Listening privacy and the share contract

## Status

Accepted 2026-12-25 by the maintainer. Proposed 2026-12-19 with the
[spec 003 plan](../../specs/003-trust-design/plan.md) (spec Story 6 and decision
D6 A).

## Context

The maintainer's guarantee: a listener's history, habits and patterns are never
shared with kafkade or any third party, for any purpose. Listeners still want
to recommend a show or episode to someone.

## Decision

- Listening history, habits, patterns and anything derived from them live only
  in the encrypted vault and are never sent anywhere, for analytics,
  diagnostics, crash reports, recommendations or advertising.
- Sharing is the one deliberate exception, one item at a time through the
  system share sheet: the item's titles and the publisher's public link, plus a
  position as text only when the listener adds it. Never a private feed
  address, a kora identifier, link, tracking parameter, redirect or shortener,
  or anything about other listening. kora sends nothing itself.

## Consequences

- Shares don't reveal that the sender uses kora.
- A publisher's own link may carry the publisher's analytics; kora shares it
  as published and the threat model names that exposure.
- `kora-feed` needs to expose item and channel links before the share screen is
  built (#86).

## Evidence

Host results from `crates/kora-trust-lab` (spec 003 PR 1); the network audit
and device share runs are added when they exist.

- **Share contract** (`share_*`): every case in the contract passes: public
  episode with and without an item link, a show, a private feed with and
  without a public link, the private feed's own address offered as the link,
  a link `kora-feed` flags private, a non-web link, and a position chosen. No
  output contains a private address, a sentinel token or the word "kora". The
  publisher's link, including one with its own analytics redirect, is shared
  byte for byte. Consecutive shares are independent.
- **Harness**: the iOS simulator run hands the share sheet exactly the
  contract's items in all seven harness cases.
- **Source review**: the lab's Rust and Swift sources have no networking but
  CloudKit, no logging, and no writes of listening data outside the vault.

## Alternatives considered

Sharing through a kora web link (rejected: a kora service and identifier);
stripping parameters from publishers' links (rejected: kora would rewrite
third-party links and still couldn't remove redirects reliably).
