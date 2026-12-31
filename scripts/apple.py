#!/usr/bin/env python3
"""Build and check kora's Apple apps.

The contract is specs/002-apple-foundation/contracts/apple-build.md. Standard
library only, and compatible with the macOS system Python (3.9), because the
Xcode "Check Rust bindings" phase runs `stamp --check` with it.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import plistlib
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
APPLE = ROOT / "apple"
KORAKIT = APPLE / "KoraKit"
GENERATED_SWIFT = KORAKIT / "Sources/KoraKit/Generated"
GENERATED_FFI = KORAKIT / "Sources/KoraFFI"
TEST_FIXTURES = KORAKIT / "Tests/KoraKitTests/Fixtures"
FEED_FIXTURES = ROOT / "crates/kora-feed/tests/fixtures/feeds"
APP_ICONS = APPLE / "Shared/Assets.xcassets/AppIcon.appiconset"
BRAND_ICONS = ROOT / "brand/assets/app-icon"
PROJECT_SPEC = APPLE / "project.yml"
PROJECT = APPLE / "Kora.xcodeproj"
LOCAL_XCCONFIG = APPLE / "Config/Local.xcconfig"
TARGET = ROOT / "target"
FFI_OUT = TARGET / "apple-ffi"
STAMP = FFI_OUT / "bindings.stamp"
DERIVED = TARGET / "apple-derived"
RESULTS = TARGET / "apple-results"
TOOLS = TARGET / "tools"
# The spec 003 trust-design harness: development-only, never in a Release app.
LAB = APPLE / "TrustLab"
LAB_KIT = LAB / "LabKit"
LAB_GENERATED_SWIFT = LAB_KIT / "Sources/KoraTrustLabKit/Generated"
LAB_GENERATED_FFI = LAB_KIT / "Sources/KoraTrustLabFFI"
LAB_SPEC = LAB / "project.yml"
LAB_PROJECT = LAB / "KoraTrustLab.xcodeproj"
LAB_OUT = TARGET / "apple-lab"
# Names that appear in any binary linking the lab (FR-023).
LAB_SYMBOLS = (b"kora_trust_lab", b"KoraTrustLabKit")
# The Debug-only UI test support (spec 004 research R12): its launch argument
# appears in a Debug app and must never appear in a Release one.
UI_TEST_SUPPORT = KORAKIT / "Sources/KoraKit/UITestSupport.swift"
UI_TEST_MARKER = b"--kora-ui-test-support"
DEBUG_APP = DERIVED / "ios-test/Build/Products/Debug-iphonesimulator/kora.app"
# kora-library's test-only fault (spec 004 plan, Revision 2): its panic message
# exists only when the feature is on, which no app build may do.
LIBRARY_FAULT_SOURCE = ROOT / "crates/kora-library/src/memory.rs"
LIBRARY_FAULT_MARKER = b"injected fault while committing"
# Synthetic titles, addresses and searches the UI tests use; the storage scan
# looks for them in the app's container afterwards (spec 004 SC-003).
SENTINELS = APPLE / "KoraUITests/sentinels.txt"
TRUST_SCAN = ROOT / "scripts/trust_scan.py"
# The Debug UI test fixture's made-up key, which kafkade-scan looks for in the
# app's container (spec 006 contracts/shared-checks.md § In the apps).
SECRETS = APPLE / "KoraUITests/secrets.txt"
# kafkade-scan's markers: it takes only 12 or more ASCII letters or digits.
MARKERS = APPLE / "KoraUITests/markers.txt"
# kafkade-core's container scanner, from the tag the workspace takes.
KAFKADE_CORE = "https://github.com/kafkade/kafkade-core"
KAFKADE_SCAN_ROOT = TOOLS / "kafkade-scan"
KAFKADE_SCAN = KAFKADE_SCAN_ROOT / "bin/kafkade-scan"
# Every sheet in apple/Shared goes through KoraSheet, which covers it on
# iPhone while kora isn't active (spec 006 FR-015).
SHARED = APPLE / "Shared"
KORA_SHEET = "KoraSheet.swift"
RAW_PRESENTATIONS = [
    ("sheet", re.compile(r"(?<![\w])sheet\(")),
    ("fullScreenCover", re.compile(r"(?<![\w])fullScreenCover\(")),
]
# What a build of kora-ffi may not resolve (spec 006 research R19): OpenSSL,
# the in-memory backend, and, in Release, the UI test write rendezvous.
FORBIDDEN_FEATURES = ("bundled-sqlcipher-vendored-openssl", "memory-backend")
RELEASE_ONLY_FORBIDDEN_FEATURES = ("write-rendezvous",)
FORBIDDEN_CRATES = ("openssl-sys", "openssl-src", "kafkade-testkit")
LINK_INPUTS = FFI_OUT / "link-inputs.json"
# Names no final app may contain: OpenSSL, kafkade's test code, and the
# Debug UI test fixture.
FORBIDDEN_SYMBOLS = (b"OPENSSL_init", b"EVP_CIPHER_CTX_new", b"KeychainDouble",
                     b"kafkade_testkit", b"--kora-ui-test-reset", b"kora-uitest",
                     b"kora.library.uitest", b"MemoryStore", b"--kora-ui-test-offline",
                     b"--kora-ui-test-remove-key", b"--kora-ui-test-arm-pause")
# Names of kora-ffi's memory backend, which no app may contain, Debug or
# Release (spec 006 FR-009): the exported in-memory constructor and the
# Rust-only one `memory-backend` builds. Debug apps aren't dead-stripped, so
# they still hold kora-library's own MemoryStore; only Release is checked for it.
MEMORY_BACKEND_SYMBOLS = (b"inMemory", b"memory_with_ids")

XCODEGEN_VERSION = "2.49.1"
XCODEGEN_URL = (
    f"https://github.com/yonaskolb/XcodeGen/releases/download/{XCODEGEN_VERSION}/xcodegen.zip"
)
XCODEGEN_SHA256 = "85a9fc411a8d0c1679093b9cd56f6cc4d6b360758eb8a0819cc730e10730f63b"
XCODEGEN = TOOLS / "xcodegen/bin/xcodegen"

PERMANENT_BUNDLE_ID = "com.kafkade.kora"
MIN_XCODE = (26, 0)
MIN_OS = {"ios": "17.0", "macos": "14.0"}
SENTINEL = b"kora:fault-injection:panic"
STALE = "Rust bindings are stale: run python3 scripts/apple.py build"
SIMULATOR_NAME = "kora tests"
SIMULATOR_TYPES = ("iPhone 17 Pro", "iPhone 17", "iPhone 16 Pro")

# Platform directory → Rust target triple (arm64 only; ADR-010).
RUST_TARGETS = {
    "macos": "aarch64-apple-darwin",
    "ios-simulator": "aarch64-apple-ios-sim",
    "ios-device": "aarch64-apple-ios",
}
# Variant → cargo flags and profile directory. Debug carries the fault
# injection sentinel; Release never does (research R3).
VARIANTS = {
    "debug": (["--features", "fault-injection"], "debug"),
    "release": (["--release"], "release"),
}
FORBIDDEN_SWIFT = [
    ("print(", re.compile(r"(?<![\w.])print\(")),
    ("debugPrint(", re.compile(r"(?<![\w.])debugPrint\(")),
    ("NSLog", re.compile(r"\bNSLog\b")),
    ("os_log", re.compile(r"\bos_log\b")),
    ("Logger(", re.compile(r"(?<![\w.])Logger\(")),
    ("NSAllowsArbitraryLoads", re.compile(r"NSAllowsArbitraryLoads")),
]
# Ways to keep library content on the device: preferences, saved scene state,
# user activities, system search and Apple's storage frameworks (spec 004
# FR-009, research R11). Checked in kora's app sources, not the trust lab's.
FORBIDDEN_STORAGE = [
    ("UserDefaults", re.compile(r"\bUserDefaults\b")),
    ("@AppStorage", re.compile(r"@AppStorage\b")),
    ("@SceneStorage", re.compile(r"@SceneStorage\b")),
    ("NSUserActivity", re.compile(r"\bNSUserActivity\b")),
    ("user activity", re.compile(r"\.(?:userActivity|onContinueUserActivity)\s*\(")),
    ("Core Spotlight", re.compile(r"\bCoreSpotlight\b|\bCSSearchable\w*")),
    ("SwiftData", re.compile(r"\bSwiftData\b|@Model\b")),
    ("Core Data", re.compile(r"\bCoreData\b|\bNSPersistent\w*|\bNSManagedObject\w*")),
    ("SQLite", re.compile(r"\bSQLite3?\b|\bsqlite3_\w+")),
    ("CloudKit", re.compile(r"\bCloudKit\b|\bCKContainer\b")),
    ("NSUbiquitousKeyValueStore", re.compile(r"\bNSUbiquitousKeyValueStore\b")),
    ("NSKeyedArchiver", re.compile(r"\bNSKeyedArchiver\b")),
]
# Spec 004's notice that nothing is saved; spec 006 FR-005 retired it once the
# apps save.
RETIRED_NOTICE = [
    ("Nothing is saved yet", re.compile(r"Nothing is saved yet", re.IGNORECASE)),
    ("forgets your library", re.compile(r"forgets your library", re.IGNORECASE)),
]
BUNDLE_ID = re.compile(r"^[A-Za-z0-9-]+(\.[A-Za-z0-9-]+)+$")


class Failure(Exception):
    """A check or step failed; the message says what to do."""


# Pure policy functions (tested in scripts/test_apple.py).


def bundle_id_allowed(value: str) -> bool:
    """com.kafkade.kora, or any well-formed identifier outside com.kafkade. (ADR-010)."""
    if not BUNDLE_ID.match(value or ""):
        return False
    return value == PERMANENT_BUNDLE_ID or not value.startswith("com.kafkade.")


def read_bundle_id(env: dict, local_xcconfig: str | None) -> str:
    if env.get("KORA_BUNDLE_ID"):
        return env["KORA_BUNDLE_ID"]
    if local_xcconfig:
        match = re.search(r"^\s*KORA_BUNDLE_ID\s*=\s*([^\s/]+)", local_xcconfig, re.M)
        if match:
            return match.group(1)
    return PERMANENT_BUNDLE_ID


def stamp_inputs(root: Path) -> list:
    files = [root / "Cargo.toml", root / "Cargo.lock"]
    files += root.glob("crates/*/Cargo.toml")
    files += root.glob("crates/*/uniffi.toml")
    files += root.glob("crates/*/src/**/*.rs")
    return sorted({path for path in files if path.is_file()},
                  key=lambda path: path.relative_to(root).as_posix())


def stamp_hash(root: Path) -> str:
    """Hash of every Rust input to the library and its bindings."""
    digest = hashlib.sha256()
    for path in stamp_inputs(root):
        digest.update(path.relative_to(root).as_posix().encode() + b"\0")
        digest.update(path.read_bytes() + b"\0")
    return digest.hexdigest()


def nonthrowing_exports(swift: str, objects: bool = True) -> list:
    """Generated exports that can't throw: a Rust panic in them would crash the
    app, because UniFFI calls them with `try!` (research R1). Covers top-level
    functions and, with `objects`, a generated class's methods (`open func`) and
    constructors (`convenience init`, `static func`), which UniFFI writes
    unindented (spec 004 research R3). The trust lab, which never ships, is
    checked for top-level functions only, as spec 003 accepted it."""
    names = []
    pattern = re.compile(
        r"^(?:@\w+\s+)*(?:public (static )?func (\w+)|open func (\w+)"
        r"|public (convenience) init)\s*\((.*?)\)\s*(async\s+)?(throws)?",
        re.M | re.S,
    )
    for match in pattern.finditer(swift):
        top_level = match.group(2) and not match.group(1)
        if not objects and not top_level:
            continue
        name = match.group(2) or match.group(3) or "init"
        # UniFFI's own converters and initialization helpers, not exports.
        if name.startswith(("FfiConverter", "uniffi")):
            continue
        if not match.group(7):
            names.append(name)
    return names


def forbidden_swift(source: str) -> list:
    return [name for name, pattern in FORBIDDEN_SWIFT if pattern.search(source)]


def retired_notice(source: str) -> list:
    return [name for name, pattern in RETIRED_NOTICE if pattern.search(source)]


def forbidden_storage(source: str) -> list:
    return [name for name, pattern in FORBIDDEN_STORAGE if pattern.search(source)]


def raw_presentations(source: str) -> list:
    """Sheets and full-screen covers presented without KoraSheet."""
    return [name for name, pattern in RAW_PRESENTATIONS if pattern.search(source)]


def raw_presentation_problems(shared: Path) -> list:
    problems = []
    for path in sorted(shared.rglob("*.swift")):
        if path.name == KORA_SHEET:
            continue
        for name in raw_presentations(path.read_text(errors="replace")):
            problems.append(f"{path.relative_to(shared).as_posix()}: {name}")
    return problems


def kafkade_tag(cargo_toml: str):
    """The kafkade-core tag the workspace takes kafkade-testkit from."""
    match = re.search(r'^kafkade-testkit\s*=\s*\{[^}\n]*\btag\s*=\s*"([^"]+)"', cargo_toml,
                      re.M)
    return match.group(1) if match else None


def marker_problems(text: str) -> list:
    """Markers kafkade-scan would reject: it takes 12 or more ASCII letters or digits."""
    return [line for line in secret_lines(text) if not re.fullmatch(r"[A-Za-z0-9]{12,}", line)]


def secret_lines(text: str) -> list:
    """kafkade-scan's secrets: lines that aren't blank or comments."""
    return [line.strip() for line in text.splitlines()
            if line.strip() and not line.strip().startswith("#")]


def feature_problems(tree: str, release: bool) -> list:
    """Forbidden features and crates in `cargo tree -e normal,build,features`."""
    forbidden = FORBIDDEN_FEATURES + (RELEASE_ONLY_FORBIDDEN_FEATURES if release else ())
    problems = [f"feature {feature}" for feature in forbidden
                if re.search(rf'feature "{re.escape(feature)}"', tree)]
    problems += [f"crate {crate}" for crate in FORBIDDEN_CRATES
                 if re.search(rf"(?:^|[\s─])({re.escape(crate)}) v\d", tree, re.M)]
    return problems


def linked_libraries(messages: str) -> list:
    """`linked_libs` of every build script in `cargo build --message-format=json`."""
    libraries = []
    for line in messages.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if isinstance(message, dict) and message.get("reason") == "build-script-executed":
            libraries += message.get("linked_libs", [])
    return libraries


def link_problems(libraries: list) -> list:
    """SQLCipher must link Apple's Security framework, never OpenSSL."""
    problems = []
    if "framework=Security" not in libraries:
        problems.append("no link input names the Security framework")
    for library in libraries:
        name = library.split("=", 1)[-1]
        if name.removeprefix("lib") in ("ssl", "crypto"):
            problems.append(f"links {library}")
    return problems


def package_problems(package_swift: str) -> list:
    """KoraKitProbe is never a product, and KafkadeTestSupport reaches tests only."""
    problems = []
    products = re.search(r"products:\s*\[(.*?)\],\s*\n", package_swift, re.S)
    if products is None or "KoraKitProbe" in products.group(1):
        problems.append("KoraKitProbe is a product")
    if "KafkadeTestSupport" in package_swift.split(".testTarget(")[0]:
        problems.append("KafkadeTestSupport reaches a target that isn't a test")
    return problems


def symbol_problems(data: bytes) -> list:
    return [marker.decode() for marker in FORBIDDEN_SYMBOLS if marker in data]


def memory_backend_problems(data: bytes) -> list:
    return [marker.decode() for marker in MEMORY_BACKEND_SYMBOLS if marker in data]


def bundle_contains(root: Path, marker: bytes) -> bool:
    """Whether any file in an app bundle contains `marker`."""
    return any(marker in path.read_bytes() for path in sorted(root.rglob("*"))
               if path.is_file() and not path.is_symlink())


def xcode_version(output: str | None):
    match = re.search(r"Xcode (\d+)\.(\d+)(?:\.(\d+))?", output or "")
    if not match:
        return None
    return tuple(int(part) for part in match.groups() if part is not None)


def prerequisite_problems(system, machine, xcode, ci_xcode, xcodegen) -> list:
    problems = []
    if system != "Darwin" or machine != "arm64":
        problems.append(
            f"Apple builds need an Apple Silicon Mac; this is {system} {machine}."
        )
    version = xcode_version(xcode)
    if version is None:
        problems.append(
            "Xcode was not found: install Xcode 26.0 or later and select it with "
            "`sudo xcode-select --switch /Applications/Xcode.app` (or set DEVELOPER_DIR)."
        )
    else:
        shown = ".".join(str(part) for part in version)
        if version[:2] < MIN_XCODE:
            problems.append(
                f"Xcode {shown} is too old: kora needs Xcode 26.0 or later; select a newer "
                "one with xcode-select or DEVELOPER_DIR."
            )
        elif ci_xcode and shown != ci_xcode:
            problems.append(
                f"CI requires Xcode {ci_xcode} but found Xcode {shown}: set DEVELOPER_DIR "
                "to the pinned installation."
            )
    expected = f"Version: {XCODEGEN_VERSION}"
    if xcodegen is None:
        problems.append(
            f"XcodeGen {XCODEGEN_VERSION} is missing: run python3 scripts/apple.py tools."
        )
    elif xcodegen.strip() != expected:
        problems.append(
            f"XcodeGen {XCODEGEN_VERSION} is required (found {xcodegen.strip()!r}): "
            "run python3 scripts/apple.py tools."
        )
    return problems


def sha256_matches(path: Path, expected: str) -> bool:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest() == expected


def contains_sentinel(path: Path) -> bool:
    return SENTINEL in path.read_bytes()


def lab_symbols(data: bytes) -> list:
    """Trust-lab names found in a binary; a Release app must have none."""
    return [symbol.decode() for symbol in LAB_SYMBOLS if symbol in data]


def minimum_os(load_commands: str) -> set:
    """`minos` values from `otool -l` output."""
    return set(re.findall(r"^\s*minos\s+([\d.]+)", load_commands, re.M))


def newer_than(version: str, minimum: str) -> bool:
    def parts(value):
        return tuple(int(part) for part in value.split("."))
    return parts(version) > parts(minimum)


def display_name(info_plist: bytes):
    return plistlib.loads(info_plist).get("CFBundleDisplayName")


# Effects.


def step(message: str) -> None:
    print(f"==> {message}", flush=True)


def run(command, cwd: Path = ROOT, env=None, capture: bool = False) -> str:
    command = [str(part) for part in command]
    result = subprocess.run(command, cwd=cwd, env=env, text=True,
                            capture_output=capture)
    if result.returncode:
        detail = (result.stderr or "").strip()[-2000:] if capture else ""
        raise Failure(f"`{' '.join(command[:3])} …` failed with status "
                      f"{result.returncode}{': ' + detail if detail else ''}")
    return result.stdout if capture else ""


def probe(command) -> str | None:
    try:
        result = subprocess.run(command, text=True, capture_output=True)
    except OSError:
        return None
    return result.stdout if result.returncode == 0 else None


def bundle_id() -> str:
    local = LOCAL_XCCONFIG.read_text() if LOCAL_XCCONFIG.is_file() else None
    value = read_bundle_id(os.environ, local)
    if not bundle_id_allowed(value):
        raise Failure(
            f"KORA_BUNDLE_ID {value!r} is not allowed: use com.kafkade.kora (maintainer) "
            "or your own reverse-DNS identifier outside com.kafkade., such as "
            "dev.<name>.kora (ADR-010)."
        )
    return value


def check_prerequisites() -> None:
    xcodegen = probe([str(XCODEGEN), "--version"]) if XCODEGEN.is_file() else None
    problems = prerequisite_problems(
        platform.system(), platform.machine(), probe(["xcodebuild", "-version"]),
        os.environ.get("KORA_CI_XCODE"), xcodegen,
    )
    if problems:
        raise Failure("missing prerequisites:\n  - " + "\n  - ".join(problems))


def command_tools(_args) -> None:
    if XCODEGEN.is_file() and (probe([str(XCODEGEN), "--version"]) or "").strip() == \
            f"Version: {XCODEGEN_VERSION}":
        print(f"XcodeGen {XCODEGEN_VERSION}: {XCODEGEN}")
        return
    step(f"Downloading XcodeGen {XCODEGEN_VERSION}")
    TOOLS.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory() as directory:
        archive = Path(directory) / "xcodegen.zip"
        with urllib.request.urlopen(XCODEGEN_URL, timeout=120) as response:
            archive.write_bytes(response.read())
        if not sha256_matches(archive, XCODEGEN_SHA256):
            raise Failure("XcodeGen download does not match its pinned SHA-256; not installed.")
        shutil.rmtree(TOOLS / "xcodegen", ignore_errors=True)
        with zipfile.ZipFile(archive) as bundle:
            bundle.extractall(TOOLS)
    XCODEGEN.chmod(0o755)
    print(f"XcodeGen {XCODEGEN_VERSION}: {XCODEGEN}")


def icon_pairs():
    for appearance in ("light", "dark", "tinted"):
        yield (BRAND_ICONS / f"kora-appicon-{appearance}-1024.png",
               APP_ICONS / f"AppIcon-{appearance}.png")


def command_icons(args) -> None:
    if not APP_ICONS.is_dir():
        print("No app icon set yet; skipping icons.")
        return
    stale = []
    for source, destination in icon_pairs():
        if args.check:
            if not destination.is_file() or source.read_bytes() != destination.read_bytes():
                stale.append(destination.relative_to(ROOT).as_posix())
        else:
            shutil.copyfile(source, destination)
    if stale:
        raise Failure("app icons differ from brand/assets/app-icon: "
                      + ", ".join(stale) + ". Run python3 scripts/apple.py icons.")
    print("App icons match the brand outputs." if args.check else "App icons synced.")


def build_rust() -> None:
    step("Adding Rust's iOS targets")
    run(["rustup", "target", "add", RUST_TARGETS["ios-simulator"], RUST_TARGETS["ios-device"]])
    env = dict(os.environ, MACOSX_DEPLOYMENT_TARGET=MIN_OS["macos"],
               IPHONEOS_DEPLOYMENT_TARGET=MIN_OS["ios"])
    inputs = {}
    for variant, (flags, profile) in VARIANTS.items():
        for platform_dir, triple in RUST_TARGETS.items():
            step(f"Building kora-ffi ({variant}, {platform_dir})")
            messages = run(["cargo", "build", "--locked", "--quiet", "--message-format=json",
                            "-p", "kora-ffi", "--target", triple, *flags], env=env, capture=True)
            inputs[f"{variant}/{platform_dir}"] = linked_libraries(messages)
            destination = FFI_OUT / variant / platform_dir
            destination.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(TARGET / triple / profile / "libkora_ffi.a",
                            destination / "libkora_ffi.a")
    # Cargo reports a build script's link inputs only when it runs, so an
    # unchanged build keeps the last ones it reported.
    recorded = json.loads(LINK_INPUTS.read_text()) if LINK_INPUTS.is_file() else {}
    for key, libraries in inputs.items():
        if libraries or key not in recorded:
            recorded[key] = libraries
    LINK_INPUTS.write_text(json.dumps(recorded, indent=1, sort_keys=True) + "\n")


def generate_bindings() -> None:
    step("Generating Swift bindings")
    write_bindings("kora-ffi", "libkora_ffi.dylib", "KoraKit", "KoraFFI",
                   GENERATED_SWIFT, GENERATED_FFI)


def write_bindings(package: str, dylib: str, swift_module: str, ffi_module: str,
                   swift_dir: Path, ffi_dir: Path, objects: bool = True) -> None:
    library = TARGET / RUST_TARGETS["macos"] / "debug" / dylib
    with tempfile.TemporaryDirectory() as directory:
        run(["cargo", "run", "--locked", "--quiet", "-p", package, "--features", "bindgen",
             "--bin", "uniffi-bindgen", "--", "generate", "--library", library,
             "--language", "swift", "--out-dir", directory])
        out = Path(directory)
        swift = (out / f"{swift_module}.swift").read_text()
        missing = nonthrowing_exports(swift, objects)
        if missing:
            raise Failure("exported Rust functions must return Result so Swift can catch "
                          "panics; not throwing: " + ", ".join(missing))
        for path in (swift_dir, ffi_dir):
            shutil.rmtree(path, ignore_errors=True)
            path.mkdir(parents=True)
        (swift_dir / f"{swift_module}.swift").write_text(swift)
        shutil.copyfile(out / f"{ffi_module}.h", ffi_dir / f"{ffi_module}.h")
        shutil.copyfile(out / f"{ffi_module}.modulemap", ffi_dir / "module.modulemap")


def build_lab() -> None:
    step("Adding Rust's iOS targets")
    run(["rustup", "target", "add", RUST_TARGETS["ios-simulator"], RUST_TARGETS["ios-device"]])
    env = dict(os.environ, MACOSX_DEPLOYMENT_TARGET=MIN_OS["macos"],
               IPHONEOS_DEPLOYMENT_TARGET=MIN_OS["ios"])
    # Debug only: the harness has no Release configuration (contracts/trust-lab.md).
    for platform_dir, triple in RUST_TARGETS.items():
        step(f"Building kora-trust-lab (debug, {platform_dir})")
        run(["cargo", "build", "--locked", "--quiet", "-p", "kora-trust-lab", "--target", triple],
            env=env)
        destination = LAB_OUT / "debug" / platform_dir
        destination.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(TARGET / triple / "debug/libkora_trust_lab.a",
                        destination / "libkora_trust_lab.a")


def command_lab(_args) -> None:
    bundle_id()
    check_prerequisites()
    build_lab()
    step("Generating the trust lab's Swift bindings")
    write_bindings("kora-trust-lab", "libkora_trust_lab.dylib", "KoraTrustLabKit",
                   "KoraTrustLabFFI", LAB_GENERATED_SWIFT, LAB_GENERATED_FFI, objects=False)
    step("Generating the trust lab's Xcode project")
    run([XCODEGEN, "generate", "--quiet", "--spec", LAB_SPEC], cwd=LAB)
    print("Built. Open apple/TrustLab/KoraTrustLab.xcodeproj; run the KoraTrustLab scheme "
          "(development only, synthetic data only).")


def test_lab(identifier: str) -> None:
    for scheme, destination in (("KoraTrustLab", "generic/platform=iOS Simulator"),
                                ("KoraTrustLabMac", "generic/platform=macOS")):
        step(f"Unsigned Debug build of {scheme}")
        run(["xcodebuild", "build", "-quiet", "-project", LAB_PROJECT, "-scheme", scheme,
             "-configuration", "Debug", "-destination", destination,
             "-derivedDataPath", DERIVED / "lab", "CODE_SIGNING_ALLOWED=NO",
             f"KORA_BUNDLE_ID={identifier}"])


def copy_fixtures() -> None:
    shutil.rmtree(TEST_FIXTURES, ignore_errors=True)
    shutil.copytree(FEED_FIXTURES, TEST_FIXTURES)


def check_stamp() -> None:
    if not STAMP.is_file() or STAMP.read_text().strip() != stamp_hash(ROOT):
        raise Failure(STALE)


def command_stamp(args) -> None:
    if args.check:
        check_stamp()
        print("Rust bindings are current.")


def command_build(_args) -> None:
    bundle_id()
    check_prerequisites()
    build_rust()
    generate_bindings()
    copy_fixtures()
    STAMP.write_text(stamp_hash(ROOT) + "\n")
    command_icons(argparse.Namespace(check=False))
    if PROJECT_SPEC.is_file():
        step("Generating the Xcode project")
        run([XCODEGEN, "generate", "--quiet", "--spec", PROJECT_SPEC], cwd=APPLE)
    print("Built. Open apple/Kora.xcodeproj in Xcode." if PROJECT_SPEC.is_file()
          else "Built the Rust libraries and KoraKit bindings.")


def swift_sources():
    roots = [APPLE / "Kora", APPLE / "KoraMac", APPLE / "Shared", KORAKIT / "Sources",
             LAB / "iOS", LAB / "Mac", LAB / "Shared", LAB_KIT / "Sources"]
    for root in roots:
        for path in sorted(root.rglob("*.swift")) if root.is_dir() else []:
            if GENERATED_SWIFT not in path.parents and LAB_GENERATED_SWIFT not in path.parents:
                yield path
    for path in sorted(APPLE.rglob("*.plist")):
        if not {PROJECT, LAB_PROJECT, DERIVED} & set(path.parents):
            yield path


def app_swift_sources():
    """kora's own Swift sources, without the trust lab or generated bindings."""
    for root in (APPLE / "Kora", APPLE / "KoraMac", APPLE / "Shared", KORAKIT / "Sources"):
        for path in sorted(root.rglob("*.swift")) if root.is_dir() else []:
            if GENERATED_SWIFT not in path.parents:
                yield path


def check_sources() -> None:
    problems = []
    for path in swift_sources():
        for name in forbidden_swift(path.read_text(errors="replace")):
            problems.append(f"{path.relative_to(ROOT)}: {name}")
    if problems:
        raise Failure("logging or App Transport Security exceptions are not allowed "
                      "(FR-023):\n  " + "\n  ".join(problems))
    for path in app_swift_sources():
        for name in forbidden_storage(path.read_text(errors="replace")):
            problems.append(f"{path.relative_to(ROOT)}: {name}")
    if problems:
        raise Failure("nothing from the library may be kept on the device: no preferences, "
                      "saved state, user activities, system search or storage frameworks "
                      "(spec 004 FR-009):\n  " + "\n  ".join(problems))
    problems = [f"{path.relative_to(ROOT)}: {name}" for path in app_swift_sources()
                for name in retired_notice(path.read_text(errors="replace"))]
    if problems:
        raise Failure("spec 004's notice that nothing is saved is retired now that the apps "
                      "save (spec 006 FR-005):\n  " + "\n  ".join(problems))
    problems = raw_presentation_problems(SHARED)
    if problems:
        raise Failure("present sheets with .koraSheet, which covers them on iPhone while kora "
                      "isn't active (spec 006 FR-015):\n  " + "\n  ".join(problems))


def simulator() -> str:
    """A dedicated simulator, so other projects' runs on shared devices can't interfere."""
    listing = json.loads(run(["xcrun", "simctl", "list", "-j", "devices", "available"],
                             capture=True))
    runtimes = []
    for runtime, devices in listing["devices"].items():
        match = re.search(r"\.iOS-(\d+)-(\d+)", runtime)
        if match:
            runtimes.append(((int(match.group(1)), int(match.group(2))), runtime, devices))
    if not runtimes:
        raise Failure("no iOS simulator runtime is installed: install one in Xcode settings.")
    _, runtime, devices = max(runtimes)
    for device in devices:
        if device["name"] == SIMULATOR_NAME:
            return device["udid"]
    for device_type in SIMULATOR_TYPES:
        created = probe(["xcrun", "simctl", "create", SIMULATOR_NAME, device_type, runtime])
        if created:
            return created.strip()
    raise Failure(f"could not create the {SIMULATOR_NAME!r} simulator for {runtime}.")


def boot(device: str) -> None:
    """Boot the test simulator and wait until it has finished booting.

    A newly created simulator does first-boot work (data migration, Home Screen
    setup) after `xcodebuild` boots it on demand. On GitHub's hosted runners the
    UI tests then raced that work: accessibility audits failed with "Audit
    failed to complete in time" and a waited-for text didn't appear, in
    different tests on unchanged app code (CI runs 52235922891 and 52174369298).
    """
    step("Booting the test simulator")
    run(["xcrun", "simctl", "bootstatus", device, "-b"], capture=True)


def result_bundle(name: str) -> Path:
    RESULTS.mkdir(parents=True, exist_ok=True)
    return RESULTS / f"{name}-{time.strftime('%Y%m%d-%H%M%S')}.xcresult"


def package_scheme() -> str:
    listing = json.loads(run(["xcodebuild", "-list", "-json"], cwd=KORAKIT, capture=True))
    schemes = listing.get("workspace", listing.get("project", {})).get("schemes", [])
    for candidate in ("KoraKit-Package", "KoraKit"):
        if candidate in schemes:
            return candidate
    raise Failure(f"no KoraKit scheme found (schemes: {schemes}).")


def test_package(device: str) -> None:
    step("KoraKit tests on the Mac")
    run(["swift", "test", "--package-path", KORAKIT, "--scratch-path", TARGET / "apple-swift",
         "-Xlinker", "-L", "-Xlinker", FFI_OUT / "debug/macos"])
    step("KoraKit tests on the iPhone simulator")
    run(["xcodebuild", "test", "-quiet", "-scheme", package_scheme(),
         "-destination", f"platform=iOS Simulator,id={device}",
         "-derivedDataPath", DERIVED / "korakit", "-resultBundlePath", result_bundle("korakit"),
         f"LIBRARY_SEARCH_PATHS={FFI_OUT / 'debug/ios-simulator'}"], cwd=KORAKIT)


def app_paths():
    ios = DERIVED / "ios-release/Build/Products/Release-iphoneos/kora.app"
    mac = DERIVED / "mac-release/Build/Products/Release/kora.app"
    return {
        "ios": (ios / "kora", ios / "Info.plist"),
        "macos": (mac / "Contents/MacOS/kora", mac / "Contents/Info.plist"),
    }


def ui_test_command(device: str, identifier: str, bundle: Path, only: str | None = None) -> list:
    """The iPhone UI tests: the ordinary run, which skips the ordered
    interruption sequence, or one step of that sequence on the build it made."""
    action = "test-without-building" if only else "test"
    selection = ([f"-only-testing:KoraUITests/InterruptionTests/{only}"] if only
                 else ["-skip-testing:KoraUITests/InterruptionTests"])
    return ["xcodebuild", action, "-quiet", "-project", str(PROJECT), "-scheme", "Kora",
            "-destination", f"platform=iOS Simulator,id={device}",
            "-derivedDataPath", str(DERIVED / "ios-test"), "-resultBundlePath", str(bundle),
            *selection, f"KORA_BUNDLE_ID={identifier}"]


def test_apps(device: str, identifier: str) -> None:
    setting = f"KORA_BUNDLE_ID={identifier}"
    step("iPhone app UI tests on the simulator")
    run(ui_test_command(device, identifier, result_bundle("kora-ui")))
    interruption_sequence(device, identifier)
    for scheme, destination, derived in (("Kora", "generic/platform=iOS", "ios-release"),
                                         ("KoraMac", "generic/platform=macOS", "mac-release")):
        step(f"Unsigned Release build of {scheme}")
        run(["xcodebuild", "build", "-quiet", "-project", PROJECT, "-scheme", scheme,
             "-configuration", "Release", "-destination", destination,
             "-derivedDataPath", DERIVED / derived, "CODE_SIGNING_ALLOWED=NO", setting])
    release_checks(identifier)


# The stopped-write sequence (spec 006 T058, T060): a baseline, a write paused
# inside its transaction and stopped there, then the recovery, for a refresh
# and for an import.
INTERRUPTION_STEPS = (
    ("testBaseline", "testRefreshPausesInWrite", "testRecoverAfterPause"),
    ("testImportBaseline", "testImportPausesInWrite", "testRecoverAfterImportPause"),
)
FIXTURE_LIBRARIES = Path("Library/Application Support/kora-uitest/libraries")


def fixture_database(container: Path) -> Path | None:
    """The UI test fixture's database in an app container, if it holds data."""
    for database in sorted((container / FIXTURE_LIBRARIES).glob("*/library.db")):
        if database.is_file() and database.stat().st_size > 0:
            return database
    return None


def interruption_problems(running: bool, journal: bytes | None, before: str | None,
                          after: str | None) -> list:
    """What must hold once a write was stopped inside its transaction."""
    problems = []
    if running:
        problems.append("kora is still running after it was stopped mid-write")
    if not journal:
        problems.append("the fixture's rollback journal is missing or empty, so no write "
                        "was stopped part way")
    if after is None:
        problems.append("the fixture's database is missing or empty")
    elif after == before:
        problems.append("the fixture's database didn't change on disk, so the stopped write "
                        "wrote nothing for the recovery to roll back")
    return problems


def interruption_sequence(device: str, identifier: str) -> None:
    """Runs each variant's steps in order, proving between them that kora was
    stopped with a write part way on disk, and scanning the container then."""
    def ui_step(name: str) -> None:
        env = dict(os.environ, TEST_RUNNER_KORA_INTERRUPTIONS="1")
        run(ui_test_command(device, identifier, result_bundle(f"kora-ui-{name}"), only=name),
            env=env)

    def digest(path: Path | None) -> str | None:
        return hashlib.sha256(path.read_bytes()).hexdigest() if path else None

    for baseline, pause, recover in INTERRUPTION_STEPS:
        step(f"Stopped write: {baseline}, {pause}, {recover}")
        ui_step(baseline)
        before = digest(fixture_database(app_container(device, identifier)))
        if before is None:
            raise Failure(f"{baseline} left no fixture database to compare against")
        ui_step(pause)
        # Each run reinstalls kora, which can move its container.
        container = app_container(device, identifier)
        database = fixture_database(container)
        journal_path = database.with_name("library.db-journal") if database else None
        journal = journal_path.read_bytes() if journal_path and journal_path.is_file() else None
        running = probe(["pgrep", "-f", f"{device}/.*/kora\\.app/kora"]) is not None
        problems = interruption_problems(running, journal, before, digest(database))
        if problems:
            raise Failure(f"{pause}: " + "; ".join(problems))
        scan_container(container)
        ui_step(recover)


def app_container(device: str, identifier: str) -> Path:
    return Path(run(["xcrun", "simctl", "get_app_container", device, identifier, "data"],
                    capture=True).strip())


def storage_scan(device: str, identifier: str) -> None:
    """Search the simulator app's container for every synthetic title, address
    and search the UI tests used: nothing from the library may be left (SC-003).
    A scan proves something only once the fixture's encrypted library holds
    data (T088)."""
    container = app_container(device, identifier)
    if fixture_database(container) is None:
        raise Failure("the UI test fixture holds no saved library, so a scan of the "
                      "container would prove nothing (spec 006 T088)")
    scan_container(container)


def scan_container(container: Path) -> None:
    step("Storage scan of the iPhone app's container")
    result = subprocess.run([sys.executable, str(TRUST_SCAN), container, str(SENTINELS)])
    if result.returncode:
        raise Failure("the storage scan found library content in the app's container "
                      "(spec 004 FR-009, SC-003); see the paths above.")
    step("kafkade-scan of the iPhone app's container")
    scanner = install_kafkade_scan()
    result = subprocess.run([str(scanner), "--markers", str(MARKERS), "--secrets",
                             str(SECRETS), container])
    if result.returncode == 2:
        raise Failure("kafkade-scan rejected its markers, secrets or arguments; see above.")
    if result.returncode:
        raise Failure("kafkade-scan found library content or the fixture's key in the app's "
                      "container (spec 006 FR-011, SC-004); see its findings above.")


def install_kafkade_scan() -> Path:
    """kafkade-core's scanner from the tag the workspace takes, installed once."""
    tag = kafkade_tag((ROOT / "Cargo.toml").read_text())
    if tag is None:
        raise Failure("Cargo.toml takes kafkade-testkit from no kafkade-core tag.")
    run(["cargo", "install", "--locked", "--quiet", "--git", KAFKADE_CORE, "--tag", tag,
         "--root", KAFKADE_SCAN_ROOT, "kafkade-testkit", "--bin", "kafkade-scan"])
    return KAFKADE_SCAN


def release_checks(identifier: str) -> None:
    step("Release checks")
    problems = []
    debug_library = FFI_OUT / "debug/macos/libkora_ffi.a"
    if not contains_sentinel(debug_library):
        problems.append("the Debug library lacks the fault sentinel, so the absence check "
                        "would prove nothing")
    lab_library = LAB_OUT / "debug/macos/libkora_trust_lab.a"
    if not lab_library.is_file() or not lab_symbols(lab_library.read_bytes()):
        problems.append("the trust lab library is missing or lacks its symbols, so the "
                        "absence check would prove nothing")
    if not DEBUG_APP.is_dir() or not bundle_contains(DEBUG_APP, UI_TEST_MARKER):
        problems.append("the Debug app lacks the UI test support, so the absence check "
                        "would prove nothing")
    if UI_TEST_MARKER not in UI_TEST_SUPPORT.read_bytes():
        problems.append("UITestSupport.swift no longer holds the UI test launch argument; "
                        "update UI_TEST_MARKER")
    if LIBRARY_FAULT_MARKER not in LIBRARY_FAULT_SOURCE.read_bytes():
        problems.append("kora-library's fault message changed; update LIBRARY_FAULT_MARKER "
                        "so the absence check proves something")
    for library in sorted(FFI_OUT.glob("*/*/libkora_ffi.a")):
        if LIBRARY_FAULT_MARKER in library.read_bytes():
            problems.append(f"{library.relative_to(ROOT)} contains kora-library's "
                            "fault-injection; no app build may (spec 004 Revision 2)")
    for os_name, (binary, info) in app_paths().items():
        if not binary.is_file():
            problems.append(f"missing Release binary {binary.relative_to(ROOT)}")
            continue
        if contains_sentinel(binary):
            problems.append(f"the Release {os_name} app contains the fault-injection sentinel")
        data = binary.read_bytes()
        if UI_TEST_MARKER in data:
            problems.append(f"the Release {os_name} app contains the UI test support")
        if LIBRARY_FAULT_MARKER in data:
            problems.append(f"the Release {os_name} app contains kora-library's "
                            "fault-injection")
        found_lab = lab_symbols(binary.read_bytes())
        if found_lab:
            problems.append(f"the Release {os_name} app contains trust lab code "
                            f"({', '.join(found_lab)}); the lab must never ship (FR-023)")
        found = minimum_os(run(["xcrun", "otool", "-l", binary], capture=True))
        if found != {MIN_OS[os_name]}:
            problems.append(f"the {os_name} app's minimum OS is {sorted(found)}, "
                            f"not {MIN_OS[os_name]}")
        plist = plistlib.loads(info.read_bytes())
        if display_name(info.read_bytes()) != "kora":
            problems.append(f"the {os_name} app's display name is "
                            f"{plist.get('CFBundleDisplayName')!r}, not 'kora'")
        if plist.get("CFBundleIdentifier") != identifier:
            problems.append(f"the {os_name} app's bundle identifier is "
                            f"{plist.get('CFBundleIdentifier')!r}, not {identifier!r}")
    for platform_dir in ("macos", "ios-device"):
        library = FFI_OUT / "release" / platform_dir / "libkora_ffi.a"
        expected = MIN_OS["macos" if platform_dir == "macos" else "ios"]
        found = minimum_os(run(["xcrun", "otool", "-l", library], capture=True))
        # Rust's prebuilt standard library objects declare older minimums, which
        # link fine; an object newer than the apps' minimum would not.
        newer = sorted(version for version in found if newer_than(version, expected))
        if expected not in found or newer:
            problems.append(f"release {platform_dir} library minimum OS {sorted(found)}: "
                            f"expected {expected} and nothing newer")
    problems += link_checks()
    for os_name, (binary, _info) in app_paths().items():
        if binary.is_file():
            data = binary.read_bytes()
            for marker in symbol_problems(data) + memory_backend_problems(data):
                problems.append(f"the Release {os_name} app contains {marker!r}")
    for path in sorted(DEBUG_APP.rglob("*")) if DEBUG_APP.is_dir() else []:
        if path.is_file() and not path.is_symlink():
            for marker in memory_backend_problems(path.read_bytes()):
                problems.append(f"the Debug iOS app's {path.name} contains {marker!r}")
    if problems:
        raise Failure("Release checks failed:\n  - " + "\n  - ".join(problems))
    print("Release checks passed.")


def link_checks() -> list:
    """What each Apple build of kora-ffi resolves and links (spec 006 research R19)."""
    problems = [f"apple/KoraKit/Package.swift: {problem}"
                for problem in package_problems((KORAKIT / "Package.swift").read_text())]
    recorded = json.loads(LINK_INPUTS.read_text()) if LINK_INPUTS.is_file() else {}
    for variant, (flags, _profile) in VARIANTS.items():
        features = [flag for flag in flags if flag != "--release"]
        for platform_dir, triple in RUST_TARGETS.items():
            tree = run(["cargo", "tree", "--locked", "-p", "kora-ffi", "--target", triple,
                        "-e", "normal,build,features", *features], capture=True)
            for problem in feature_problems(tree, release=variant == "release"):
                problems.append(f"kora-ffi ({variant}, {platform_dir}) resolves {problem}")
            libraries = recorded.get(f"{variant}/{platform_dir}")
            if libraries is None:
                problems.append(f"no link inputs recorded for {variant}/{platform_dir}: "
                                "run python3 scripts/apple.py build")
                continue
            for problem in link_problems(libraries):
                problems.append(f"kora-ffi ({variant}, {platform_dir}): {problem}")
    return problems


def command_test(args) -> None:
    identifier = bundle_id()
    command_build(args)
    command_icons(argparse.Namespace(check=True))
    check_stamp()
    check_sources()
    device = simulator()
    boot(device)
    test_package(device)
    if LAB_SPEC.is_file():
        command_lab(args)
    if PROJECT_SPEC.is_file():
        test_apps(device, identifier)
    if LAB_SPEC.is_file():
        test_lab(identifier)
    if PROJECT_SPEC.is_file():
        storage_scan(device, identifier)
    print("All Apple checks passed.")


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("tools", help="install the pinned XcodeGen").set_defaults(
        handler=command_tools)
    icons = commands.add_parser("icons", help="sync the brand app icons")
    icons.add_argument("--check", action="store_true", help="compare only")
    icons.set_defaults(handler=command_icons)
    commands.add_parser("build", help="build libraries, bindings and project").set_defaults(
        handler=command_build)
    commands.add_parser("test", help="build, then run every Apple check").set_defaults(
        handler=command_test)
    commands.add_parser("lab", help="build the trust lab library, bindings and project "
                        "(development only)").set_defaults(handler=command_lab)
    stamp = commands.add_parser("stamp", help="check that the bindings are current")
    stamp.add_argument("--check", action="store_true", required=True)
    stamp.set_defaults(handler=command_stamp)
    args = parser.parse_args(argv)
    try:
        args.handler(args)
    except Failure as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
