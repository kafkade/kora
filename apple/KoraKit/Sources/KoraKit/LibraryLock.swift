import Foundation

/// The library lock (spec 006 data-model.md `Library lock`): an exclusive
/// `flock` on an empty file beside the pointer, held from before the first fact
/// is read for as long as this process has the library. The system releases it
/// when the process ends. A second process waits up to `timeout`, then gets
/// `busy` (contracts/launch.md § The lock, research R24).
public final class LibraryLock: @unchecked Sendable {
    public enum Failure: Error, Equatable, Sendable {
        /// Another process holds the lock.
        case busy
        /// The lock file couldn't be opened or locked.
        case failed
    }

    private let path: String
    private let mutex = NSLock()
    private var descriptor: Int32 = -1

    public init(file: URL) {
        path = file.path
    }

    deinit {
        if descriptor >= 0 { close(descriptor) }
    }

    /// Whether this object holds the lock.
    public var isHeld: Bool {
        mutex.withLock { descriptor >= 0 }
    }

    /// Takes the lock, waiting up to `timeout` for another process to release it.
    public func acquire(timeout: TimeInterval = 5) -> Result<Void, Failure> {
        mutex.withLock {
            if descriptor >= 0 { return .success(()) }
            let file = open(path, O_RDWR | O_CREAT | O_CLOEXEC, 0o600)
            guard file >= 0 else { return .failure(.failed) }
            let deadline = Date().addingTimeInterval(timeout)
            while true {
                if flock(file, LOCK_EX | LOCK_NB) == 0 {
                    descriptor = file
                    return .success(())
                }
                let error = errno
                guard error == EWOULDBLOCK || error == EINTR else {
                    close(file)
                    return .failure(.failed)
                }
                if Date() >= deadline {
                    close(file)
                    return .failure(.busy)
                }
                usleep(50_000)
            }
        }
    }

    /// Releases the lock, if held.
    public func release() {
        mutex.withLock {
            guard descriptor >= 0 else { return }
            close(descriptor)
            descriptor = -1
        }
    }
}
