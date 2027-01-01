import Foundation
import KafkadeProtection

/// Reads and applies the library folder's protection (spec 006 data-model.md
/// `Library folder.protection` and `Library folder.excluded_from_backup`).
/// `LibraryVault` calls it only while this process holds no connection to the
/// library: in the facts stage and create step 2 (research R52). A protocol,
/// so tests can fake it.
public protocol FolderProtecting: Sendable {
    /// Read-only: `noFolder` when the folder doesn't exist.
    func check(_ folder: URL) -> Protection
    /// Applies the protection class and backup exclusion; `false` if any part failed.
    func apply(_ folder: URL) -> Bool
}

/// `FolderProtecting` over kafkade-core's `FileProtector`.
public struct FolderProtection: FolderProtecting {
    /// Where the rules are checked: the class is reported only on an iPhone.
    public enum Platform: Sendable {
        case iPhone
        /// The class is unreported; accepted here and recorded apart, never
        /// device evidence.
        case simulator
        /// No protection classes; the class is unreported and accepted.
        case mac

        public static var current: Platform {
            #if os(macOS)
            .mac
            #elseif targetEnvironment(simulator)
            .simulator
            #else
            .iPhone
            #endif
        }
    }

    /// The class every entry must have on an iPhone (ADR-014).
    static let required: FileProtection = .completeUntilFirstUserAuthentication

    private let protector: FileProtector
    private let platform: Platform

    public init(platform: Platform = .current) {
        protector = FileProtector()
        self.platform = platform
    }

    public func check(_ folder: URL) -> Protection {
        var isFolder: ObjCBool = false
        guard FileManager.default.fileExists(atPath: folder.path, isDirectory: &isFolder) else {
            return .noFolder
        }
        guard isFolder.boolValue else { return .unreadable }
        return Self.evaluate(protector.inspect(folder), root: folder, platform: platform)
    }

    public func apply(_ folder: URL) -> Bool {
        switch protector.protect(folder, with: Self.required) {
        case .applied, .notSupported: break
        case .failed: return false
        }
        return protector.excludeFromBackup(folder) == .applied
    }

    /// The rules over a read-back report: a folder the inspector couldn't read,
    /// or a report without the folder itself, is `unreadable`; any entry not
    /// excluded from backups, or on an iPhone without the required class, is
    /// `notHeld` (spec 008 FR-006).
    static func evaluate(_ inspection: FolderInspection, root: URL, platform: Platform)
        -> Protection
    {
        guard case let .inspected(report) = inspection else { return .unreadable }
        guard report.keys.contains(where: { $0.path == root.path }) else { return .unreadable }
        for inspection in report.values {
            guard inspection.excludedFromBackup else { return .notHeld }
            if platform == .iPhone, inspection.protection != required { return .notHeld }
        }
        return .held
    }
}
