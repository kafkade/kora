# kora-feed test fixtures

Every fixture here is synthetic. Titles are invented and hosts are
`example.com`, `example.org` or `example.net` only. Never add a real feed
address, private-feed token, personal library or listening history, even
redacted by hand: build a synthetic equivalent instead (N-04).

- `opml/`: subscription exports, and `opml/invalid/` for files that must not import.
- `opml/pocket_casts.opml`: a real Pocket Casts export with every title and
  address replaced by synthetic ones and the layout kept byte for byte;
  `pocket_casts.expected` holds its imported, duplicate and skipped counts.
- `feeds/`: RSS and Atom feeds.
- `refresh/`: before-and-after feed pairs for reconciliation.
