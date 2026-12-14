# Contract: OPML read and write

## Reading (any OPML 1.0 or 2.0 producer)

- **Encoding**: UTF-8 by default. A byte-order mark or declared encoding is
  honoured. Undecodable bytes are `OpmlError::Encoding`.
- **Root**: must be `opml`, case-insensitive, containing a `body`. Anything
  else is `OpmlError::NotOpml`. Input that isn't XML is `NotXml`. Input that
  ends before the root closes is `Truncated`.
- **Layout**: whitespace, line breaks, attribute order and quote style are
  irrelevant.
- **Outlines**: walked depth-first in document order at any nesting depth.
- **Entry outline**: has an `xmlUrl` attribute or `type="rss"`. Attribute names
  and the `type` value are compared case-insensitively.
- **Title**: `text`, else `title`, else `"Untitled show"`. Entities are decoded
  exactly once: named, `&#NN;` and `&#xHH;`. An undefined entity makes the file
  `NotXml`.
- **Everything else** (folders, episode outlines, `link` outlines, `head`
  metadata) is ignored and not reported.

## Writing

```xml
<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0">
  <head><title>kora subscriptions</title></head>
  <body>
    <outline type="rss" text="TITLE" xmlUrl="CANONICAL_ADDRESS"/>
  </body>
</opml>
```

- One outline per exported entry, in input order, with no folders. Output is
  deterministic, with no timestamp.
- Attribute values escape `&`, `<`, `>`, `"` and characters below U+0020 as
  numeric references, so newlines and tabs in titles survive a round trip.
- Private entries are written only with `PrivateFeeds::Include`.
