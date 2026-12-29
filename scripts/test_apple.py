"""Tests for the pure policy functions in scripts/apple.py."""

import hashlib
import importlib.util
from pathlib import Path
import tempfile
import unittest

SPEC = importlib.util.spec_from_file_location("apple", Path(__file__).with_name("apple.py"))
APPLE = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(APPLE)


class BundleIdentifierTests(unittest.TestCase):
    def test_rule(self):
        cases = {
            "com.kafkade.kora": True,
            "dev.alex.kora": True,
            "org.example.kora-dev": True,
            "com.kafkade.other": False,
            "com.kafkade.kora.mac": False,
            "com.kafkade.": False,
            "": False,
            "kora": False,
            "dev..kora": False,
            "dev.alex kora": False,
        }
        for value, allowed in cases.items():
            with self.subTest(value=value):
                self.assertEqual(APPLE.bundle_id_allowed(value), allowed)

    def test_source_order(self):
        local = "DEVELOPMENT_TEAM = ABCDE12345\nKORA_BUNDLE_ID = dev.alex.kora // mine\n"
        self.assertEqual(APPLE.read_bundle_id({}, None), "com.kafkade.kora")
        self.assertEqual(APPLE.read_bundle_id({}, local), "dev.alex.kora")
        self.assertEqual(
            APPLE.read_bundle_id({"KORA_BUNDLE_ID": "dev.sam.kora"}, local), "dev.sam.kora"
        )


class StampTests(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory()
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        for name, text in {
            "Cargo.toml": "[workspace]\n",
            "Cargo.lock": "lock\n",
            "crates/a/Cargo.toml": "[package]\n",
            "crates/a/src/lib.rs": "pub fn a() {}\n",
            "crates/a/src/deep/mod.rs": "pub fn b() {}\n",
            "target/debug/out.rs": "ignored\n",
            "crates/a/README.md": "ignored\n",
        }.items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)

    def test_stable_and_sensitive(self):
        first = APPLE.stamp_hash(self.root)
        self.assertEqual(first, APPLE.stamp_hash(self.root))
        (self.root / "target/debug/out.rs").write_text("changed\n")
        (self.root / "crates/a/README.md").write_text("changed\n")
        self.assertEqual(first, APPLE.stamp_hash(self.root))
        for name in ("crates/a/src/deep/mod.rs", "Cargo.lock", "crates/a/Cargo.toml"):
            with self.subTest(name=name):
                path = self.root / name
                original = path.read_text()
                path.write_text(original + "// edit\n")
                self.assertNotEqual(first, APPLE.stamp_hash(self.root))
                path.write_text(original)
        self.assertEqual(first, APPLE.stamp_hash(self.root))


class GeneratedSwiftTests(unittest.TestCase):
    def test_nonthrowing_exports(self):
        swift = """
public func preparePreview(address: String)throws  -> PreviewRequest  {
public func readFeedPreview(bytes: Data) throws -> FeedPreview {
public func FfiConverterTypeFeedPreview_lower(_ value: FeedPreview) -> RustBuffer {
public func uniffiEnsureKoraFfiInitialized() {
    public static func lower(_ value: SwiftType) -> RustBuffer {
private func helper() -> Int {
public func version() -> String {
@Sendable public func sendableExport() -> Int {
public func multiLine(
    a: Int
) -> Int {
"""
        self.assertEqual(APPLE.nonthrowing_exports(swift), ["version", "sendableExport", "multiLine"])

    def test_nonthrowing_methods_and_constructors(self):
        # As UniFFI 0.33 writes an object's constructors and methods.
        swift = """
open class Library: LibraryProtocol, @unchecked Sendable {
    required public init(unsafeFromHandle handle: UInt64) {
    public init(noHandle: NoHandle) {
public convenience init(path: String)throws  {
public static func inMemory()throws  -> Library  {
open func addShow(address: String, bytes: Data)throws  -> AddedShow  {
open func removeShow(show: Data)throws   {try rustCallWithError(FfiConverterTypeKoraError_lift) {
    public static func lift(_ handle: UInt64) throws -> Library {
public convenience init(capacity: UInt32)  {
public static func empty() -> Library  {
open func shows() -> [ShowItem]  {
open func count(
    of show: Data
) async -> UInt64  {
}
"""
        self.assertEqual(APPLE.nonthrowing_exports(swift), ["init", "empty", "shows", "count"])
        # The trust lab is held to the top-level rule only (spec 003).
        self.assertEqual(APPLE.nonthrowing_exports(swift, objects=False), [])


class SwiftSourceTests(unittest.TestCase):
    def test_forbidden(self):
        cases = {
            'print("x")': ["print("],
            "debugPrint(value)": ["debugPrint("],
            'NSLog("%@", x)': ["NSLog"],
            "os_log(.info, x)": ["os_log"],
            'let log = Logger(subsystem: "k", category: "c")': ["Logger("],
            "NSAllowsArbitraryLoads": ["NSAllowsArbitraryLoads"],
            "let fingerprint = 1 // blueprint(": [],
            "Text(model.title)": [],
        }
        for source, expected in cases.items():
            with self.subTest(source=source):
                self.assertEqual(APPLE.forbidden_swift(source), expected)


class StorageSourceTests(unittest.TestCase):
    def test_forbidden_storage(self):
        cases = {
            "UserDefaults.standard.set(title, forKey: k)": ["UserDefaults"],
            '@AppStorage("last") var last = ""': ["@AppStorage"],
            '@SceneStorage("show") var show: String?': ["@SceneStorage"],
            "let activity = NSUserActivity(activityType: t)": ["NSUserActivity"],
            '.userActivity("show") { _ in }': ["user activity"],
            ".onContinueUserActivity(type) { _ in }": ["user activity"],
            "import CoreSpotlight": ["Core Spotlight"],
            "CSSearchableIndex.default()": ["Core Spotlight"],
            "import SwiftData": ["SwiftData"],
            "@Model final class Show {}": ["SwiftData"],
            "import CoreData": ["Core Data"],
            "NSPersistentContainer(name: n)": ["Core Data"],
            "import SQLite3": ["SQLite"],
            "sqlite3_open(path, &db)": ["SQLite"],
            "import CloudKit": ["CloudKit"],
            "NSUbiquitousKeyValueStore.default": ["NSUbiquitousKeyValueStore"],
            "NSKeyedArchiver.archivedData(withRootObject: x)": ["NSKeyedArchiver"],
            "Text(model.title)": [],
            "let defaults = 1 // userDefaultsLike": [],
            "@Model2 var x": [],
            "func userActivityCount() {}": [],
        }
        for source, expected in cases.items():
            with self.subTest(source=source):
                self.assertEqual(APPLE.forbidden_storage(source), expected)

    def test_app_sources_exclude_lab_and_generated(self):
        sources = [path.relative_to(APPLE.ROOT).as_posix() for path in APPLE.app_swift_sources()]
        self.assertIn("apple/KoraKit/Sources/KoraKit/LibraryModel.swift", sources)
        self.assertIn("apple/Shared/LibraryView.swift", sources)
        for path in sources:
            self.assertNotIn("TrustLab", path)
            self.assertNotIn("/Generated/", path)


class PrerequisiteTests(unittest.TestCase):
    good = {
        "system": "Darwin", "machine": "arm64",
        "xcode": "Xcode 26.6\nBuild version 17F113", "ci_xcode": None,
        "xcodegen": "Version: 2.49.1",
    }

    def test_all_present(self):
        self.assertEqual(APPLE.prerequisite_problems(**self.good), [])

    def test_each_problem_names_item_and_fix(self):
        cases = {
            "machine": ("x86_64", "Apple Silicon"),
            "system": ("Linux", "Apple Silicon"),
            "xcode": (None, "xcode-select"),
            "ci_xcode": ("26.5", "Xcode 26.5"),
            "xcodegen": (None, "python3 scripts/apple.py tools"),
        }
        for key, (value, needle) in cases.items():
            with self.subTest(key=key):
                problems = APPLE.prerequisite_problems(**dict(self.good, **{key: value}))
                self.assertEqual(len(problems), 1, problems)
                self.assertIn(needle, problems[0])

    def test_old_xcode_and_wrong_xcodegen(self):
        old = APPLE.prerequisite_problems(**dict(self.good, xcode="Xcode 16.4\nBuild"))
        self.assertIn("26.0", old[0])
        wrong = APPLE.prerequisite_problems(**dict(self.good, xcodegen="Version: 2.45.4"))
        self.assertIn("2.49.1", wrong[0])
        newer = APPLE.prerequisite_problems(**dict(self.good, xcode="Xcode 27.3\nBuild"))
        self.assertEqual(newer, [])


class ReleaseCheckTests(unittest.TestCase):
    def test_contains_sentinel(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "binary"
            path.write_bytes(b"\x00prefix" + APPLE.SENTINEL + b"suffix\x00")
            self.assertTrue(APPLE.contains_sentinel(path))
            path.write_bytes(b"\x00kora:fault-injection\x00")
            self.assertFalse(APPLE.contains_sentinel(path))

    def test_lab_symbols(self):
        cases = {
            b"\x00\x01plain release binary": [],
            b"..._uniffi_kora_trust_lab_fn_func_vault_state...": ["kora_trust_lab"],
            b"...$s15KoraTrustLabKit8LabVaultC...": ["KoraTrustLabKit"],
            b"kora_trust_lab KoraTrustLabKit": ["kora_trust_lab", "KoraTrustLabKit"],
            b"kora_ffi KoraKit": [],
        }
        for data, expected in cases.items():
            with self.subTest(data=data):
                self.assertEqual(APPLE.lab_symbols(data), expected)

    def test_bundle_contains(self):
        with tempfile.TemporaryDirectory() as directory:
            bundle = Path(directory) / "kora.app"
            (bundle / "Frameworks").mkdir(parents=True)
            (bundle / "kora").write_bytes(b"\x00plain")
            self.assertFalse(APPLE.bundle_contains(bundle, APPLE.UI_TEST_MARKER))
            (bundle / "kora.debug.dylib").write_bytes(b"\x00" + APPLE.UI_TEST_MARKER + b"\x00")
            self.assertTrue(APPLE.bundle_contains(bundle, APPLE.UI_TEST_MARKER))

    def test_markers_match_their_sources(self):
        self.assertIn(APPLE.UI_TEST_MARKER, APPLE.UI_TEST_SUPPORT.read_bytes())
        self.assertIn(APPLE.LIBRARY_FAULT_MARKER, APPLE.LIBRARY_FAULT_SOURCE.read_bytes())

    def test_minimum_os(self):
        otool = """
Load command 9
      cmd LC_BUILD_VERSION
  cmdsize 32
 platform 2
    minos 17.0
      sdk 26.5
   ntools 1
Load command 10
      cmd LC_BUILD_VERSION
 platform 1
    minos 14.0
      sdk 26.5
"""
        self.assertEqual(APPLE.minimum_os(otool), {"17.0", "14.0"})
        self.assertEqual(APPLE.minimum_os("no build version"), set())

    def test_newer_than(self):
        self.assertTrue(APPLE.newer_than("14.1", "14.0"))
        self.assertTrue(APPLE.newer_than("15.0", "14.0"))
        self.assertFalse(APPLE.newer_than("11.0", "14.0"))
        self.assertFalse(APPLE.newer_than("14.0", "14.0"))

    def test_display_name(self):
        import plistlib
        info = plistlib.dumps({"CFBundleDisplayName": "kora", "CFBundleName": "kora"})
        self.assertEqual(APPLE.display_name(info), "kora")
        self.assertIsNone(APPLE.display_name(plistlib.dumps({"CFBundleName": "Kora"})))


class ChecksumTests(unittest.TestCase):
    def test_verify(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "tool.zip"
            path.write_bytes(b"tool")
            digest = hashlib.sha256(b"tool").hexdigest()
            self.assertTrue(APPLE.sha256_matches(path, digest))
            self.assertFalse(APPLE.sha256_matches(path, "0" * 64))


if __name__ == "__main__":
    unittest.main()
