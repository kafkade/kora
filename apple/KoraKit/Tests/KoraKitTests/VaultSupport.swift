import Foundation
import KafkadeKeychain
import KafkadeTestSupport
@testable import KoraKit

/// A new folder in the system's temporary folder, removed when dropped.
final class TemporaryRoot: @unchecked Sendable {
    let url: URL

    init() {
        url = FileManager.default.temporaryDirectory
            .appendingPathComponent("kora-vault-\(UUID().uuidString)", isDirectory: true)
    }

    deinit {
        try? FileManager.default.removeItem(at: url)
    }
}

/// A `FolderProtecting` stand-in: `held` for any existing folder unless told
/// otherwise, recording every call.
final class FakeProtection: FolderProtecting, @unchecked Sendable {
    private let lock = NSLock()
    private var checkResult: Protection?
    private var applies = true
    private(set) var calls: [String] = []
    let log: EventLog?

    init(log: EventLog? = nil) {
        self.log = log
    }

    func check(_ folder: URL) -> Protection {
        let exists = FileManager.default.fileExists(atPath: folder.path)
        return lock.withLock {
            calls.append("check")
            log?.add("protection.check")
            guard exists else { return .noFolder }
            return checkResult ?? .held
        }
    }

    func apply(_ folder: URL) -> Bool {
        lock.withLock {
            calls.append("apply")
            log?.add("protection.apply")
            return applies
        }
    }

    func reportOnCheck(_ result: Protection) { lock.withLock { checkResult = result } }
    func failApply() { lock.withLock { applies = false } }
}

/// The order things happened in.
final class EventLog: @unchecked Sendable {
    private let lock = NSLock()
    private var events: [String] = []

    func add(_ event: String) { lock.withLock { events.append(event) } }
    var all: [String] { lock.withLock { events } }
}

/// The real file system, failing chosen steps and recording each.
final class FaultyFiles: VaultFiles, @unchecked Sendable {
    enum Step: Hashable { case writeBeside, replace, syncRoot }

    private let real = SystemVaultFiles()
    private let lock = NSLock()
    private let root: URL
    private let log: EventLog?
    /// Steps to fail, each on its nth call from now (1 is the next).
    private var failures: [Step: [Int]] = [:]
    private var counts: [Step: Int] = [:]

    init(root: URL, log: EventLog? = nil) {
        self.root = root
        self.log = log
    }

    /// Fails `step` on its `nth` call from now, and on `times - 1` calls after it.
    func fail(_ step: Step, nth: Int = 1, times: Int = 1) {
        lock.withLock {
            let base = counts[step, default: 0]
            failures[step, default: []] += (0..<times).map { base + nth + $0 }
        }
    }

    private func shouldFail(_ step: Step) -> Bool {
        lock.withLock {
            counts[step, default: 0] += 1
            return failures[step, default: []].contains(counts[step]!)
        }
    }

    func makeFolder(_ folder: URL) throws {
        log?.add("makeFolder \(folder.lastPathComponent)")
        try real.makeFolder(folder)
    }

    func read(_ file: URL) -> FileRead { real.read(file) }
    func names(in folder: URL) -> FolderNames { real.names(in: folder) }

    func writeBeside(_ data: Data, for file: URL) throws -> URL {
        if shouldFail(.writeBeside) { throw POSIXError(.EIO) }
        return try real.writeBeside(data, for: file)
    }

    func replace(_ file: URL, with temporary: URL) throws {
        if shouldFail(.replace) { throw POSIXError(.EIO) }
        try real.replace(file, with: temporary)
        let state = (try? readPointer(bytes: try Data(contentsOf: file)))?.kind
        log?.add("pointer \(state.map { "\($0)" } ?? "?")")
    }

    func syncFolder(_ folder: URL) throws {
        if folder.standardizedFileURL == root.standardizedFileURL, shouldFail(.syncRoot) {
            throw POSIXError(.EIO)
        }
        log?.add("sync \(folder.lastPathComponent)")
        try real.syncFolder(folder)
    }

    func removeEmptyFolder(_ folder: URL) throws { try real.removeEmptyFolder(folder) }
    func removeFile(_ file: URL) throws { try real.removeFile(file) }
}

/// A Keychain double that records saves, and any existence check or listing,
/// in an `EventLog`.
final class LoggingKeychain: KeychainStore, @unchecked Sendable {
    let inner: KeychainDouble
    let log: EventLog

    init(_ inner: KeychainDouble, log: EventLog) {
        self.inner = inner
        self.log = log
    }

    func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult {
        log.add("keychain.save")
        return inner.save(bytes, as: item, replacing: replacing)
    }

    func read(_ item: KeychainItem, prompt: String?) -> ReadResult { inner.read(item, prompt: prompt) }
    func delete(_ item: KeychainItem) -> DeleteResult { inner.delete(item) }

    /// Logged, so tests can show launch never asks (spec 008 D3).
    func exists(_ item: KeychainItem) -> ExistsResult {
        log.add("keychain.exists")
        return inner.exists(item)
    }

    func list(service: String, accessGroup: String) -> ListResult {
        log.add("keychain.list")
        return inner.list(service: service, accessGroup: accessGroup)
    }
}

/// A device for the vault: a temporary root, a Keychain double and a fake
/// protection, all made up.
struct VaultDevice {
    static let group = "test.kora.group"

    let root = TemporaryRoot()
    let keychain = KeychainDouble()
    let protection: FakeProtection
    let log: EventLog

    init(log: EventLog = EventLog()) {
        self.log = log
        protection = FakeProtection(log: log)
    }

    var location: LibraryLocation { LibraryLocation(root: root.url) }

    func vault(files: (any VaultFiles)? = nil, keychain: (any KeychainStore)? = nil,
               lockTimeout: TimeInterval = 0.2, retry: Duration = .milliseconds(50)) -> LibraryVault
    {
        LibraryVault(location: location, keychain: keychain ?? self.keychain,
                     accessGroup: Self.group, service: LibraryItems.uiTestService,
                     protection: protection, files: files ?? SystemVaultFiles(),
                     lockTimeout: lockTimeout, busyRetryDelay: retry)
    }

    /// Opens through a new vault; the caller closes it.
    func launch(files: (any VaultFiles)? = nil) async -> (LibraryVault, VaultOutcome) {
        let vault = vault(files: files)
        return (vault, await vault.open())
    }

    /// Opens, checks it opened, and closes again.
    @discardableResult
    func launchAndClose() async -> [StartupNotice]? {
        let (vault, outcome) = await launch()
        guard case let .opened(_, notices) = outcome else { return nil }
        await vault.close()
        return notices
    }

    var pointer: PointerRead? {
        guard let bytes = try? Data(contentsOf: location.pointer) else { return nil }
        return try? readPointer(bytes: bytes)
    }

    func writePointer(_ id: Data, _ state: PointerState, startedAgain: Bool = false) throws {
        try FileManager.default.createDirectory(at: root.url, withIntermediateDirectories: true)
        try pointerBytes(libraryId: id, state: state, startedAgain: startedAgain)
            .write(to: location.pointer)
    }

    func item(_ id: Data) -> KeychainItem {
        LibraryItems.databaseKey(library: id, service: LibraryItems.uiTestService,
                                 accessGroup: Self.group)!
    }

    func key(_ id: Data) -> Data? {
        if case let .found(bytes) = keychain.read(item(id), prompt: nil) { return bytes }
        return nil
    }

    func libraryFolders() -> [String] {
        ((try? FileManager.default.contentsOfDirectory(atPath: location.libraries.path)) ?? [])
            .sorted()
    }

    /// Every file under the root, by relative path, with its bytes, and the
    /// key item for `id`, if any: compared byte for byte before and after.
    /// The empty lock file, which every launch takes, isn't counted.
    func snapshot(_ id: Data? = nil) -> [String: Data] {
        var files: [String: Data] = [:]
        let base = root.url.standardizedFileURL.path
        if let walker = FileManager.default.enumerator(atPath: base) {
            for case let path as String in walker where path != "library.lock" {
                var isFolder: ObjCBool = false
                let full = base + "/" + path
                FileManager.default.fileExists(atPath: full, isDirectory: &isFolder)
                files[path] = isFolder.boolValue ? Data("folder".utf8)
                    : (FileManager.default.contents(atPath: full) ?? Data())
            }
        }
        if let id, let key = key(id) { files["keychain"] = key }
        return files
    }
}

/// An encrypted library in its own temporary folder, for the tests that used
/// a library in memory before spec 006 PR 3. The folders are removed when the
/// test process exits.
enum TestLibrary {
    /// A made-up key; never a real one.
    static let key = Data(repeating: 0x6b, count: 32)

    private static let parent: URL = {
        let url = FileManager.default.temporaryDirectory
            .appendingPathComponent("kora-korakit-tests-\(getpid())", isDirectory: true)
        atexit { try? FileManager.default.removeItem(at: TestLibrary.parent) }
        return url
    }()

    /// A new, empty library over the encrypted store.
    static func library() throws -> Library {
        let folder = parent.appendingPathComponent(UUID().uuidString, isDirectory: true)
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        return try Library.create(folder: folder.path, key: key)
    }

    static func service() throws -> LibraryService {
        LibraryService(library: try library())
    }

    /// A model over a new library, as the apps' model is once opened.
    @MainActor
    static func model(makeTransport: @escaping @MainActor () -> any FeedTransport,
                      adjustEpisodes: @escaping @MainActor ([EpisodeItem]) -> [EpisodeItem] = { $0 })
        -> LibraryModel
    {
        LibraryModel(service: try? service(), makeTransport: makeTransport,
                     adjustEpisodes: adjustEpisodes)
    }
}
