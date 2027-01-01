# Quickstart: validating the move to kafkade-core v0.4.0

Use the maintainer's test libraries and synthetic fixtures only. Record results
in the plan's Verification table.

## Automated checks

```sh
cargo fmt --all -- --check
cargo test --workspace --no-default-features --locked
cargo test --workspace --all-features --locked
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --workspace --all-features --locked
python3 scripts/check-boundaries.py
python3 -m unittest discover -s scripts
python3 scripts/apple.py test   # Apple Silicon Mac, Xcode 26+
cargo deny check
npx --no-install markdownlint-cli2@0.24.2
```

Expected: every command exits 0. `apple.py test` ends with "All Apple checks
passed.", after the stopped-write sequence and the storage scans; every launch in
the UI tests passes the folder check with the lease's file present.

Before running the Apple UI tests, check `ps` for other projects' `xcodebuild`
runs.

## Negative checks

| Change | Expected failure |
| --- | --- |
| Hold the library's lease exclusively from a second process for longer than 5 s, then open | `Busy`, nothing changed (`tests/busy.rs`) |
| Sort `library.db.lease` as an unexpected name | The launch tests' lease row fails (row A7) |
| Decide B11 by inspecting again instead of `opened.header` | The one-open rollback test fails (it counts opens) |
| Put the per-sheet cover back and remove the root cover | `CoverTests` fails on the alert case |

## Manual checks (D5 A: only what v0.4.0 changes)

Run on an iPhone and a Mac. Record the device, OS and build.

1. **Upgrade** (SC-001): with a v0.3.0 build, add at least 20 shows with 1,000
   episodes, queue 10 and mark some played. Install the v0.4.0 build and
   compare everything. On the iPhone, open kora a second time: it opens with no
   refusal, so the folder check passed with `library.db.lease` present (on a
   device it requires the protection class on every file). Record it.
2. **Refusals** (SC-002): run spec 006's Manual 6 refusal cases on the v0.4.0
   build; each message, action and file is as on v0.3.0.
3. **Busy** (SC-004, Mac): open kora twice; the second reports busy each time.
4. **Cover** (SC-005, iPhone): with the Library, a sheet and the "Remove
   [show]?" confirmation showing in turn, open the app switcher. Only kora's
   name shows, and the confirmation is still there on return.
5. **Going back** (D1 trade-off, Mac): open a library with the v0.4.0 build,
   then with the v0.3.0 build; it is refused as unexpected files, unchanged.
