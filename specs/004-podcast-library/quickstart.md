# Quickstart: validating the podcast library

How to prove Stage 1 works once it's implemented. Behaviour is defined in the
[contracts](contracts/library-rules.md). Record results in the plan's Verification
table. Use synthetic or public feeds only; don't record private addresses.

## Prerequisites

As in [spec 002's quickstart](../002-apple-foundation/quickstart.md#prerequisites).

## Automated checks

```sh
cargo test -p kora-library --locked
cargo test -p kora-ffi --all-features --locked
python3 scripts/check-boundaries.py
python3 -m unittest discover -s scripts
python3 scripts/apple.py test
```

Expected: every command exits 0. `apple.py test` ends with the Release checks and the
storage scan, which reports the container path, the number of files read and zero
findings. The other root checks in AGENTS.md still pass.

If the UI tests hang, shut down the simulator and run them again:
`xcrun simctl shutdown "kora tests"`.

Negative checks. Each must fail as shown, then pass once undone:

| Change | Expected failure |
| --- | --- |
| Use `std::fs` in `kora-library` | `check-boundaries.py` names the file |
| Use `UserDefaults` in a Swift source | `apple.py` source check names the file |
| Make a `Library` method return a plain value | `apple.py build` names the method |
| Write a synthetic title into the app's container | The storage scan names the file |

## Manual checks

Run on iPhone and Mac. Record the device, OS and build.

1. **Add and forget** (Story 1): add a public show, check its episodes, close and
   reopen kora. Expected: the notice is visible throughout and the library is empty
   afterwards. Ask someone new to kora what will happen to the show (SC-008).
2. **Real files** (Story 3): import the Pocket Casts fixture through the system
   picker. Its addresses are examples, so every retrieval fails; the 172 shows must
   stay, each with a reason. Export, close, import the export and compare.
3. **Private feed** (Story 3): add a synthetic private address, export with each
   choice, and check the file.
4. **Offline** (Stories 2 and 6): with networking off, launch, refresh and search.
   Expected: a clear refresh message, and search still works.
5. **Network** (SC-005): with a network monitor, launch and search. Expected: no
   connections. Refresh one show. Expected: only its own servers.
6. **Keyboard** (Mac): do every action without a pointer, including reordering.
7. **VoiceOver** (iPhone): build and reorder Up Next, and hear every status.
8. **Appearance**: largest text, dark mode and Reduce Motion on each screen.
9. **Storage** (Mac): quit kora, then scan its container with
   `python3 scripts/trust_scan.py ~/Library/Containers/com.kafkade.kora <file of
   titles used>`. Expected: no findings.
10. **Baseline** (SC-007): run the Debug build's large synthetic library, 200 shows
    and 50,000 episodes. Record the time to open a show and to search, and whether
    scrolling stutters. Label the numbers as a Debug build.

## Stage 2

Added when saving is planned: SC-009 to SC-011.
