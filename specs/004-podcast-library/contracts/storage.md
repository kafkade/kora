# Contract: storage boundary

`LibraryStore` is the only way library data is read or changed
([ADR-017](../../../docs/adr/017-library-core-and-storage-boundary.md)). Names are
planned; the guarantees are the contract.

## Operations

| Operation | Returns |
| --- | --- |
| `shows()` | Every show, with its counts of queued and listened episodes |
| `show(id)` | One show |
| `show_by_address(address)` | The show that has or had an equivalent address |
| `episodes(show)` | A show's episodes, with listening state |
| `episode(id)` | One episode, with listening state |
| `queue()` | Up Next entries in order |
| `search(folded_text, limit)` | Matching shows, matching episodes up to the limit, and the total |
| `counter()` | The last committed counter |
| `commit(batch)` | Success, or an error with nothing applied |

## Guarantees

1. **All or nothing.** After `commit` returns or fails, readers see the whole batch or
   none of it.
2. **Readable at once.** A successful commit is visible to the next read.
3. **Counters only rise.** A batch whose counters don't follow the stored one is
   refused.
4. **Whole references.** A batch can't leave an episode without a show, or listening
   state or an Up Next entry without an episode.
5. **Unique feeds.** Two shows can't share an equivalent current or previous address.
6. **Closed failure.** If the store can't be sure of its contents, every later call
   fails with `Unavailable`. It never presents an empty library instead.
7. **No text in errors.** Errors are categories only.

## Implementations

| Implementation | Stage | Notes |
| --- | --- | --- |
| `MemoryStore` | 1 | Keeps nothing after it's dropped. The only store in the apps |
| Test wrapper that fails or panics on request | 1 | Test code only |
| Encrypted store | 2 | From #82 and `kafkade-core`. Adds saving, unlocking and versions |

No unencrypted saving implementation may exist, including in tests (FR-010).

## Conformance suite

One set of tests, generic over the store, covers each guarantee. `MemoryStore` passes
it in PR 1. The encrypted store must pass the same suite in Stage 2, plus the
reopening and abrupt-stop tests of SC-009 and SC-010.
