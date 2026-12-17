#!/usr/bin/env python3
"""Enforce the explicitly small, non-publishable alpha dependency boundary."""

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
    "kora-ffi": {"kora-feed": False, "uniffi": False},
}
# The only approved executable: UniFFI's binding generator, built only with
# the feature that enables it (ADR-010).
BINDGEN = ("kora-ffi", "uniffi-bindgen", ["bindgen"])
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
        declared = {d["name"]: d["optional"] for d in package["dependencies"]}
        if declared != ALLOWED.get(package["name"]):
            errors.append(f'{package["name"]} changed its approved direct dependencies.')
        for target in package["targets"]:
            if "bin" not in target["kind"]:
                continue
            binary = (package["name"], target.get("name"), target.get("required-features"))
            if binary != BINDGEN:
                errors.append(
                    f'{package["name"]}: the only approved executable is uniffi-bindgen '
                    'in kora-ffi, built only with the "bindgen" feature.'
                )
    errors.extend(abort_profiles(tomllib.loads((ROOT / "Cargo.toml").read_text())))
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
    print("Active boundary passed: kora-feed and kora-ffi only; no legacy paths or publishing.")
    return 0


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
