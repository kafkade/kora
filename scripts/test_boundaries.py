"""Regression tests for the active dependency and publishing policy."""

import contextlib
import copy
import importlib.util
import io
import json
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import patch

SPEC = importlib.util.spec_from_file_location(
    "check_boundaries", Path(__file__).with_name("check-boundaries.py")
)
BOUNDARIES = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(BOUNDARIES)


class BoundaryTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.workflows = self.root / ".github/workflows"
        self.workflows.mkdir(parents=True)
        (self.root / "Cargo.toml").write_text(
            '[workspace]\nmembers = ["crates/kora-feed", "crates/kora-ffi"]\n'
            '[profile.release]\nopt-level = "s"\n'
        )
        self.metadata = {
            "workspace_members": ["parser", "ffi", "lab"],
            "packages": [{
                "id": "parser", "name": "kora-feed", "publish": [],
                "manifest_path": str(BOUNDARIES.ROOT / "crates/kora-feed/Cargo.toml"),
                "dependencies": [
                    {"name": "feed-rs", "optional": False},
                    {"name": "quick-xml", "optional": False},
                    {"name": "serde", "optional": True},
                    {"name": "url", "optional": False},
                ],
                "targets": [{"kind": ["lib"]}],
            }, {
                "id": "ffi", "name": "kora-ffi", "publish": [],
                "manifest_path": str(BOUNDARIES.ROOT / "crates/kora-ffi/Cargo.toml"),
                "dependencies": [
                    {"name": "kora-feed", "optional": False},
                    {"name": "uniffi", "optional": False},
                ],
                "targets": [
                    {"kind": ["staticlib", "cdylib", "lib"], "name": "kora_ffi"},
                    {"kind": ["bin"], "name": "uniffi-bindgen",
                     "required-features": ["bindgen"]},
                ],
            }, {
                "id": "lab", "name": "kora-trust-lab", "publish": [],
                "manifest_path": str(BOUNDARIES.ROOT / "crates/kora-trust-lab/Cargo.toml"),
                "dependencies": [
                    {"name": name, "optional": False}
                    for name in ("age", "chacha20poly1305", "getrandom", "hkdf", "kora-feed",
                                 "rusqlite", "sha2", "uniffi", "zeroize")
                ],
                "targets": [
                    {"kind": ["staticlib", "cdylib", "lib"], "name": "kora_trust_lab"},
                    {"kind": ["bin"], "name": "uniffi-bindgen",
                     "required-features": ["bindgen"]},
                ],
            }],
        }

    def check(self, metadata=None):
        result = SimpleNamespace(
            returncode=0, stdout=json.dumps(metadata or self.metadata)
        )
        output = io.StringIO()
        with patch.object(BOUNDARIES, "ROOT", self.root), \
                patch.object(BOUNDARIES.subprocess, "run", return_value=result), \
                contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
            return BOUNDARIES.main(), output.getvalue()

    def test_library_and_nonpublishing_ci_are_allowed(self):
        (self.workflows / "ci.yml").write_text("on: [push, pull_request]\njobs: {}\n")
        self.assertEqual(self.check()[0], 0)

    def test_invalid_graphs_are_rejected(self):
        mutations = {
            "publishing": lambda p: p.update(publish=None),
            "network": lambda p: p["dependencies"].append({"name": "reqwest", "optional": False}),
            "legacy": lambda p: p.update(manifest_path=str(BOUNDARIES.LEGACY / "cli/Cargo.toml")),
            "binary": lambda p: p["targets"].append({"kind": ["bin"]}),
            "package": lambda p: p.update(name="unapproved"),
        }
        for name, mutate in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][0])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertTrue(output)

    def test_invalid_ffi_packages_are_rejected(self):
        bindgen = {"kind": ["bin"], "name": "uniffi-bindgen", "required-features": ["bindgen"]}
        mutations = {
            "second binary": lambda p: p["targets"].append(
                {"kind": ["bin"], "name": "other", "required-features": ["bindgen"]}),
            "binary without feature": lambda p: p["targets"].__setitem__(
                1, {key: value for key, value in bindgen.items() if key != "required-features"}),
            "binary with other feature": lambda p: p["targets"].__setitem__(
                1, dict(bindgen, **{"required-features": ["fault-injection"]})),
            "extra dependency": lambda p: p["dependencies"].append(
                {"name": "kora-cli", "optional": False}),
            "legacy package": lambda p: p.update(
                manifest_path=str(BOUNDARIES.LEGACY / "cli/Cargo.toml")),
        }
        for name, mutate in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][1])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertTrue(output)

    def test_lab_stays_out_of_shipped_packages(self):
        lab_dependency = {"name": "kora-trust-lab", "optional": False}
        mutations = {
            "ffi depends on lab": (1, lambda p: p["dependencies"].append(lab_dependency)),
            "parser depends on lab": (0, lambda p: p["dependencies"].append(lab_dependency)),
            "extra lab dependency": (2, lambda p: p["dependencies"].append(
                {"name": "openssl", "optional": False})),
            "lab binary without feature": (2, lambda p: p["targets"][1].pop("required-features")),
            "lab second binary": (2, lambda p: p["targets"].append(
                {"kind": ["bin"], "name": "lab-tool", "required-features": ["bindgen"]})),
        }
        for name, (index, mutate) in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][index])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertTrue(output)

    def test_panic_abort_is_rejected(self):
        for profile in ('[profile.release]\npanic = "abort"\n',
                        '[profile.dev.package.kora-ffi]\npanic = "abort"\n'):
            with self.subTest(profile=profile):
                (self.root / "Cargo.toml").write_text(profile)
                code, output = self.check()
                self.assertEqual(code, 1, output)
                self.assertIn('panic = "abort"', output)

    def test_real_ci_workflow_with_apple_job_is_allowed(self):
        workflow = (BOUNDARIES.ROOT / ".github/workflows/ci.yml").read_text()
        self.assertIn("\n  apple:\n", workflow)
        self.assertIn("python3 scripts/apple.py test", workflow)
        (self.workflows / "ci.yml").write_text(workflow)
        code, output = self.check()
        self.assertEqual(code, 0, output)

    def test_publishing_under_other_workflow_names_is_rejected(self):
        cases = [
            ("release.yaml", "name: Archived release\n"),
            ("other.yml", "run: cargo publish --no-verify\n"),
            ("other.yaml", "run: gh release create v1\n"),
            ("tag.yml", "on:\n  push:\n    tags: ['v*']\n"),
            ("action.yml", "uses: softprops/action-gh-release@v2\n"),
            ("action.yaml", "uses: ncipollo/release-action@v1\n"),
        ]
        for name, contents in cases:
            with self.subTest(name=name, contents=contents):
                workflow = self.workflows / name
                workflow.write_text(contents)
                code, output = self.check()
                self.assertEqual(code, 1, output)
                self.assertIn(name, output)
                workflow.unlink()
