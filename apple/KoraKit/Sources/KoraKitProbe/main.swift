// A test-only executable, never a product (spec 006 contracts/library-boundary.md):
// runs the real LibraryLock and LibraryVault in a second process, so
// LibraryLockTests on the Mac can launch two at once (D2, research R24).
//
//     KoraKitProbe vault <root> <keychain folder> [hold | write]
//     KoraKitProbe open <library folder> <key as hex>
//     KoraKitProbe keychain-check <keychain folder>
//
// `vault` runs a launch and prints its outcome on one line; with `hold` or
// `write` it then keeps the library (writing, with `write`) until its standard
// input closes. `open` opens a library directly, bypassing kora's lock (the
// L28 check), and prints the outcome. `keychain-check` checks `FileKeychain`'s
// `exists` and `list` as KafkadeTestSupport's `KeychainConformance` does (the
// probe isn't a test target, so it can't link that package) and prints "conforms"
// or each problem. KORA_PROBE_LOCK_TIMEOUT (seconds) shortens
// the lock's wait and the Busy retry's delay, so tests needn't wait 11 seconds.
// Made-up data only.

import Foundation
import KafkadeKeychain
import KoraKit
import Security

/// A Keychain kept as files in a folder, so two processes share it. Saving
/// without replacing is atomic (`O_EXCL`). Each file's name is its service,
/// access group and item name, each percent-encoded, so no two items share a
/// name and listing reads names only. Tests only; the `keychain-check`
/// command checks `exists` and `list` (spec 008 FR-004).
struct FileKeychain: KeychainStore {
    let folder: URL

    private static func encode(_ part: String) -> String {
        part.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? part
    }

    private static func prefix(service: String, accessGroup: String) -> String {
        "\(encode(service))+\(encode(accessGroup))+"
    }

    private func file(_ item: KeychainItem) -> URL {
        folder.appendingPathComponent(Self.prefix(service: item.service,
                                                  accessGroup: item.accessGroup)
            + Self.encode(item.name))
    }

    private static func valid(_ item: KeychainItem) -> Bool {
        !item.service.isEmpty && !item.accessGroup.isEmpty && !item.name.isEmpty
    }

    func save(_ bytes: Data, as item: KeychainItem, replacing: Bool) -> SaveResult {
        guard Self.valid(item), !bytes.isEmpty, bytes.count <= KeychainItem.maximumBytes else {
            return .failed(errSecParam)
        }
        let path = file(item).path
        let flags = O_WRONLY | O_CREAT | (replacing ? O_TRUNC : O_EXCL)
        let descriptor = open(path, flags, 0o600)
        guard descriptor >= 0 else { return errno == EEXIST ? .alreadyExists : .failed(-1) }
        defer { close(descriptor) }
        let written = bytes.withUnsafeBytes { write(descriptor, $0.baseAddress, bytes.count) }
        return written == bytes.count && fsync(descriptor) == 0 ? .saved : .failed(-1)
    }

    func read(_ item: KeychainItem, prompt: String?) -> ReadResult {
        guard Self.valid(item),
              let bytes = FileManager.default.contents(atPath: file(item).path)
        else { return .missing }
        return .found(bytes)
    }

    func delete(_ item: KeychainItem) -> DeleteResult {
        try? FileManager.default.removeItem(at: file(item))
        return .deleted
    }

    func exists(_ item: KeychainItem) -> ExistsResult {
        guard Self.valid(item) else { return .failed(errSecParam) }
        return FileManager.default.fileExists(atPath: file(item).path) ? .exists : .missing
    }

    func list(service: String, accessGroup: String) -> ListResult {
        guard !service.isEmpty, !accessGroup.isEmpty else { return .failed(errSecParam) }
        guard let names = try? FileManager.default.contentsOfDirectory(atPath: folder.path) else {
            return .failed(-1)
        }
        let prefix = Self.prefix(service: service, accessGroup: accessGroup)
        return .listed(names.filter { $0.hasPrefix(prefix) }
            .compactMap { $0.dropFirst(prefix.count).removingPercentEncoding }
            .sorted())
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
case "keychain-check" where arguments.count == 3:
    let store = FileKeychain(folder: URL(fileURLWithPath: arguments[2], isDirectory: true))
    var problems: [String] = []
    func check(_ condition: Bool, _ message: String) { if !condition { problems.append(message) } }
    let x = KeychainItem(service: "probe.list", name: "x", accessGroup: "probe.group",
                         availability: .whileUnlocked)
    let y = KeychainItem(service: "probe.list", name: "y", accessGroup: "probe.group",
                         availability: .afterFirstUnlock)
    let elsewhere = KeychainItem(service: "probe.list", name: "x", accessGroup: "probe.other",
                                 availability: .whileUnlocked)
    let noGroup = KeychainItem(service: "probe.list", name: "x", accessGroup: "",
                               availability: .whileUnlocked)
    let key = Data(repeating: 0x11, count: 32)
    check(store.list(service: "probe.list", accessGroup: "probe.group") == .listed([]),
          "an unknown service must list as empty")
    check(store.exists(x) == .missing, "a new item must not exist")
    _ = store.save(key, as: y, replacing: false)
    _ = store.save(key, as: x, replacing: false)
    check(store.exists(x) == .exists, "a saved item must exist")
    check(store.list(service: "probe.list", accessGroup: "probe.group") == .listed(["x", "y"]),
          "the list must be every saved name, sorted")
    check(store.list(service: "probe.list", accessGroup: "probe.other") == .listed([]),
          "another group must not list this group's items")
    check(store.exists(elsewhere) == .missing, "another group must not see this group's item")
    check(store.list(service: "probe", accessGroup: "probe.group") == .listed([]),
          "a service that is a prefix of another must not list its items")
    check(store.delete(x) == .deleted, "deleting a listed item must succeed")
    check(store.exists(x) == .missing, "a deleted item must not exist")
    check(store.list(service: "probe.list", accessGroup: "probe.group") == .listed(["y"]),
          "a deleted item must not be listed")
    check(store.list(service: "", accessGroup: "probe.group") == .failed(errSecParam),
          "an empty service must be refused")
    check(store.exists(noGroup) == .failed(errSecParam), "an empty group must be refused")
    say(problems.isEmpty ? "conforms" : problems.joined(separator: "; "))
default:
    say("usage")
    exit(2)
}
