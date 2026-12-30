// A test-only executable, never a product (spec 006 contracts/library-boundary.md):
// runs the real LibraryLock and LibraryVault in a second process, so
// LibraryLockTests on the Mac can launch two at once (D2, research R24).
//
//     KoraKitProbe vault <root> <keychain folder> [hold | write]
//     KoraKitProbe open <library folder> <key as hex>
//
// `vault` runs a launch and prints its outcome on one line; with `hold` or
// `write` it then keeps the library (writing, with `write`) until its standard
// input closes. `open` opens a library directly, bypassing kora's lock (the
// L28 check), and prints the outcome. KORA_PROBE_LOCK_TIMEOUT (seconds) shortens
// the lock's wait and the Busy retry's delay, so tests needn't wait 11 seconds.
// Made-up data only.

import Foundation
import KafkadeKeychain
import KoraKit

/// A Keychain kept as files in a folder, so two processes share it. Saving
/// without replacing is atomic (`O_EXCL`). Tests only.
struct FileKeychain: KeychainStore {
    let folder: URL

    private func file(_ item: KeychainItem) -> URL {
        folder.appendingPathComponent("\(item.service).\(item.accessGroup).\(item.name)")
    }

    func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult {
        let path = file(item).path
        let flags = O_WRONLY | O_CREAT | (replacing ? O_TRUNC : O_EXCL)
        let descriptor = open(path, flags, 0o600)
        guard descriptor >= 0 else { return errno == EEXIST ? .alreadyExists : .failed(-1) }
        defer { close(descriptor) }
        let written = bytes.withUnsafeBytes { write(descriptor, $0.baseAddress, bytes.count) }
        return written == bytes.count && fsync(descriptor) == 0 ? .saved : .failed(-1)
    }

    func read(_ item: KeychainItem, prompt: String?) -> ReadResult {
        guard let bytes = FileManager.default.contents(atPath: file(item).path) else {
            return .missing
        }
        return .found(bytes)
    }

    func delete(_ item: KeychainItem) -> DeleteResult {
        try? FileManager.default.removeItem(at: file(item))
        return .deleted
    }
}

func say(_ line: String) {
    FileHandle.standardOutput.write(Data((line + "\n").utf8))
}

func describe(_ failure: StartupFailure) -> String {
    "failed \(failure.phase) \(failure.category)"
}

/// Blocks until the test closes this process's standard input.
func waitForStandardInput() {
    _ = FileHandle.standardInput.readDataToEndOfFile()
}

let feed = Data("""
    <?xml version="1.0"?><rss version="2.0"><channel><title>PROBE Show</title>
    <item><title>PROBE Episode</title><guid>probe-1</guid>
    <enclosure url="https://probe.invalid/1.mp3" type="audio/mpeg" length="1"/></item>
    </channel></rss>
    """.utf8)

let timeout = ProcessInfo.processInfo.environment["KORA_PROBE_LOCK_TIMEOUT"].flatMap(Double.init)
let arguments = CommandLine.arguments
switch arguments.dropFirst().first {
case "vault" where arguments.count >= 4:
    let vault = LibraryVault(
        location: LibraryLocation(root: URL(fileURLWithPath: arguments[2], isDirectory: true)),
        keychain: FileKeychain(folder: URL(fileURLWithPath: arguments[3], isDirectory: true)),
        accessGroup: "probe.group", service: LibraryItems.uiTestService,
        protection: FolderProtection(platform: .mac),
        lockTimeout: timeout ?? 5, busyRetryDelay: timeout.map { .seconds($0) } ?? .seconds(1))
    let mode = arguments.count > 4 ? arguments[4] : ""
    switch await vault.open() {
    case let .opened(library, _):
        say("opened")
        if mode == "write" {
            let writer = Thread {
                var n = 0
                while true {
                    n += 1
                    _ = try? library.addShow(address: "https://probe.invalid/\(n).xml",
                                             bytes: feed)
                }
            }
            writer.start()
        }
        if mode == "hold" || mode == "write" { waitForStandardInput() }
    case .waitingForUnlock:
        say("waiting")
    case let .failed(failure):
        say(describe(failure))
    }
case "open" where arguments.count == 4:
    var key = Data()
    var hex = Substring(arguments[3])
    while hex.count >= 2, let byte = UInt8(hex.prefix(2), radix: 16) {
        key.append(byte)
        hex = hex.dropFirst(2)
    }
    do {
        _ = try Library.open(folder: arguments[2], key: key)
        say("opened")
    } catch {
        say(describe(StartupFailure(boundaryError: error)))
    }
default:
    say("usage")
    exit(2)
}
