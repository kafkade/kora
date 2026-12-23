# kora trust lab

A development-only harness for [spec 003](../../specs/003-trust-design/spec.md):
it runs the vault, Keychain, data protection, sharing and iCloud experiments
on a real iPhone and Mac. It is not product UI and never ships: it links only
[`kora-trust-lab`](../../crates/kora-trust-lab/README.md), never `kora-ffi`,
and `python3 scripts/apple.py test` checks that the Release apps contain none
of its code. Use synthetic data only.

## Build and run

```sh
python3 scripts/apple.py lab
open apple/TrustLab/KoraTrustLab.xcodeproj
```

Run the `KoraTrustLab` scheme on an iPhone, or `KoraTrustLabMac` on a Mac. A
device run needs your team in the ignored `apple/Config/Local.xcconfig`
(`DEVELOPMENT_TEAM = …`); the bundle ID is `$(KORA_BUNDLE_ID).trustlab`.

The iCloud experiments need the maintainer's paid team and the container
`iCloud.com.kafkade.kora`. Once both exist, add `KORA_LAB_CLOUD = icloud` to
`Local.xcconfig`; until then the lab builds without the iCloud entitlement
and those experiments say they are blocked.

## Launch arguments

Both work without UI automation, on a device or the simulator:

- `--simulate-crash`: writes the sentinel session, leaves the vault
  mid-transaction and quits.
- `--full-session`: runs every automated experiment and writes the report to
  `Documents/lab-report.txt` in the app's container.

```sh
xcrun simctl launch <device> com.kafkade.kora.trustlab --simulate-crash
xcrun simctl launch <device> com.kafkade.kora.trustlab --full-session
python3 scripts/trust_scan.py "$(xcrun simctl get_app_container <device> com.kafkade.kora.trustlab data)" specs/003-trust-design/sentinels.txt
```

## Experiments

The procedures and expected results are in the
[quickstart](../../specs/003-trust-design/quickstart.md); record results in the
spec 003 plan's Verification table. Locked playback runs only on a physical
iPhone with a passcode, because the simulator has no data protection.

## Synthetic audio

`Resources/silence-60s.m4a` is one minute of generated silence, looped during
locked playback. It was made with the Python standard library and `afconvert`:

```sh
python3 -c "import wave; w = wave.open('silence.wav', 'wb'); w.setnchannels(1); w.setsampwidth(2); w.setframerate(8000); w.writeframes(bytes(2 * 8000 * 60)); w.close()"
afconvert -f m4af -d aac -b 16000 silence.wav silence-60s.m4a
```
