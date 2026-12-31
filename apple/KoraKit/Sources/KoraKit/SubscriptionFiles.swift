import Foundation

/// The OPML files the listener chooses and saves (spec 004 contracts/screens.md
/// § Files): checked by size before reading, read once into memory, and never
/// kept, copied or bookmarked.
public enum SubscriptionFiles {
    /// The largest file kora reads (spec 004 data-model.md Limits); the same
    /// limit as the shared core's.
    public static let maximumBytes = 10 * 1024 * 1024

    /// The suggested name for an export: no titles or dates.
    public static let exportName = "kora subscriptions.opml"

    /// Reads a chosen file. Over 10 MiB it is refused from its size alone,
    /// before any byte is read.
    public static func read(_ file: URL) -> Result<Data, LibraryFailure> {
        guard let size = (try? file.resourceValues(forKeys: [.fileSizeKey]))?.fileSize else {
            return .failure(.fileUnreadable)
        }
        guard size <= maximumBytes else { return .failure(.opml(.tooLarge)) }
        guard let data = try? Data(contentsOf: file) else { return .failure(.fileUnreadable) }
        guard data.count <= maximumBytes else { return .failure(.opml(.tooLarge)) }
        return .success(data)
    }
}

/// kora's temporary folder, emptied after an import or export is saved,
/// cancelled or fails, and at launch (contracts/screens.md § Files), so no copy
/// of a subscription list stays behind.
public enum TemporaryFiles {
    /// Removes everything in `folder`, leaving the folder.
    public static func empty(_ folder: URL) {
        let names = (try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? []
        for name in names {
            try? FileManager.default.removeItem(at: folder.appendingPathComponent(name))
        }
    }

    /// Empties this app's own temporary folder. Only inside the app's sandbox,
    /// where the folder is kora's alone; elsewhere, such as in tests on the
    /// Mac, it is shared with other programs and left alone.
    public static func emptyOwnFolder() {
        #if os(macOS)
        guard ProcessInfo.processInfo.environment["APP_SANDBOX_CONTAINER_ID"] != nil else { return }
        #endif
        empty(FileManager.default.temporaryDirectory)
    }
}
