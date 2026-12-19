# Quickstart: validating the native Apple foundation

How to prove spec 002 works once it is implemented. Commands and outputs are in
[contracts/apple-build.md](contracts/apple-build.md); error categories are in
[data-model.md](data-model.md). Record results in the plan's Verification table.

## Prerequisites

- An Apple Silicon Mac with Xcode 26.0 or later selected
  (`xcode-select -p`). CI uses Xcode 26.6.
- `rustup` (the toolchain in `rust-toolchain.toml` installs on first use) and
  Python 3.11+.
- No Apple developer account is needed for the automated checks.

## Automated checks

From the repository root of a clean clone:

```sh
python3 scripts/apple.py tools
python3 scripts/apple.py test
```

Expected: every step reports success and the command exits 0. The output names
the Swift test counts (KoraKit on the Mac and on the simulator, plus UI tests),
the two unsigned Release builds and the Release checks. The existing root
checks in AGENTS.md still pass, including `cargo deny check` with the UniFFI
licence exceptions.

Negative checks (each must fail with the message shown, then pass again once
undone):

| Change | Expected failure |
| --- | --- |
| Edit any `crates/*/src/*.rs`, then build in Xcode without `apple.py build` | "Rust bindings are stale: run python3 scripts/apple.py build" |
| Make an exported Rust function return a plain value | `apple.py build` names the non-throwing generated function |
| Add `panic = "abort"` to a profile in `Cargo.toml` | `python3 scripts/check-boundaries.py` |
| Add a path dependency on `legacy/cli` to `kora-ffi` | `python3 scripts/check-boundaries.py` (covered by `scripts/test_boundaries.py`) |
| `KORA_BUNDLE_ID=com.kafkade.other python3 scripts/apple.py build` | Bundle identifier rule message |
| Replace one icon in the asset catalog | `apple.py icons --check` |
| Add `print(` to a Swift source | Swift source check |

## Running the apps

1. `python3 scripts/apple.py build`, then open `apple/Kora.xcodeproj`.
2. To run on a device, create `apple/Config/Local.xcconfig` with
   `DEVELOPMENT_TEAM = <your team ID>`. Contributors outside the maintainer's
   team also set `KORA_BUNDLE_ID = dev.<name>.kora`.
3. Run the `Kora` scheme on an iPhone (or simulator) and `KoraMac` on the Mac.

## Manual checks (maintainer evidence)

Record the device, OS version, Xcode version and result for each.

1. **Launch offline (SC-002)**: Turn on airplane mode (iPhone) or turn off
   Wi-Fi (Mac). Launch from cold with a network monitor running (Instruments'
   Network template, or Little Snitch on the Mac). Expected: the empty library
   with the "nothing is saved yet" text, no prompts and zero connections from
   kora.
2. **Identity (FR-003)**: Home Screen and Dock show **kora** with the brand
   icon. On iPhone, switch the Home Screen to dark and tinted.
3. **Accessibility (FR-006)**: VoiceOver reads every control on the empty
   state and the preview screen. Use the largest accessibility text size, dark
   mode and Reduce Motion. On the Mac, reach every control with Tab (Full
   Keyboard Access on) and open the preview with the menu command.
4. **Preview a public feed (Story 4)**: Enter the `https` address of a public
   podcast you choose. Expected: the show title and episodes with locale
   formatted dates and durations. Then try airplane mode, an `http://` address,
   `not a url` and a web page address. Each shows its own message. Do not use a
   private feed address in evidence.
5. **Nothing stored (SC-006)**: After several previews, quit kora and run:

   ```sh
   xcrun simctl get_app_container booted com.kafkade.kora data
   ```

   Inspect `Library/` and `Documents/` under the printed path (and
   `~/Library/Containers/com.kafkade.kora/Data/` on the Mac). Expected: no
   files containing a previewed title or address, and no URL cache:
   `grep -rl "<previewed show title>" <container>` finds nothing.
6. **Relaunch (Story 4, scenario 5)**: Reopen kora. The library is empty.
7. **Baseline (SC-008)**: With Instruments' App Launch template, record cold
   launch time on the iPhone and Mac, and the time from submit to the episode
   list for one feed. Record the numbers only; they are not budgets.
8. **Minimum OS (FR-001, FR-002)**: Install on an iOS 17 device or simulator
   and on macOS 14 if available; otherwise record Blocked with the reason.
9. **CI Pass (SC-007)**: The maintainer pushes a throwaway branch whose Apple
   job fails (for example, a deliberately failing KoraKit test) and opens a
   draft pull request. Expected: **Apple apps** fails and **CI Pass** fails.
   Delete the branch afterwards.
10. **Second machine (SC-001)**: Repeat "Automated checks" in a new macOS user
    account or on another Mac, following only the documentation.
