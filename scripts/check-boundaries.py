#!/usr/bin/env python3
"""Enforce the explicitly small, non-publishable alpha dependency boundary."""

import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[1]
LEGACY = ROOT / "legacy"
ALLOWED = {
    "kora-feed": {
        "feed-rs": False, "quick-xml": False, "serde": True, "url": False,
    },
    # The library object and its random IDs (spec 004, ADR-017), and the
    # encrypted library on the device (spec 006, ADR-018).
    "kora-ffi": {
        "getrandom": False, "kora-feed": False, "kora-library": False, "kora-store": False,
        "uniffi": False,
    },
    # Library rules over a storage trait (spec 004, ADR-017); no I/O of any kind.
    # Its own tests take its conformance module through a dev-dependency on
    # itself (spec 006 research R37).
    "kora-library": {"icu_normalizer": False, "kora-feed": False, "kora-library": False},
    # The encrypted library store (spec 006, ADR-018): every file operation is
    # kafkade-store's; kafkade-testkit is a dev-dependency only.
    "kora-store": {
        "kafkade-crypt": False, "kafkade-store": False, "kafkade-testkit": False,
        "kora-feed": False, "kora-library": False, "rusqlite": False,
    },
    # The trust-design prototype (spec 003); never linked by the shipped apps.
    "kora-trust-lab": {
        "age": False, "chacha20poly1305": False, "getrandom": False, "hkdf": False,
        "kora-feed": False, "rusqlite": False, "sha2": False, "uniffi": False,
        "zeroize": False,
    },
}
# The only approved executables: UniFFI's binding generator in each UniFFI
# package, built only with the feature that enables it (ADR-010, spec 003).
BINDGEN = {
    ("kora-ffi", "uniffi-bindgen", ("bindgen",)),
    ("kora-trust-lab", "uniffi-bindgen", ("bindgen",)),
}
LAB = "kora-trust-lab"
# kora-library's test-only fault may reach kora-ffi's tests, never a library an
# app links (spec 004 plan, Revision 2).
LIBRARY_FAULT = "fault-injection"
# Test-only code that only dev-dependencies may enable (spec 006, plan policy
# change 1): kafkade's shared checks, and kora-library's conformance suite.
TESTKIT = "kafkade-testkit"
CONFORMANCE = "conformance"
# kora-store's Debug-only write rendezvous: enabled only through kora-ffi's
# fault-injection, never by an app build (spec 006 data-model.md
# `UI test fixture.rendezvous`).
RENDEZVOUS = "write-rendezvous"
# kora-ffi's in-memory store: only kora-ffi's own tests enable it, never a
# dependency or an app build (spec 006 contracts/library-boundary.md).
MEMORY_BACKEND = "memory-backend"
# kafkade-store's constructors for tests (spec 008 FR-012), in kora-store's
# dev-dependencies only.
STORE_TEST_SUPPORT = "test-support"
APPLE_SCRIPT = Path(__file__).with_name("apple.py")
# Sources that must not reach files, the network or other processes (ADR-017).
# kora-ffi's src/bin holds only UniFFI's binding generator, a build tool;
# kora-store's src/tests is its cfg(test) folder (spec 006).
NO_IO_SOURCES = (
    ("crates/kora-library/src", None), ("crates/kora-ffi/src", "bin"),
    ("crates/kora-store/src", "tests"),
)
# kora-store never changes where SQLite keeps temporary storage (FR-016).
TEMP_STORE_SOURCES = (("crates/kora-store/src", "tests"),)
TEMP_STORE_MIGRATIONS = "crates/kora-store/migrations"
SQL_LINE_COMMENT = re.compile(r"--[^\n]*")
TEMP_STORE = re.compile(r"temp_store", re.IGNORECASE)
IO_ACCESS = re.compile(
    r"\bstd\s*::\s*(?:fs|net|process)\b"
    r"|\bstd\s*::\s*os\s*::\s*(?:fd\b|\w+\s*::\s*net\b)"
    r"|\b(?:reqwest|hyper|ureq|isahc|surf|attohttpc|curl|socket2|mio)\s*::"
    r"|\b(?:tokio|async_std|smol)\s*::\s*(?:fs|net|process)\b"
    # Renaming std would hide every path below.
    r"|\buse\s+(?:::\s*)?std\s+as\b|\bextern\s+crate\s+std\s+as\b"
)
# A whole `use std...;` statement, groups and all.
STD_USE = re.compile(r"\buse\s+(?:::\s*)?std\s*::[^;]*;")
RAW_STRING = re.compile(r'b?r(#*)"')
CHAR_LITERAL = re.compile(r"'(?:\\(?:x[0-9a-fA-F]{2}|u\{[0-9a-fA-F]*\}|.)|[^\\'])'")
IO_SEGMENT = re.compile(r"\b(?:fs|net|process)\b|\bos\s*::\s*(?:\{[^;]*)?\bfd\b")
PUBLICATION = re.compile(
    r"\bcargo\s+publish\b|\bgh\s+release\b|\btags(?:-ignore)?\s*:"
    r"|\bsoftprops/action-gh-release\b|\bncipollo/release-action\b"
    r"|\bactions/(?:create|upload)-release",
    re.IGNORECASE,
)


def main():
    result = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--all-features", "--locked"],
        cwd=ROOT, text=True, capture_output=True,
    )
    if result.returncode:
        sys.stderr.write(result.stderr)
        return result.returncode
    metadata = json.loads(result.stdout)
    members = set(metadata["workspace_members"])
    active = [p for p in metadata["packages"] if p["id"] in members]
    errors = []
    if {p["name"] for p in active} != set(ALLOWED):
        errors.append("Active packages changed: review/update the explicit boundary policy.")
    for package in metadata["packages"]:
        manifest = Path(package["manifest_path"]).resolve()
        if manifest.is_relative_to(LEGACY):
            errors.append(f"Legacy package entered the active graph: {manifest}")
    for package in active:
        if package["publish"] != []:
            errors.append(f'{package["name"]} must set publish = false.')
        declared = {}
        for dependency in package["dependencies"]:
            # A name listed as both a dependency and a dev-dependency is optional
            # if either listing is.
            name = dependency["name"]
            declared[name] = declared.get(name, False) or dependency["optional"]
        if declared != ALLOWED.get(package["name"]):
            errors.append(f'{package["name"]} changed its approved direct dependencies.')
        for target in package["targets"]:
            if "bin" not in target["kind"]:
                continue
            features = target.get("required-features")
            binary = (package["name"], target.get("name"),
                      tuple(features) if isinstance(features, list) else features)
            if binary not in BINDGEN:
                errors.append(
                    f'{package["name"]}: the only approved executable is uniffi-bindgen '
                    'in kora-ffi or kora-trust-lab, built only with the "bindgen" feature.'
                )
        if package["name"] != LAB and LAB in declared:
            errors.append(
                f'{package["name"]} depends on {LAB}: the prototype must never reach '
                'the shipped apps (spec 003, FR-023).'
            )
    errors.extend(library_fault_in_builds(active))
    errors.extend(test_only_in_builds(active))
    errors.extend(rendezvous_in_builds(active))
    errors.extend(memory_backend_in_builds(active))
    errors.extend(variant_problems(apple_variants()))
    errors.extend(temp_store())
    errors.extend(abort_profiles(tomllib.loads((ROOT / "Cargo.toml").read_text())))
    errors.extend(io_access())
    legacy = tomllib.loads((LEGACY / "cli/Cargo.toml").read_text())
    if legacy["package"].get("publish") is not False or "workspace" not in legacy:
        errors.append("Legacy must be independently scoped and non-publishable.")
    for workflow in (ROOT / ".github/workflows").glob("*"):
        if workflow.suffix not in {".yml", ".yaml"}:
            continue
        if workflow.name in {"release.yml", "release.yaml"} or PUBLICATION.search(workflow.read_text()):
            errors.append(f"Publishing/tag workflow is not approved: {workflow.name}")
    if errors:
        sys.stderr.write("\n".join(errors) + "\n")
        return 1
    print("Active boundary passed: kora-feed, kora-ffi, kora-library, kora-store and "
          "kora-trust-lab only; no lab dependents, file, network or process access in "
          "kora-library, kora-ffi or kora-store, library fault, conformance suite, "
          "kafkade-testkit, write rendezvous or memory backend in app builds, "
          "temp_store changes, "
          "legacy paths or publishing.")
    return 0


def sources(directory, excluded):
    """Rust sources under `directory`, except its top-level `excluded` folder."""
    root = ROOT / directory
    for source in sorted(root.rglob("*.rs")):
        if excluded and source.relative_to(root).parts[0] == excluded:
            continue
        yield source


def io_access():
    """kora-library, kora-ffi and kora-store reach no files, network or processes
    (ADR-017, ADR-018)."""
    errors = []
    for directory, excluded in NO_IO_SOURCES:
        for source in sources(directory, excluded):
            code = strip_comments_and_strings(source.read_text())
            uses = (match.group() for match in STD_USE.finditer(code))
            if IO_ACCESS.search(code) or any(IO_SEGMENT.search(use) for use in uses):
                errors.append(
                    f"{source.relative_to(ROOT)} uses file, network or process access; "
                    "kora-library, kora-ffi and kora-store must do no I/O (ADR-017, ADR-018)."
                )
    return errors


def temp_store():
    """kora-store leaves temporary storage in memory, as kafkade-store sets it
    (FR-016). Strings count here: SQL is where the setting would change."""
    errors = []
    for directory, excluded in TEMP_STORE_SOURCES:
        for source in sources(directory, excluded):
            code = strip_comments_and_strings(source.read_text(), keep_strings=True)
            if TEMP_STORE.search(code):
                errors.append(
                    f"{source.relative_to(ROOT)} mentions temp_store; kora-store never "
                    "changes temporary storage, which kafkade-store keeps in memory (FR-016)."
                )
    migrations = ROOT / TEMP_STORE_MIGRATIONS
    for source in sorted(migrations.rglob("*.sql")) if migrations.is_dir() else ():
        if TEMP_STORE.search(SQL_LINE_COMMENT.sub("", source.read_text())):
            errors.append(
                f"{source.relative_to(ROOT)} mentions temp_store; kora-store's migration "
                "steps never change temporary storage, which kafkade-store keeps in memory "
                "(FR-016)."
            )
    return errors


def forwards(enables, dependency, feature):
    """Whether a feature's list enables `dependency`'s `feature`."""
    return any(value.replace("?", "") == f"{dependency}/{feature}" for value in enables)


def test_only_in_builds(active):
    """kafkade-testkit, kora-library's conformance suite and kafkade-store's test
    support only in tests."""
    errors = []
    for package in active:
        name = package["name"]
        for dependency in package["dependencies"]:
            dev = dependency.get("kind") == "dev"
            if dependency["name"] == TESTKIT and not dev:
                errors.append(f"{name} depends on {TESTKIT} outside its tests; it never "
                              "ships in an app.")
            if (dependency["name"] == "kora-library" and not dev
                    and CONFORMANCE in dependency.get("features", [])):
                errors.append(f"{name} enables kora-library's {CONFORMANCE} feature "
                              "outside its tests.")
            if (dependency["name"] == "kafkade-store"
                    and STORE_TEST_SUPPORT in dependency.get("features", [])
                    and not (dev and name == "kora-store")):
                errors.append(f"{name} enables kafkade-store's {STORE_TEST_SUPPORT} feature; "
                              "only kora-store's tests may (spec 008 FR-012).")
        for feature, enables in package.get("features", {}).items():
            if forwards(enables, "kafkade-store", STORE_TEST_SUPPORT):
                errors.append(f"{name}'s {feature!r} feature enables kafkade-store's "
                              f"{STORE_TEST_SUPPORT}; only kora-store's tests may.")
            if forwards(enables, "kora-library", CONFORMANCE) or (
                    name == "kora-library" and feature == "default"
                    and CONFORMANCE in enables):
                errors.append(f"{name}'s {feature!r} feature enables kora-library's "
                              f"{CONFORMANCE}; only dev-dependencies may.")
    return errors


def rendezvous_in_builds(active):
    """kora-store's write rendezvous only through kora-ffi's fault-injection."""
    errors = []
    for package in active:
        name = package["name"]
        for dependency in package["dependencies"]:
            if dependency["name"] == "kora-store" and RENDEZVOUS in dependency.get("features", []):
                errors.append(f"{name} enables kora-store's {RENDEZVOUS} in a dependency; "
                              "only kora-ffi's fault-injection may.")
        for feature, enables in package.get("features", {}).items():
            if name == "kora-store" and feature != RENDEZVOUS and RENDEZVOUS in enables:
                errors.append(f"kora-store's {feature!r} feature enables {RENDEZVOUS}; "
                              "only kora-ffi's fault-injection may.")
            if (forwards(enables, "kora-store", RENDEZVOUS)
                    and (name, feature) != ("kora-ffi", LIBRARY_FAULT)):
                errors.append(f"{name}'s {feature!r} feature enables kora-store's "
                              f"{RENDEZVOUS}; only kora-ffi's {LIBRARY_FAULT} may.")
    return errors


def memory_backend_in_builds(active):
    """kora-ffi's memory-backend only in kora-ffi's tests: no other feature and
    no dependency enables it."""
    errors = []
    for package in active:
        name = package["name"]
        for dependency in package["dependencies"]:
            if (dependency["name"] == "kora-ffi"
                    and MEMORY_BACKEND in dependency.get("features", [])):
                errors.append(f"{name} enables kora-ffi's {MEMORY_BACKEND} in a dependency; "
                              "only kora-ffi's tests may.")
        for feature, enables in package.get("features", {}).items():
            if ((name == "kora-ffi" and feature != MEMORY_BACKEND and MEMORY_BACKEND in enables)
                    or forwards(enables, "kora-ffi", MEMORY_BACKEND)):
                errors.append(f"{name}'s {feature!r} feature enables kora-ffi's "
                              f"{MEMORY_BACKEND}; only kora-ffi's tests may.")
    return errors


def apple_variants():
    """`scripts/apple.py`'s build variants: cargo flags and profile directory."""
    spec = importlib.util.spec_from_file_location("apple_script", APPLE_SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.VARIANTS


def variant_problems(variants):
    """No build `apple.py` makes enables kora-ffi's memory-backend."""
    errors = []
    for variant, (flags, _profile) in variants.items():
        features = []
        for index, flag in enumerate(flags):
            if flag.startswith("--features="):
                features += flag.split("=", 1)[1].replace(",", " ").split()
            elif flag in ("--features", "-F") and index + 1 < len(flags):
                features += flags[index + 1].replace(",", " ").split()
            elif flag == "--all-features":
                features.append(MEMORY_BACKEND)
        if any(feature.split("/")[-1] == MEMORY_BACKEND for feature in features):
            errors.append(f"scripts/apple.py's {variant} build enables kora-ffi's "
                          f"{MEMORY_BACKEND}; only kora-ffi's tests may.")
    return errors


def library_fault_in_builds(active):
    """kora-ffi enables kora-library's fault only as a dev-dependency."""
    errors = []
    for package in active:
        if package["name"] != "kora-ffi":
            continue
        for dependency in package["dependencies"]:
            if (dependency["name"] == "kora-library" and dependency.get("kind") != "dev"
                    and LIBRARY_FAULT in dependency.get("features", [])):
                errors.append(f"kora-ffi enables kora-library's {LIBRARY_FAULT} feature "
                              "outside its tests; no app build may contain it.")
        for feature, enables in package.get("features", {}).items():
            for value in enables:
                if value.replace("?", "") == f"kora-library/{LIBRARY_FAULT}":
                    errors.append(f"kora-ffi's {feature!r} feature enables kora-library's "
                                  f"{LIBRARY_FAULT}; no app build may contain it.")
    return errors


def strip_comments_and_strings(text, keep_strings=False):
    """Rust source without comments and with string and character literals emptied,
    so only code is scanned, or kept with `keep_strings`. Line breaks are kept."""
    out = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if text.startswith("//", i):
            end = text.find("\n", i)
            i = n if end < 0 else end
        elif text.startswith("/*", i):
            depth, i = 1, i + 2
            while i < n and depth:
                if text.startswith("/*", i):
                    depth, i = depth + 1, i + 2
                elif text.startswith("*/", i):
                    depth, i = depth - 1, i + 2
                else:
                    out.append("\n" if text[i] == "\n" else "")
                    i += 1
            out.append(" ")
        elif (c in "br" and (raw := RAW_STRING.match(text, i))
              and not (i and (text[i - 1].isalnum() or text[i - 1] == "_"))):
            close = '"' + raw.group(1)
            end = text.find(close, raw.end())
            end = n if end < 0 else end + len(close)
            out.append(text[i:end] if keep_strings else '""' + "\n" * text.count("\n", i, end))
            i = end
        elif c == '"':
            start = i
            i += 1
            while i < n and text[i] != '"':
                if text[i] == "\n" and not keep_strings:
                    out.append("\n")
                i += 2 if text[i] == "\\" else 1
            i += 1
            out.append(text[start:i] if keep_strings else '""')
        elif c == "'":
            literal = CHAR_LITERAL.match(text, i)
            if literal:
                out.append("' '")
                i = literal.end()
            else:
                out.append(c)
                i += 1
        else:
            out.append(c)
            i += 1
    return "".join(out)


def abort_profiles(manifest):
    """Panics must unwind so UniFFI can turn them into Swift errors (ADR-010)."""
    errors = []

    def visit(table, path):
        if table.get("panic") == "abort":
            errors.append(f"{path} sets panic = \"abort\"; panics must unwind (ADR-010).")
        for name, value in table.items():
            if isinstance(value, dict):
                visit(value, f"{path}.{name}")

    for name, profile in manifest.get("profile", {}).items():
        visit(profile, f"profile.{name}")
    return errors


if __name__ == "__main__":
    raise SystemExit(main())
