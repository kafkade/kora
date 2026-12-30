"""Tests for the sentinel scan of exported app containers (spec 003)."""

import contextlib
import io
from pathlib import Path
import re
import tempfile
import unittest

import trust_scan

SENTINEL = "KORA-SENTINEL-SHOW-7f3a9c"


class TrustScanTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name) / "container"
        self.root.mkdir()
        self.sentinels = Path(temporary.name) / "sentinels.txt"
        self.sentinels.write_text(f"# synthetic\n\n{SENTINEL}\n")

    def run_scan(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            code = trust_scan.main([str(self.root), str(self.sentinels)])
        return code, output.getvalue()

    def test_each_encoding_and_location_is_found(self):
        cases = [
            ("vault.db", SENTINEL.encode("utf-8"), "UTF-8"),
            ("big.bin", b"\xa5" * 70_000 + SENTINEL.encode() + b"\x00", "UTF-8"),
            ("le.bin", SENTINEL.encode("utf-16-le"), "UTF-16LE"),
            ("be.bin", SENTINEL.encode("utf-16-be"), "UTF-16BE"),
            ("Library/Caches/x.db-wal", SENTINEL.encode(), "UTF-8"),
            (f"{SENTINEL}.tmp", b"clean", "file name"),
        ]
        for name, data, encoding in cases:
            with self.subTest(name=name):
                path = self.root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(data)
                code, output = self.run_scan()
                self.assertEqual(code, 1, output)
                self.assertIn(f"({encoding})", output)
                path.unlink()

    def test_clean_tree_passes_and_never_echoes_contents(self):
        (self.root / "a").mkdir()
        (self.root / "a/vault.db").write_bytes(b"NEIGHBOUR" + b"\x00" * 4096)
        code, output = self.run_scan()
        self.assertEqual(code, 0, output)
        self.assertIn("0 match(es)", output)
        (self.root / "a/vault.db").write_bytes(b"NEIGHBOUR" + SENTINEL.encode())
        code, output = self.run_scan()
        self.assertEqual(code, 1)
        self.assertNotIn("NEIGHBOUR", output)
        self.assertNotIn(SENTINEL, output)

    def test_report_names_the_directory_and_files_read(self):
        (self.root / "a").mkdir()
        for name in ("a/one", "a/two", "three"):
            (self.root / name).write_bytes(b"clean")
        code, output = self.run_scan()
        self.assertEqual(code, 0, output)
        self.assertIn(f"Scanned 3 file(s) in {self.root}: 0 match(es)", output)

    def test_comment_lines_are_not_sentinels(self):
        (self.root / "notes").write_text("# synthetic")
        self.assertEqual(self.run_scan()[0], 0)

    def test_missing_directory_is_a_usage_error(self):
        self.root.rmdir()
        with self.assertRaises(SystemExit) as raised, \
                contextlib.redirect_stderr(io.StringIO()):
            self.run_scan()
        self.assertEqual(raised.exception.code, 2)

    def test_shipped_sentinels_file_parses(self):
        shipped = Path(__file__).resolve().parents[1] / "specs/003-trust-design/sentinels.txt"
        self.assertEqual(len(trust_scan.parse_sentinels(shipped.read_text())), 5)

    def test_ui_test_sentinels_cover_the_synthetic_library(self):
        """Spec 004 SC-003: every synthetic title and address the UI tests can
        put in the library is found by a sentinel in apple/KoraUITests."""
        root = Path(__file__).resolve().parents[1]
        sentinels = trust_scan.parse_sentinels(
            (root / "apple/KoraUITests/sentinels.txt").read_text())
        self.assertTrue(sentinels)
        for sentinel in sentinels:
            self.assertGreaterEqual(len(sentinel), 8, sentinel)
        support = (root / "apple/KoraKit/Sources/KoraKit/UITestSupport.swift").read_text()
        values = re.findall(r"KORA-UITEST [A-Za-z ]+|kora-ui-test\.invalid", support)
        self.assertGreaterEqual(len(values), 3)
        self.assertNotIn("<title>\\(", support)
        for value in values:
            self.assertTrue(any(sentinel in value for sentinel in sentinels), value)


if __name__ == "__main__":
    unittest.main()
