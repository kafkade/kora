# Contract: sharing (Story 6, FR-024 to FR-028)

What a share may contain, and nothing else. Built by a pure function in the
lab crate; the app hands the result to the system share sheet.

## Input

The episode's or show's source metadata (titles, the publisher's item or
channel link, the feed address's privacy flag) and the listener's per-share
choice `include_position` (default `false`) with the current position.

## Output

| Field | Rule |
| --- | --- |
| Show title | Always |
| Episode title | When sharing an episode |
| Public link | The publisher's item link for an episode, else the channel link; included only if `kora-feed`'s privacy rules don't flag it. Never the feed address of a private feed. Shared exactly as published: kora adds and removes nothing |
| Position | Only if `include_position`; as text, for example "at 12:34", never as a URL parameter |

Rendered as plain text plus, when present, one URL item for the share sheet.

## Never included (FR-026)

- A private feed address, or any credential.
- A kora identifier, kora link, tracking parameter, redirect or shortener.
- Device, account, app version or locale detail.
- Anything about other shows, the queue, history or earlier shares.

## Cases checked (SC-009)

| Case | Expected |
| --- | --- |
| Public episode with item link | Show title, episode title, item link |
| Public episode without item link | Show title, episode title, channel link |
| Show | Show title, channel link |
| Episode from a private feed, public website link | Titles and the website link; never the feed address |
| Episode from a private feed, no public link | Titles only, and the app says no public link exists |
| Any case with position chosen | Adds the position text only |
| Link flagged private by `kora-feed` rules | Link omitted |

## Storage and transmission (FR-027)

kora sends nothing itself; the share sheet's destination is the listener's
choice. A share is not logged. Any future "recently shared" list would live
only in the vault.
