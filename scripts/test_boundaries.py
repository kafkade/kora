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
        self.metadata = {
            "workspace_members": ["parser"],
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
