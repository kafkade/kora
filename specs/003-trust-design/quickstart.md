# Quickstart: validating the trust design

How to prove spec 003 once implemented. Record each result in the plan's
Verification table. Synthetic data only; never use a real library, feed or key.

## Prerequisites

- Everything in [spec 002's quickstart](../002-apple-foundation/quickstart.md).
- For device and iCloud steps: the maintainer's paid Apple Developer team in
  `apple/Config/Local.xcconfig`, the iCloud capability with container
  `iCloud.com.kafkade.kora` (development), a physical iPhone and Mac signed into
  the maintainer's Apple account with iCloud Keychain on. Until these exist,
  those rows are **Blocked**.

## Host checks (any machine)

```sh
cargo test -p kora-trust-lab --locked
python3 scripts/check-boundaries.py
python3 -m unittest discover -s scripts
```

Expected: the vault, keys, envelope, share and scan tests pass; the merge
simulator reports at least 10,000 runs with 0 failures (and prints the seed of
any failure); the guard confirms no shipped package depends on the lab.

## Apple checks (Apple Silicon Mac)

```sh
python3 scripts/apple.py test
python3 scripts/apple.py lab
```

Expected: all spec 002 checks still pass; the `KoraTrustLab` simulator build
succeeds; the Release apps contain no `kora_trust_lab` symbols.

## Device experiments (maintainer)

Run the `KoraTrustLab` scheme on the iPhone and Mac. For each experiment in
[contracts/trust-lab.md](contracts/trust-lab.md):

1. **Sentinel session (SC-002)**: run the scripted session, trigger the
   simulated crash, relaunch, then export the container (Xcode > Devices and
   Simulators > the app > Download Container) and run
   `python3 scripts/trust_scan.py <container> specs/003-trust-design/sentinels.txt`.
   Expected: 0 matches.
2. **Key failures (SC-003)**: run each case. Expected: `unavailable` or
   `damaged`, never a new vault; ciphertext hash unchanged.
3. **Locked playback (SC-007)**: for each protection level, start playback,
   lock the iPhone for 5 minutes, unlock and read the tick log.
4. **Lifecycle walk-through (SC-005)**: follow every row of
   [contracts/key-lifecycle.md](contracts/key-lifecycle.md); record expected
   vs observed. Sign-out, account switch and device removal from the Apple
   account are done on the maintainer's own devices and restored afterwards.
5. **Records (SC-006)**: after normal use and after "delete cloud data",
   inspect the zone in the lab's record dump and in the CloudKit Console.
   Expected: no sentinel in any visible field.
6. **Shares (SC-009)**: run every share case; the lab shows the exact items
   handed to the share sheet.
7. **Network audit (SC-010)**: with a network monitor running, use the lab's
   full session. Expected destinations: CloudKit only (plus the synthetic
   local feed fixtures, which make no network request).

## Documents

- Review `docs/trust/threat-model.md` against FR-001 to FR-003 and FR-028
  (SC-001).
- Review ADR-011 to ADR-015 and the ADR-008 update (SC-008).
