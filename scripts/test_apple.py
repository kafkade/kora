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

    def test_launch_exports_must_throw(self):
        # As UniFFI 0.33 writes spec 006's launch exports and constructors.
        swift = """
public static func create(folder: String, key: Data)throws  -> Library  {
public static func open(folder: String, key: Data)throws  -> Library  {
open func notices()throws  -> OpenNotices  {
public func planLaunch(facts: LaunchFacts)throws  -> LaunchStep  {
public func readPointer(bytes: Data?)throws  -> PointerRead  {
public func pointerBytes(libraryId: Data, state: PointerState, startedAgain: Bool)throws  -> Data  {
public func newLibraryId()throws  -> Data  {
public func newDatabaseKey()throws  -> Data  {
public func libraryFolderName(libraryId: Data)throws  -> String  {
"""
        self.assertEqual(APPLE.nonthrowing_exports(swift), [])
        unsafe = swift.replace(")throws  -> Library", ")  -> Library").replace(
            ")throws  -> OpenNotices", ")  -> OpenNotices").replace(
            ")throws  -> LaunchStep", ")  -> LaunchStep").replace(
            "newDatabaseKey()throws", "newDatabaseKey()")
        self.assertEqual(APPLE.nonthrowing_exports(unsafe),
                         ["create", "open", "notices", "planLaunch", "newDatabaseKey"])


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


class RetiredNoticeTests(unittest.TestCase):
    def test_spec_004_notice_is_gone(self):
        # Spec 006 FR-005: the apps save, so "nothing is saved" may not return.
        self.assertEqual(APPLE.retired_notice(
            'Text("Nothing is saved yet. This build forgets your library when it closes.")'),
            ["Nothing is saved yet", "forgets your library"])
        self.assertEqual(APPLE.retired_notice('"This build forgets your library"'),
                         ["forgets your library"])
        self.assertEqual(APPLE.retired_notice('Text("Your library is kept only on this Mac.")'),
                         [])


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


class CoverSourceTests(unittest.TestCase):
    """spec 006 FR-015: every sheet in apple/Shared goes through KoraSheet."""

    def test_raw_presentations(self):
        cases = {
            ".sheet(isPresented: $showing) { View() }": ["sheet"],
            ".sheet(item: $item) { _ in View() }": ["sheet"],
            "    sheet(isPresented: isPresented) {": ["sheet"],
            ".fullScreenCover(isPresented: $x) { View() }": ["fullScreenCover"],
            ".koraSheet(isPresented: $showing) { View() }": [],
            "let sheetCount = 1": [],
            "// a sheet (refresh failures)": [],
        }
        for source, expected in cases.items():
            with self.subTest(source=source):
                self.assertEqual(APPLE.raw_presentations(source), expected)

    def test_only_kora_sheet_may_present(self):
        with tempfile.TemporaryDirectory() as directory:
            shared = Path(directory)
            (shared / "KoraSheet.swift").write_text("sheet(isPresented: p) { c() }\n")
            (shared / "Other.swift").write_text(".sheet(isPresented: $a) { V() }\n")
            (shared / "Fine.swift").write_text(".koraSheet(isPresented: $a) { V() }\n")
            self.assertEqual(APPLE.raw_presentation_problems(shared), ["Other.swift: sheet"])


class KafkadeScanTests(unittest.TestCase):
    def test_tag_comes_from_the_workspace(self):
        cargo = ('[workspace.dependencies]\n'
                 'kafkade-crypt = { git = "https://github.com/kafkade/kafkade-core", '
                 'tag = "v0.3.0", version = "0.3.0" }\n'
                 'kafkade-testkit = { git = "https://github.com/kafkade/kafkade-core", '
                 'tag = "v0.3.0", version = "0.3.0" }\n')
        self.assertEqual(APPLE.kafkade_tag(cargo), "v0.3.0")
        self.assertIsNone(APPLE.kafkade_tag("[workspace]\n"))
        self.assertEqual(APPLE.kafkade_tag((APPLE.ROOT / "Cargo.toml").read_text()), "v0.3.0")

    def test_markers_suit_kafkade_scan(self):
        self.assertEqual(APPLE.marker_problems("# c\nKORAUITESTCONTENT\n"), [])
        self.assertEqual(APPLE.marker_problems("KORA-UITEST\nshort1\n"),
                         ["KORA-UITEST", "short1"])
        self.assertEqual(APPLE.marker_problems(APPLE.MARKERS.read_text()), [])
        swift = APPLE.UI_TEST_SUPPORT.read_text()
        for marker in APPLE.secret_lines(APPLE.MARKERS.read_text()):
            self.assertIn(marker, swift)

    def test_fixture_key_is_in_step(self):
        secrets = APPLE.secret_lines("# a comment\n\n0aff\n")
        self.assertEqual(secrets, ["0aff"])
        swift = APPLE.UI_TEST_SUPPORT.read_text()
        for secret in APPLE.secret_lines(APPLE.SECRETS.read_text()):
            self.assertEqual(len(secret), 64)
            key = bytes.fromhex(secret)
            # UITestFixture.key is built from a byte range.
            self.assertIn(f"(0x{key[0]:02x}..<0x{key[-1] + 1:02x})", swift)


class ReleaseLinkTests(unittest.TestCase):
    """spec 006 research R19: what a build of kora-ffi resolves and links."""

    def test_forbidden_features_and_crates(self):
        clean = ('kora-ffi v0.1.0\n'
                 '├── rusqlite feature "bundled-sqlcipher"\n'
                 '│   └── libsqlite3-sys v0.36.0\n'
                 '├── kora-store feature "default"\n')
        self.assertEqual(APPLE.feature_problems(clean, release=True), [])
        cases = {
            'rusqlite feature "bundled-sqlcipher-vendored-openssl"':
                ["feature bundled-sqlcipher-vendored-openssl"],
            'kora-ffi feature "memory-backend"': ["feature memory-backend"],
            '│   └── openssl-sys v0.9.111': ["crate openssl-sys"],
            '│   └── openssl-src v300.5.0+3.5.0': ["crate openssl-src"],
            '├── kafkade-testkit v0.3.0 (https://github.com/kafkade/kafkade-core)':
                ["crate kafkade-testkit"],
        }
        for line, expected in cases.items():
            with self.subTest(line=line):
                self.assertEqual(APPLE.feature_problems(clean + line + "\n", release=False),
                                 expected)
        rendezvous = clean + 'kora-store feature "write-rendezvous"\n'
        self.assertEqual(APPLE.feature_problems(rendezvous, release=False), [])
        self.assertEqual(APPLE.feature_problems(rendezvous, release=True),
                         ["feature write-rendezvous"])

    def test_link_inputs(self):
        self.assertEqual(APPLE.link_problems(["framework=Security", "c++"]), [])
        self.assertEqual(APPLE.link_problems(["c++"]),
                         ["no link input names the Security framework"])
        for library in ("ssl", "crypto", "dylib=ssl", "static=crypto", "static=libcrypto"):
            with self.subTest(library=library):
                self.assertEqual(APPLE.link_problems(["framework=Security", library]),
                                 [f"links {library}"])

    def test_linked_libraries_from_cargo_messages(self):
        messages = "\n".join([
            '{"reason":"compiler-artifact","target":{"name":"x"}}',
            '{"reason":"build-script-executed","package_id":"a","linked_libs":'
            '["framework=Security","framework=CoreFoundation"],"linked_paths":[]}',
            'not json',
            '{"reason":"build-script-executed","package_id":"b","linked_libs":["c++"]}',
        ])
        self.assertEqual(APPLE.linked_libraries(messages),
                         ["framework=Security", "framework=CoreFoundation", "c++"])

    def test_package_wiring(self):
        good = (APPLE.KORAKIT / "Package.swift").read_text()
        self.assertEqual(APPLE.package_problems(good), [])
        probe_product = good.replace(
            'products: [.library(name: "KoraKit", targets: ["KoraKit"])],',
            'products: [.library(name: "KoraKit", targets: ["KoraKit"]),\n'
            '               .executable(name: "KoraKitProbe", targets: ["KoraKitProbe"])],')
        self.assertEqual(APPLE.package_problems(probe_product),
                         ["KoraKitProbe is a product"])
        support = good.replace(
            '.product(name: "KafkadeProtection", package: "kafkade-core"),\n            ],\n'
            '            linkerSettings',
            '.product(name: "KafkadeProtection", package: "kafkade-core"),\n'
            '                .product(name: "KafkadeTestSupport", package: "kafkade-core"),\n'
            '            ],\n            linkerSettings', 1)
        self.assertNotEqual(support, good)
        self.assertEqual(APPLE.package_problems(support),
                         ["KafkadeTestSupport reaches a target that isn't a test"])

    def test_memory_backend_symbols(self):
        # Every final app, Debug and Release: the exported in-memory constructor
        # and the memory backend's own constructor (spec 006 FR-009).
        self.assertEqual(APPLE.memory_backend_problems(
            b"kafkade_store6engine32keep_temporary_storage_in_memory"), [])
        for marker in (b"7LibraryC8inMemoryACyKFZ", b"7Library15memory_with_ids"):
            with self.subTest(marker=marker):
                self.assertEqual(len(APPLE.memory_backend_problems(b"x " + marker + b" y")), 1)
        # Release apps also lack the in-memory store itself.
        self.assertEqual(APPLE.symbol_problems(b"12kora_library6memory11MemoryStore3new"),
                         ["MemoryStore"])

    def test_forbidden_symbols(self):
        self.assertEqual(APPLE.symbol_problems(b"kora binary with CCCrypt"), [])
        for marker in APPLE.FORBIDDEN_SYMBOLS:
            with self.subTest(marker=marker):
                found = APPLE.symbol_problems(b"prefix " + marker + b" suffix")
                self.assertEqual(len(found), 1)


class InterruptionSequenceTests(unittest.TestCase):
    """spec 006 T060 and T088: the stopped-write sequence and the scan's precondition."""

    def test_ordinary_run_skips_the_sequence(self):
        command = APPLE.ui_test_command("DEVICE", "com.kafkade.kora", Path("/r.xcresult"))
        self.assertIn("-skip-testing:KoraUITests/InterruptionTests", command)
        self.assertEqual(command[:2], ["xcodebuild", "test"])
        step = APPLE.ui_test_command("DEVICE", "com.kafkade.kora", Path("/r.xcresult"),
                                     only="testBaseline")
        self.assertEqual(step[:2], ["xcodebuild", "test-without-building"])
        self.assertIn("-only-testing:KoraUITests/InterruptionTests/testBaseline", step)
        self.assertNotIn("-skip-testing:KoraUITests/InterruptionTests", step)

    def test_steps_run_in_order_with_both_variants(self):
        names = [name for steps in APPLE.INTERRUPTION_STEPS for name in steps]
        self.assertEqual(names, [
            "testBaseline", "testRefreshPausesInWrite", "testRecoverAfterPause",
            "testImportBaseline", "testImportPausesInWrite", "testRecoverAfterImportPause",
        ])

    def test_fixture_database_must_exist_and_hold_data(self):
        with tempfile.TemporaryDirectory() as root:
            container = Path(root)
            self.assertIsNone(APPLE.fixture_database(container))
            folder = container / "Library/Application Support/kora-uitest/libraries/abc"
            folder.mkdir(parents=True)
            (folder / "library.db").write_bytes(b"")
            self.assertIsNone(APPLE.fixture_database(container))
            (folder / "library.db").write_bytes(b"pages")
            self.assertEqual(APPLE.fixture_database(container), folder / "library.db")
            # The apps' own library is never the fixture.
            other = container / "Library/Application Support/kora/libraries/abc"
            other.mkdir(parents=True)
            (other / "library.db").write_bytes(b"pages")
            self.assertEqual(APPLE.fixture_database(container), folder / "library.db")

    def test_a_stopped_write_is_proved_before_recovery(self):
        good = dict(running=False, journal=b"journal", before="a", after="b")
        self.assertEqual(APPLE.interruption_problems(**good), [])
        cases = {
            "running": dict(good, running=True),
            "no journal": dict(good, journal=None),
            "empty journal": dict(good, journal=b""),
            "database unchanged": dict(good, after="a"),
            "no database": dict(good, after=None),
        }
        for name, case in cases.items():
            with self.subTest(name=name):
                self.assertEqual(len(APPLE.interruption_problems(**case)), 1, name)
