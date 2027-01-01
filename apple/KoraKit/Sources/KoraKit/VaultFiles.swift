import Foundation

/// What reading a file found.
public enum FileRead: Equatable, Sendable {
    case absent
    case bytes(Data)
    case unreadable
}

/// What listing a folder found: names only, never a file opened.
public enum FolderNames: Equatable, Sendable {
    case absent
    case names([String])
    case unreadable
}

/// The few file operations `LibraryVault` makes outside the library's folder:
/// the pointer, the folders, and syncing them (spec 006 contracts/launch.md).
/// A protocol, so tests can fail each step. Errors are reduced to categories
/// by the vault and dropped.
public protocol VaultFiles: Sendable {
    /// Creates `folder` and any missing parents; nothing if it exists.
    func makeFolder(_ folder: URL) throws
    func read(_ file: URL) -> FileRead
    func names(in folder: URL) -> FolderNames
    /// Writes `data` to a new file beside `file`, synced, and returns it.
    func writeBeside(_ data: Data, for file: URL) throws -> URL
    /// Renames `temporary` over `file`.
    func replace(_ file: URL, with temporary: URL) throws
    /// Syncs a folder, so the names in it are on disk.
    func syncFolder(_ folder: URL) throws
    /// Removes `folder` only if it is empty.
    func removeEmptyFolder(_ folder: URL) throws
    /// Removes `file`; nothing if it isn't there.
    func removeFile(_ file: URL) throws
}

/// The device's file system, through POSIX calls so every write is synced.
public struct SystemVaultFiles: VaultFiles {
    public init() {}

    public func makeFolder(_ folder: URL) throws {
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
    }

    public func read(_ file: URL) -> FileRead {
        let descriptor = open(file.path, O_RDONLY | O_CLOEXEC)
        guard descriptor >= 0 else { return errno == ENOENT ? .absent : .unreadable }
        defer { close(descriptor) }
        var data = Data()
        var buffer = [UInt8](repeating: 0, count: 4096)
        while true {
            let count = buffer.withUnsafeMutableBytes { Darwin.read(descriptor, $0.baseAddress, $0.count) }
            if count < 0 {
                if errno == EINTR { continue }
                return .unreadable
            }
            if count == 0 { return .bytes(data) }
            data.append(contentsOf: buffer[..<count])
            // A pointer is a few lines; anything this large isn't one.
            if data.count > 65_536 { return .bytes(data) }
        }
    }

    public func names(in folder: URL) -> FolderNames {
        guard let directory = opendir(folder.path) else {
            return errno == ENOENT ? .absent : .unreadable
        }
        defer { closedir(directory) }
        var names: [String] = []
        while let entry = readdir(directory) {
            let name = withUnsafeBytes(of: entry.pointee.d_name) { raw in
                String(decoding: raw.prefix(Int(entry.pointee.d_namlen)), as: UTF8.self)
            }
            if name != "." && name != ".." { names.append(name) }
        }
        return .names(names.sorted())
    }

    public func writeBeside(_ data: Data, for file: URL) throws -> URL {
        let temporary = file.deletingLastPathComponent()
            .appendingPathComponent(file.lastPathComponent + ".writing")
        let descriptor = open(temporary.path, O_WRONLY | O_CREAT | O_TRUNC | O_CLOEXEC, 0o600)
        guard descriptor >= 0 else { throw POSIXError.current }
        defer { close(descriptor) }
        var written = 0
        while written < data.count {
            let count = data.withUnsafeBytes { bytes in
                write(descriptor, bytes.baseAddress! + written, data.count - written)
            }
            if count < 0 {
                if errno == EINTR { continue }
                throw POSIXError.current
            }
            written += count
        }
        guard fsync(descriptor) == 0 else { throw POSIXError.current }
        return temporary
    }

    public func replace(_ file: URL, with temporary: URL) throws {
        guard rename(temporary.path, file.path) == 0 else { throw POSIXError.current }
    }

    public func syncFolder(_ folder: URL) throws {
        let descriptor = open(folder.path, O_RDONLY | O_CLOEXEC)
        guard descriptor >= 0 else { throw POSIXError.current }
        defer { close(descriptor) }
        guard fsync(descriptor) == 0 else { throw POSIXError.current }
    }

    public func removeEmptyFolder(_ folder: URL) throws {
        // rmdir removes only an empty folder.
        guard rmdir(folder.path) == 0 || errno == ENOENT else { throw POSIXError.current }
    }

    public func removeFile(_ file: URL) throws {
        guard unlink(file.path) == 0 || errno == ENOENT else { throw POSIXError.current }
    }
}

extension POSIXError {
    /// The current `errno`, as an error with its code only.
    static var current: POSIXError {
        POSIXError(POSIXErrorCode(rawValue: errno) ?? .EIO)
    }
}
