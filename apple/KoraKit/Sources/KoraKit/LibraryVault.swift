import Foundation
import KafkadeKeychain

/// Where kora keeps its library on the device (spec 006 data-model.md § Files
/// on the device): the lock, the pointer and `libraries/`.
public struct LibraryLocation: Sendable {
    /// `Application Support/kora/`, or the UI test fixture's folder.
    public let root: URL

    public init(root: URL) {
        self.root = root
    }

    /// `Application Support/<folder>/` in this app's container.
    public static func applicationSupport(folder: String = "kora") -> LibraryLocation? {
        guard let support = FileManager.default.urls(for: .applicationSupportDirectory,
                                                     in: .userDomainMask).first
        else { return nil }
        return LibraryLocation(root: support.appendingPathComponent(folder, isDirectory: true))
    }

    var lock: URL { root.appendingPathComponent("library.lock") }
    var pointer: URL { root.appendingPathComponent("library-pointer") }
    var libraries: URL { root.appendingPathComponent("libraries", isDirectory: true) }

    /// A library's folder, named by Rust from its id.
    func folder(_ library: Data) -> URL? {
        (try? libraryFolderName(libraryId: library))
            .map { libraries.appendingPathComponent($0, isDirectory: true) }
    }
}

/// Why kora has no library open: a phase, a category and whether the database rolled
/// back an unfinished write first (spec 006 data-model.md `OpenFailure`). Holds
/// no text; Swift words it (`LibraryMessages`).
public struct StartupFailure: Error, Equatable, Hashable, Sendable {
    public enum Phase: Equatable, Hashable, Sendable {
        /// Decided before any write: nothing changed, except after a rollback.
        case refused
        /// A create step stopped; the next launch decides again from the disk.
        case creationFailed
        /// An accepted library failed while being prepared.
        case maintenanceFailed
    }

    public let phase: Phase
    public let category: Refusal
    public let rolledBack: Bool

    public init(phase: Phase, category: Refusal, rolledBack: Bool = false) {
        self.phase = phase
        self.category = category
        self.rolledBack = rolledBack && phase == .refused
    }

    static func refused(_ category: Refusal) -> StartupFailure {
        StartupFailure(phase: .refused, category: category)
    }

    /// Rust's failure, or `Failed` for anything else, including a caught panic.
    public init(boundaryError error: any Error) {
        switch error as? OpenFailure {
        case let .Refused(category, rolledBack)?:
            self.init(phase: .refused, category: category, rolledBack: rolledBack)
        case let .CreationFailed(category)?:
            self.init(phase: .creationFailed, category: category)
        case let .MaintenanceFailed(category)?:
            self.init(phase: .maintenanceFailed, category: category)
        case nil:
            self.init(phase: .refused, category: .failed)
        }
    }
}

/// A notice shown once after the library opens (spec 006 data-model.md
/// `OpenNotices`, `StartupNotice`).
public enum StartupNotice: Hashable, Sendable {
    /// An interrupted write was rolled back (L13).
    case journalRepaired
    /// The key check was written again (L10).
    case keyCheckRepaired
    /// A new, empty library replaced one that is gone, with its key; kept in
    /// the pointer until dismissed.
    case startedAgain
}

/// What a launch came to.
public enum VaultOutcome: Sendable {
    /// The library is open and handed to the app, with the notices to show.
    case opened(Library, [StartupNotice])
    /// The key can't be read until the device is unlocked (row A9).
    case waitingForUnlock
    case failed(StartupFailure)
}

/// What opens the library for `LibraryModel`: `LibraryVault`, or a stand-in in
/// tests.
public protocol LibraryOpening: Sendable {
    func open() async -> VaultOutcome
    @discardableResult func dismissStartedAgain() async -> Bool
}

/// Finds, creates or opens the device's one library at launch and on Try again
/// (spec 006 contracts/launch.md), under `LibraryLock`. Rust decides every
/// step; this only gathers facts, follows the steps, and moves bytes between
/// the pointer file, the Keychain and Rust. It keeps no key after a call
/// returns, writes nothing inside the library's folder, deletes no key item
/// and removes only an empty folder.
public actor LibraryVault: LibraryOpening {
    private let location: LibraryLocation
    private let keychain: any KeychainStore
    private let accessGroup: String?
    private let service: String
    private let protection: any FolderProtecting
    private let files: any VaultFiles
    private let lock: LibraryLock
    private let lockTimeout: TimeInterval
    private let busyRetryDelay: Duration
    /// The open library's id, while this vault holds the lock for it.
    private var openLibrary: Data?

    public init(location: LibraryLocation, keychain: any KeychainStore, accessGroup: String?,
                service: String = LibraryItems.service,
                protection: any FolderProtecting = FolderProtection(),
                files: any VaultFiles = SystemVaultFiles(),
                lockTimeout: TimeInterval = 5, busyRetryDelay: Duration = .seconds(1))
    {
        self.location = location
        self.keychain = keychain
        self.accessGroup = accessGroup
        self.service = service
        self.protection = protection
        self.files = files
        lock = LibraryLock(file: location.lock)
        self.lockTimeout = lockTimeout
        self.busyRetryDelay = busyRetryDelay
    }

    /// Runs a launch from the lock and the facts; `Busy` is retried once after
    /// a second before it is reported (contracts/launch.md § Busy).
    public func open() async -> VaultOutcome {
        let first = attempt()
        guard case let .failed(failure) = first, failure.category == .busy else { return first }
        try? await Task.sleep(for: busyRetryDelay)
        return attempt()
    }

    /// Removes the old library's folder before starting again (rows A15 and
    /// A21), only when it is empty but for the lease's file: that file goes too,
    /// while this process holds the library's lease, so no other process is
    /// using it (spec 008 plan Revision 2). A folder that isn't there is fine.
    private func removeOldFolder(_ folder: URL) -> StartupFailure? {
        guard FileManager.default.fileExists(atPath: folder.path) else { return nil }
        let hold: LibraryFolderHold
        do {
            hold = try holdLibraryFolder(folder: folder.path)
        } catch {
            return StartupFailure(boundaryError: error)
        }
        return withExtendedLifetime(hold) {
            do {
                try files.removeFile(folder.appendingPathComponent(try hold.leaseFileName()))
                try files.removeEmptyFolder(folder)
                return nil
            } catch {
                return StartupFailure(phase: .creationFailed, category: Self.category(error))
            }
        }
    }

    /// Releases the lock. The caller must have dropped the library first.
    public func close() {
        openLibrary = nil
        lock.release()
    }

    /// Rewrites the pointer without the startup notice, once the listener has
    /// dismissed it. Only while this vault has the library open.
    @discardableResult
    public func dismissStartedAgain() -> Bool {
        guard let id = openLibrary, lock.isHeld,
              case let .bytes(bytes) = files.read(location.pointer),
              let pointer = try? readPointer(bytes: bytes),
              pointer.kind == .created, pointer.libraryId == id
        else { return false }
        guard pointer.startedAgain else { return true }
        return writePointer(id, .created, startedAgain: false, phase: .maintenanceFailed) == nil
    }

    private func attempt() -> VaultOutcome {
        close()
        guard let accessGroup else { return .failed(.refused(.noAccessGroup)) }
        do {
            try files.makeFolder(location.root)
        } catch {
            return .failed(.refused(Self.category(error)))
        }
        switch lock.acquire(timeout: lockTimeout) {
        case .success: break
        case .failure(.busy): return .failed(.refused(.busy))
        case .failure(.failed): return .failed(.refused(.failed))
        }
        let outcome = decide(accessGroup: accessGroup)
        if case .opened = outcome {} else { close() }
        return outcome
    }

    // MARK: Facts and table A

    private func decide(accessGroup: String) -> VaultOutcome {
        // Stage 1: the pointer.
        let pointer: PointerRead
        do {
            switch files.read(location.pointer) {
            case .absent: pointer = try readPointer(bytes: nil)
            case let .bytes(bytes): pointer = try readPointer(bytes: bytes)
            case .unreadable:
                pointer = PointerRead(kind: .unreadable, libraryId: nil, startedAgain: false)
            }
        } catch {
            return .failed(.refused(.failed))
        }

        // Stage 2: names, protection and the key item; nothing is written.
        let libraries: LibrariesEntries = switch files.names(in: location.libraries) {
        case .absent: .names(names: [])
        case let .names(names): .names(names: names)
        case .unreadable: .unreadable
        }
        var folderEntries = FolderEntries.absent
        var folderProtection = Protection.noFolder
        var keyFact = KeyFact.missing
        var savedKey: Data?
        if let id = pointer.libraryId {
            guard let folder = location.folder(id),
                  let item = LibraryItems.databaseKey(library: id, service: service,
                                                      accessGroup: accessGroup)
            else { return .failed(.refused(.failed)) }
            switch files.names(in: folder) {
            case .absent: folderEntries = .absent
            case let .names(names): folderEntries = .names(names: names)
            case .unreadable: folderEntries = .unreadable
            }
            if folderEntries != .absent { folderProtection = protection.check(folder) }
            switch keychain.read(item, prompt: nil) {
            case let .found(bytes) where bytes.count == 32:
                keyFact = .found
                savedKey = bytes
            case .found: keyFact = .wrongLength
            case .missing: keyFact = .missing
            case .notAvailableNow: keyFact = .notAvailableNow
            case .cancelled, .authenticationFailed, .noLongerUsable, .failed: keyFact = .failed
            }
        }

        // Stage 3: Rust decides.
        let step: LaunchStep
        do {
            step = try planLaunch(facts: LaunchFacts(
                pointer: pointer, librariesEntries: libraries, folderEntries: folderEntries,
                protection: folderProtection, key: keyFact))
        } catch {
            return .failed(.refused(.failed))
        }

        switch step.kind {
        case .refuse:
            return .failed(.refused(step.refusal ?? .failed))
        case .waitForUnlock:
            return .waitingForUnlock
        case .open:
            guard let id = step.libraryId, let key = savedKey else {
                return .failed(.refused(.failed))
            }
            return open(id, key: key, markCreated: step.markCreated,
                        startedAgain: step.startedAgain)
        case .createFirst, .startAgain:
            if step.removeEmptyFolder, let old = pointer.libraryId {
                guard let folder = location.folder(old) else {
                    return .failed(.init(phase: .creationFailed, category: .failed))
                }
                if let failure = removeOldFolder(folder) { return .failed(failure) }
            }
            guard let id = try? newLibraryId() else {
                return .failed(.init(phase: .creationFailed, category: .noRandomness))
            }
            if let failure = writePointer(id, .creating, startedAgain: step.startedAgain,
                                          phase: .creationFailed)
            {
                return .failed(failure)
            }
            return create(id, savedKey: nil, startedAgain: step.startedAgain,
                          accessGroup: accessGroup)
        case .continueCreating:
            guard let id = step.libraryId else { return .failed(.refused(.failed)) }
            return create(id, savedKey: step.makeKey ? nil : savedKey,
                          startedAgain: step.startedAgain, accessGroup: accessGroup)
        }
    }

    // MARK: Steps

    /// Rows A11 and A16: table B, then maintain; A16 then marks the pointer
    /// `created` before the library is handed over (R40).
    private func open(_ id: Data, key: Data, markCreated: Bool, startedAgain: Bool)
        -> VaultOutcome
    {
        guard let folder = location.folder(id) else { return .failed(.refused(.failed)) }
        let library: Library
        do {
            library = try Library.open(folder: folder.path, key: key)
        } catch {
            return .failed(StartupFailure(boundaryError: error))
        }
        if markCreated,
           let failure = writePointer(id, .created, startedAgain: startedAgain,
                                      phase: .maintenanceFailed)
        {
            return .failed(failure)
        }
        return handOver(library, id: id, startedAgain: startedAgain)
    }

    /// Create steps 2 to 6. A `nil` `savedKey` makes and saves a new key;
    /// otherwise it is the key item an unfinished creation saved (row A18).
    private func create(_ id: Data, savedKey: Data?, startedAgain: Bool, accessGroup: String)
        -> VaultOutcome
    {
        func failed(_ category: Refusal) -> VaultOutcome {
            .failed(StartupFailure(phase: .creationFailed, category: category))
        }
        guard let folder = location.folder(id),
              let item = LibraryItems.databaseKey(library: id, service: service,
                                                  accessGroup: accessGroup)
        else { return failed(.failed) }

        // Step 2: the folder, protected and on disk before any key is saved.
        do {
            try files.makeFolder(folder)
        } catch {
            return failed(Self.category(error))
        }
        guard protection.apply(folder), protection.check(folder) == .held else {
            return failed(.notProtected)
        }
        do {
            try files.syncFolder(location.libraries)
            try files.syncFolder(location.root)
        } catch {
            return failed(Self.category(error))
        }

        // Step 3: the key.
        let key: Data
        if let savedKey {
            key = savedKey
        } else {
            guard let new = try? newDatabaseKey() else { return failed(.noRandomness) }
            switch keychain.save(new, as: item, replacing: false) {
            case .saved: key = new
            case .alreadyExists: return failed(.keyExists)
            case .passcodeNotSet, .failed: return failed(.keyNotSaved)
            }
        }

        // Step 4: Rust creates, and opens what it put at the path.
        let library: Library
        do {
            library = try Library.create(folder: folder.path, key: key)
        } catch {
            return .failed(StartupFailure(boundaryError: error))
        }

        // Step 5: the pointer, durably `created`, before the hand-over.
        if let failure = writePointer(id, .created, startedAgain: startedAgain,
                                      phase: .creationFailed)
        {
            return .failed(failure)
        }
        return handOver(library, id: id, startedAgain: startedAgain)
    }

    private func handOver(_ library: Library, id: Data, startedAgain: Bool) -> VaultOutcome {
        openLibrary = id
        var notices: [StartupNotice] = []
        if let opened = try? library.notices() {
            if opened.journalRepaired { notices.append(.journalRepaired) }
            if opened.keyCheckRepaired { notices.append(.keyCheckRepaired) }
        }
        if startedAgain { notices.append(.startedAgain) }
        return .opened(library, notices)
    }

    /// Writes the pointer durably: beside, synced, renamed, and its folder
    /// synced, retrying that sync once (R40). `nil` when it is on disk.
    private func writePointer(_ id: Data, _ state: PointerState, startedAgain: Bool,
                              phase: StartupFailure.Phase) -> StartupFailure?
    {
        guard let bytes = try? pointerBytes(libraryId: id, state: state,
                                            startedAgain: startedAgain)
        else { return StartupFailure(phase: phase, category: .failed) }
        do {
            let temporary = try files.writeBeside(bytes, for: location.pointer)
            try files.replace(location.pointer, with: temporary)
        } catch {
            return StartupFailure(phase: phase, category: Self.category(error))
        }
        do {
            try files.syncFolder(location.root)
        } catch {
            do {
                try files.syncFolder(location.root)
            } catch {
                return StartupFailure(phase: phase, category: Self.category(error))
            }
        }
        return nil
    }

    /// A file error's category: a full disk or read-only volume is `CantWrite`.
    static func category(_ error: any Error) -> Refusal {
        let error = error as NSError
        switch (error.domain, error.code) {
        case (NSPOSIXErrorDomain, Int(ENOSPC)), (NSPOSIXErrorDomain, Int(EDQUOT)),
             (NSPOSIXErrorDomain, Int(EROFS)),
             (NSCocoaErrorDomain, NSFileWriteOutOfSpaceError),
             (NSCocoaErrorDomain, NSFileWriteVolumeReadOnlyError):
            return .cantWrite
        default:
            return .failed
        }
    }
}
