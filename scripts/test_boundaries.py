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
            "workspace_members": ["parser", "ffi", "library", "lab", "store"],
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
                    {"name": "getrandom", "optional": False, "kind": None, "features": []},
                    {"name": "kora-feed", "optional": False, "kind": None, "features": []},
                    {"name": "kora-library", "optional": False, "kind": None,
                     "features": []},
                    # The encrypted library (spec 006 PR 2).
                    {"name": "kora-store", "optional": False, "kind": None, "features": []},
                    {"name": "uniffi", "optional": False, "kind": None, "features": []},
                    # Tests alone prove a closed failure with the store's fault.
                    {"name": "kora-library", "optional": False, "kind": "dev",
                     "features": ["fault-injection"]},
                ],
                "features": {"bindgen": ["uniffi/cli"], "fault-injection": [],
                             "memory-backend": []},
                "targets": [
                    {"kind": ["staticlib", "cdylib", "lib"], "name": "kora_ffi"},
                    {"kind": ["bin"], "name": "uniffi-bindgen",
                     "required-features": ["bindgen"]},
                ],
            }, {
                "id": "library", "name": "kora-library", "publish": [],
                "manifest_path": str(BOUNDARIES.ROOT / "crates/kora-library/Cargo.toml"),
                "dependencies": [
                    {"name": "icu_normalizer", "optional": False, "kind": None,
                     "features": []},
                    {"name": "kora-feed", "optional": False, "kind": None, "features": []},
                    # Its own tests take the conformance module from itself (spec 006 R37).
                    {"name": "kora-library", "optional": False, "kind": "dev",
                     "features": ["conformance"]},
                ],
                "features": {"conformance": [], "fault-injection": []},
                "targets": [{"kind": ["lib"], "name": "kora_library"}],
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
            }, {
                "id": "store", "name": "kora-store", "publish": [],
                "manifest_path": str(BOUNDARIES.ROOT / "crates/kora-store/Cargo.toml"),
                "dependencies": [
                    {"name": "kafkade-crypt", "optional": False, "kind": None, "features": []},
                    {"name": "kafkade-store", "optional": False, "kind": None,
                     "features": ["sqlcipher"]},
                    {"name": "kora-feed", "optional": False, "kind": None, "features": []},
                    {"name": "kora-library", "optional": False, "kind": None, "features": []},
                    {"name": "rusqlite", "optional": False, "kind": None,
                     "features": ["bundled-sqlcipher"]},
                    {"name": "kafkade-testkit", "optional": False, "kind": "dev",
                     "features": []},
                    {"name": "kora-library", "optional": False, "kind": "dev",
                     "features": ["conformance"]},
                    {"name": "rusqlite", "optional": False, "kind": "dev",
                     "features": ["hooks"]},
                ],
                "features": {},
                "targets": [{"kind": ["lib"], "name": "kora_store"}],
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
            "library depends on lab": (2, lambda p: p["dependencies"].append(lab_dependency)),
            "extra lab dependency": (3, lambda p: p["dependencies"].append(
                {"name": "openssl", "optional": False})),
            "lab binary without feature": (3, lambda p: p["targets"][1].pop("required-features")),
            "lab second binary": (3, lambda p: p["targets"].append(
                {"kind": ["bin"], "name": "lab-tool", "required-features": ["bindgen"]})),
        }
        for name, (index, mutate) in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][index])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertTrue(output)

    def test_success_names_the_five_packages(self):
        code, output = self.check()
        self.assertEqual(code, 0, output)
        for name in ("kora-feed", "kora-ffi", "kora-library", "kora-store", "kora-trust-lab"):
            self.assertIn(name, output)

    def test_store_dependencies_are_exactly_approved(self):
        def drop(name):
            return lambda p: p.update(dependencies=[
                d for d in p["dependencies"] if d["name"] != name])
        mutations = {
            "missing kafkade-store": drop("kafkade-store"),
            "missing testkit": drop("kafkade-testkit"),
            "optional rusqlite": lambda p: p["dependencies"][4].update(optional=True),
            "extra dependency": lambda p: p["dependencies"].append(
                {"name": "tempfile", "optional": False, "kind": "dev", "features": []}),
            "network dependency": lambda p: p["dependencies"].append(
                {"name": "reqwest", "optional": False, "kind": None, "features": []}),
            "lab dependency": lambda p: p["dependencies"].append(
                {"name": "kora-trust-lab", "optional": False, "kind": None, "features": []}),
            "binary": lambda p: p["targets"].append({"kind": ["bin"], "name": "tool"}),
            "publishing": lambda p: p.update(publish=None),
        }
        for name, mutate in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][4])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertIn("kora-store", output)

    def test_test_only_dependencies_stay_in_tests(self):
        mutations = {
            "testkit as a normal dependency": (4, lambda p: p["dependencies"][5].update(
                kind=None)),
            "testkit as a build dependency": (4, lambda p: p["dependencies"][5].update(
                kind="build")),
            "conformance in a normal dependency": (4, lambda p: p["dependencies"][3].update(
                features=["conformance"])),
            "conformance forwarded by a feature": (4, lambda p: p["features"].update(
                {"testing": ["kora-library/conformance"]})),
            "conformance forwarded weakly": (1, lambda p: p["features"].update(
                {"testing": ["kora-library?/conformance"]})),
            "conformance in the ffi build": (1, lambda p: p["dependencies"][2].update(
                features=["conformance"])),
            "conformance on by default": (2, lambda p: p["features"].update(
                {"default": ["conformance"]})),
        }
        for name, (index, mutate) in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][index])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertTrue("kafkade-testkit" in output or "conformance" in output,
                                output)

    def test_library_may_take_its_own_conformance_in_tests(self):
        metadata = copy.deepcopy(self.metadata)
        dependencies = metadata["packages"][2]["dependencies"]
        self.assertIn({"name": "kora-library", "optional": False, "kind": "dev",
                       "features": ["conformance"]}, dependencies)
        code, output = self.check(metadata)
        self.assertEqual(code, 0, output)

    def test_write_rendezvous_only_through_ffi_fault_injection(self):
        def ffi_with_store(features=None, store_features=()):
            def mutate(metadata):
                ffi = metadata["packages"][1]
                for dependency in ffi["dependencies"]:
                    if dependency["name"] == "kora-store":
                        dependency["features"] = list(store_features)
                ffi["features"].update(features or {})
            return mutate

        rejected = {
            "dependency feature": ffi_with_store(store_features=["write-rendezvous"]),
            "other ffi feature": ffi_with_store({"testing": ["kora-store/write-rendezvous"]}),
            "default feature": ffi_with_store({"default": ["kora-store/write-rendezvous"]}),
            "store default": lambda m: m["packages"][4]["features"].update(
                {"default": ["write-rendezvous"], "write-rendezvous": []}),
            "store forwards it": lambda m: m["packages"][4]["features"].update(
                {"debug": ["write-rendezvous"], "write-rendezvous": []}),
            "dev dependency": lambda m: m["packages"][4]["dependencies"].append(
                {"name": "kora-store", "optional": False, "kind": "dev",
                 "features": ["write-rendezvous"]}),
        }
        for name, mutate in rejected.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata)
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertIn("write-rendezvous", output)

        allowed = copy.deepcopy(self.metadata)
        allowed["packages"][4]["features"]["write-rendezvous"] = []
        ffi_with_store({"fault-injection": ["kora-store/write-rendezvous"]})(allowed)
        code, output = self.check(allowed)
        self.assertEqual(code, 0, output)

    def test_memory_backend_only_in_ffi_tests(self):
        def ffi_features(features):
            return lambda m: m["packages"][1]["features"].update(features)

        rejected = {
            "default feature": ffi_features({"default": ["memory-backend"]}),
            "fault injection": ffi_features({"fault-injection": ["memory-backend"]}),
            "another package forwards it": lambda m: m["packages"][4].setdefault(
                "features", {}).update({"debug": ["kora-ffi/memory-backend"]}),
            "normal dependency": lambda m: m["packages"][4]["dependencies"].append(
                {"name": "kora-ffi", "optional": False, "kind": None,
                 "features": ["memory-backend"]}),
        }
        for name, mutate in rejected.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata)
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertIn("memory-backend", output)

        code, output = self.check()
        self.assertEqual(code, 0, output)

    def test_store_test_support_only_in_store_tests(self):
        def store_dependency(kind, features):
            return lambda m: m["packages"][4]["dependencies"].append(
                {"name": "kafkade-store", "optional": False, "kind": kind,
                 "features": features})

        rejected = {
            "store's own build": lambda m: m["packages"][4]["dependencies"][1].update(
                features=["sqlcipher", "test-support"]),
            "another package's build": lambda m: m["packages"][1]["dependencies"].append(
                {"name": "kafkade-store", "optional": False, "kind": None,
                 "features": ["test-support"]}),
            "another package's tests": lambda m: m["packages"][1]["dependencies"].append(
                {"name": "kafkade-store", "optional": False, "kind": "dev",
                 "features": ["test-support"]}),
            "forwarded by a feature": lambda m: m["packages"][4]["features"].update(
                {"testing": ["kafkade-store/test-support"]}),
        }
        for name, mutate in rejected.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata)
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertIn("test-support", output)

        allowed = copy.deepcopy(self.metadata)
        store_dependency("dev", ["test-support"])(allowed)
        code, output = self.check(allowed)
        self.assertEqual(code, 0, output)

    def test_no_apple_build_enables_memory_backend(self):
        variants = {
            "debug": (["--features", "fault-injection,memory-backend"], "debug"),
            "release": (["--release"], "release"),
        }
        with patch.object(BOUNDARIES, "apple_variants", return_value=variants):
            code, output = self.check()
        self.assertEqual(code, 1, output)
        self.assertIn("memory-backend", output)
        self.assertEqual(BOUNDARIES.variant_problems(
            {"debug": (["--features=memory-backend"], "debug")}),
            ["scripts/apple.py's debug build enables kora-ffi's memory-backend; "
             "only kora-ffi's tests may."])
        self.assertEqual(BOUNDARIES.variant_problems(
            {"debug": (["--features", "fault-injection"], "debug"),
             "release": (["--release"], "release")}), [])

    def test_library_dependencies_are_exactly_approved(self):
        mutations = {
            "extra dependency": lambda p: p["dependencies"].append(
                {"name": "rand", "optional": False}),
            "network dependency": lambda p: p["dependencies"].append(
                {"name": "reqwest", "optional": False}),
            "optional normalizer": lambda p: p["dependencies"].__setitem__(
                0, {"name": "icu_normalizer", "optional": True}),
            "missing normalizer": lambda p: p["dependencies"].pop(0),
            "binary": lambda p: p["targets"].append({"kind": ["bin"], "name": "tool"}),
            "publishing": lambda p: p.update(publish=None),
        }
        for name, mutate in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][2])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertIn("kora-library", output)

    def test_ffi_dependencies_are_exactly_approved(self):
        def drop(name):
            return lambda p: p.update(dependencies=[
                d for d in p["dependencies"] if d["name"] != name])
        mutations = {
            "missing getrandom": drop("getrandom"),
            "missing kora-library": drop("kora-library"),
            "missing kora-store": drop("kora-store"),
            "optional getrandom": lambda p: p["dependencies"][0].update(optional=True),
            "extra dependency": lambda p: p["dependencies"].append(
                {"name": "rand", "optional": False, "kind": None, "features": []}),
        }
        for name, mutate in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][1])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertIn("kora-ffi", output)

    def test_library_fault_injection_stays_out_of_ffi_builds(self):
        mutations = {
            "dependency feature": lambda p: p["dependencies"][2].update(
                features=["fault-injection"]),
            "forwarded feature": lambda p: p["features"].update(
                {"fault-injection": ["kora-library/fault-injection"]}),
            "forwarded weak feature": lambda p: p["features"].update(
                {"testing": ["kora-library?/fault-injection"]}),
        }
        for name, mutate in mutations.items():
            with self.subTest(name=name):
                metadata = copy.deepcopy(self.metadata)
                mutate(metadata["packages"][1])
                code, output = self.check(metadata)
                self.assertEqual(code, 1, output)
                self.assertIn("fault-injection", output)
                self.assertIn("kora-ffi", output)

    def write_source(self, relative, text):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)

    def test_file_network_and_process_access_is_rejected(self):
        sources = [
            "use std::fs;\n",
            "fn f() { let _ = std::fs::read(\"x\"); }\n",
            "use ::std::net::TcpStream;\n",
            "use std::process::Command;\n",
            "use std::{collections::HashMap, fs};\n",
            "use std::{\n    io,\n    net::UdpSocket,\n};\n",
            "fn f() { reqwest::blocking::get(\"x\"); }\n",
            "use ureq::Agent;\n",
            "use hyper::Client;\n",
            # Platform-specific sockets and descriptors.
            "use std::os::unix::net::UnixStream;\n",
            "fn f() { std::os::windows::net::thing(); }\n",
            "use std::os::fd::OwnedFd;\n",
            "use std::os::{unix::net::UnixListener};\n",
            # Nested groups: the whole statement counts, not just the first group.
            "use std::{io::{Read}, fs};\n",
            "use std::{io::{self, Read}, sync::{Arc}, process::Command};\n",
            # Renaming std hides every later path.
            "use std as s;\n",
            "use ::std as s;\n",
            "extern crate std as s;\n",
            # A `//` inside a string literal doesn't start a comment.
            "fn f() { let u = \"https://x\"; std::fs::read(u); }\n",
            "fn f() { let u = r\"https://x\"; std::fs::read(u); }\n",
            "fn f() { let u = r#\"https://\"x\"#; std::fs::read(u); }\n",
            "fn f() { let u = \"a\\\"//\"; std::net::TcpStream::connect(u); }\n",
            "fn f() { let c = '\"'; std::fs::read(\"x\"); }\n",
            "/* closed */ use std::fs;\n",
        ]
        for crate in ("kora-library", "kora-ffi", "kora-store"):
            for source in sources:
                with self.subTest(crate=crate, source=source):
                    relative = f"crates/{crate}/src/inner/access.rs"
                    self.write_source(relative, source)
                    code, output = self.check()
                    self.assertEqual(code, 1, output)
                    self.assertIn(relative, output)

    def test_allowed_sources_pass(self):
        sources = {
            "crates/kora-library/src/lib.rs":
                "// Never std::fs or std::net here.\nuse std::sync::RwLock;\n"
                "use std::{collections::HashMap, fmt};\n",
            "crates/kora-ffi/src/lib.rs": "use std::sync::Mutex;\n",
            # Comments and string contents are not access.
            "crates/kora-library/src/comments.rs":
                "let u = \"https://x\"; // std::fs::read(u)\n"
                "/// Never uses std::net.\n"
                "/* std::process::Command\n   std::fs */\n"
                "/* outer /* nested std::fs */ still std::net */\n"
                "const NOTE: &str = \"std::fs and std::os::unix::net\";\n"
                "const RAW: &str = r#\"use std as s; \"std::fs\"\"#;\n"
                "fn f<'a>(x: &'a str) -> &'a str { x } // std::process\n"
                "const C: char = '\\'';\n"
                "use std::os::raw::c_char;\n"
                "use std::{io::{self, Read}, sync::{Arc, Mutex}};\n"
                "use standard::fs;\n",
            # UniFFI's binding generator is a build tool that reads and writes files.
            "crates/kora-ffi/src/bin/uniffi-bindgen.rs": "use std::fs;\nuse std::process;\n",
            # Tests and other packages are outside the rule.
            "crates/kora-library/tests/fixtures.rs": "use std::fs;\n",
            "crates/kora-feed/src/lib.rs": "use std::fmt;\n",
        }
        for relative, text in sources.items():
            self.write_source(relative, text)
        code, output = self.check()
        self.assertEqual(code, 0, output)

    def test_store_test_folder_may_reach_files(self):
        self.write_source("crates/kora-store/src/tests/folders.rs",
                          "use std::fs;\nuse std::process::Command;\n")
        self.write_source("crates/kora-store/src/lib.rs",
                          "#[cfg(test)]\nmod tests;\nuse std::sync::Mutex;\n")
        code, output = self.check()
        self.assertEqual(code, 0, output)
        for relative in ("crates/kora-store/src/testsupport.rs",
                         "crates/kora-store/src/inner/tests/access.rs"):
            with self.subTest(relative=relative):
                self.write_source(relative, "use std::fs;\n")
                code, output = self.check()
                self.assertEqual(code, 1, output)
                self.assertIn(relative, output)
                (self.root / relative).unlink()

    def test_temp_store_is_never_changed_by_the_store(self):
        for source in ('conn.execute_batch("PRAGMA temp_store = FILE;")?;\n',
                       'conn.pragma_update(None, "temp_store", 1)?;\n',
                       "const TEMP: &str = r#\"PRAGMA TEMP_STORE=0\"#;\n"):
            with self.subTest(source=source):
                relative = "crates/kora-store/src/store.rs"
                self.write_source(relative, source)
                code, output = self.check()
                self.assertEqual(code, 1, output)
                self.assertIn("temp_store", output)
        allowed = {
            "crates/kora-store/src/store.rs": "// kafkade-store keeps temp_store in memory.\n",
            "crates/kora-store/src/tests/engine.rs":
                'conn.query_row("PRAGMA temp_store", [], |row| row.get(0))?;\n',
            "crates/kora-library/src/notes.rs": 'const N: &str = "temp_store";\n',
        }
        for relative, text in allowed.items():
            self.write_source(relative, text)
        code, output = self.check()
        self.assertEqual(code, 0, output)

    def test_temp_store_is_never_changed_by_a_migration_step(self):
        relative = "crates/kora-store/migrations/002_step.sql"
        for text in ("PRAGMA temp_store = FILE;\n", "pragma TEMP_STORE=1;\n"):
            with self.subTest(text=text):
                self.write_source(relative, text)
                code, output = self.check()
                self.assertEqual(code, 1, output)
                self.assertIn(relative, output)
        self.write_source(relative, "-- kafkade-store keeps temp_store in memory.\nCREATE TABLE t (x);\n")
        code, output = self.check()
        self.assertEqual(code, 0, output)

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
