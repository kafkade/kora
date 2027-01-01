#if os(macOS)
import Foundation
import Testing
@testable import KoraKit

/// Two processes at once, through `KoraKitProbe` running the real
/// `LibraryLock` and `LibraryVault` with a file-backed test Keychain (spec 006
/// D2, research R24). Mac only: the iPhone can't start processes.
@Suite(.serialized, .enabled(if: Probe.url != nil)) struct LibraryLockTests {
    @Test func firstLaunchByTwoProcessesMakesOneLibrary() throws {
        let device = ProbeDevice()
        let first = try Probe.start(device)
        let second = try Probe.start(device)
        #expect(first.finish() == "opened")
        #expect(second.finish() == "opened")
        #expect(device.libraries().count == 1)
        #expect(device.keyItems().count == 1)
    }

    @Test func twoStartAgainLaunchesMakeOneNewLibrary() throws {
        let device = ProbeDevice()
        // A15: a created pointer whose library and key are gone.
        try FileManager.default.createDirectory(at: device.root, withIntermediateDirectories: true)
        try pointerBytes(libraryId: Data(repeating: 0x0e, count: 16), state: .created,
                         startedAgain: false)
            .write(to: device.root.appendingPathComponent("library-pointer"))
        let first = try Probe.start(device)
        let second = try Probe.start(device)
        #expect(first.finish() == "opened")
        #expect(second.finish() == "opened")
        #expect(device.libraries().count == 1)
        #expect(device.keyItems().count == 1)
    }

    @Test func aSecondLaunchIsBusyWhileTheFirstHoldsTheLibrary() throws {
        for mode in ["hold", "write"] {
            let device = ProbeDevice()
            let holder = try Probe.start(device, mode: mode)
            #expect(holder.line() == "opened", "\(mode)")
            let second = try Probe.start(device)
            #expect(second.finish() == "failed refused busy", "\(mode)")
            holder.stop()
            // Neither damaged it.
            #expect(try Probe.start(device).finish() == "opened", "\(mode)")
        }
    }

    /// Spec 008 SC-004: through kora's lock, 100 second launches while one
    /// holds the library are each `Busy`, never damaged or failed.
    @Test func aSecondLaunchIsBusyEveryTime() throws {
        let device = ProbeDevice()
        let holder = try Probe.start(device, mode: "hold")
        #expect(holder.line() == "opened")
        for round in 0..<100 {
            #expect(try Probe.start(device).finish() == "failed refused busy", "round \(round)")
        }
        holder.stop()
        #expect(try Probe.start(device).finish() == "opened")
    }

    @Test func aKilledHolderLeavesTheLockFree() throws {
        let device = ProbeDevice()
        let holder = try Probe.start(device, mode: "hold")
        #expect(holder.line() == "opened")
        holder.kill()
        #expect(try Probe.start(device).finish() == "opened")
    }

    /// L28, reduced (plan Revision 4): while a holder writes, opening the
    /// library from a second process that bypasses kora's lock, and reading
    /// its protection there, never damages it. The holder keeps the library's
    /// lease shared, so that open waits for it and is `Busy` every time (spec
    /// 008 FR-008; pilot report P20, which before the lease was `Busy` or
    /// `Failed`).
    @Test func bypassingTheLockNeverDamagesAWritingHolder() throws {
        let device = ProbeDevice()
        let holder = try Probe.start(device, mode: "write")
        #expect(holder.line() == "opened")
        let folder = try #require(device.libraries().first)
        let key = try #require(device.keyItems().first)
        let hex = try Data(contentsOf: key).map { String(format: "%02x", $0) }.joined()
        for _ in 0..<2 {
            #expect(FolderProtection(platform: .mac).check(folder) == .held)
            // The lease's 5-second wait, then busy.
            #expect(try Probe.run(["open", folder.path, hex]) == "failed refused busy")
        }
        holder.stop()
        #expect(try Probe.start(device).finish() == "opened")
    }
}

/// A made-up device for the probe: a root and a Keychain folder.
struct ProbeDevice {
    private let base = TemporaryRoot()

    var root: URL { base.url.appendingPathComponent("kora", isDirectory: true) }
    var keychain: URL { base.url.appendingPathComponent("keychain", isDirectory: true) }

    init() {
        try? FileManager.default.createDirectory(at: base.url.appendingPathComponent("keychain"),
                                                 withIntermediateDirectories: true)
    }

    func libraries() -> [URL] {
        let folder = root.appendingPathComponent("libraries")
        return ((try? FileManager.default.contentsOfDirectory(atPath: folder.path)) ?? [])
            .map { folder.appendingPathComponent($0, isDirectory: true) }
    }

    func keyItems() -> [URL] {
        ((try? FileManager.default.contentsOfDirectory(atPath: keychain.path)) ?? [])
            .map { keychain.appendingPathComponent($0) }
    }
}

/// A running `KoraKitProbe`.
final class Probe: @unchecked Sendable {
    /// The probe, built beside the test bundle by `swift test`.
    static let url: URL? = {
        let bundle = Bundle(for: Probe.self).bundleURL
        let probe = bundle.deletingLastPathComponent().appendingPathComponent("KoraKitProbe")
        return FileManager.default.isExecutableFile(atPath: probe.path) ? probe : nil
    }()

    private let process = Process()
    private let input = Pipe()
    private let output = Pipe()

    private init(_ arguments: [String]) throws {
        process.executableURL = Probe.url
        process.arguments = arguments
        process.environment = ["KORA_PROBE_LOCK_TIMEOUT": "0.5"]
        process.standardInput = input
        process.standardOutput = output
        process.standardError = FileHandle.nullDevice
        try process.run()
    }

    static func start(_ device: ProbeDevice, mode: String? = nil) throws -> Probe {
        try Probe(["vault", device.root.path, device.keychain.path] + (mode.map { [$0] } ?? []))
    }

    /// Runs the probe to its end and returns its line.
    static func run(_ arguments: [String]) throws -> String {
        try Probe(arguments).finish()
    }

    /// The probe's first line.
    func line() -> String {
        var bytes = Data()
        let handle = output.fileHandleForReading
        while true {
            let next = handle.readData(ofLength: 1)
            if next.isEmpty || next == Data("\n".utf8) { break }
            bytes.append(next)
        }
        return String(decoding: bytes, as: UTF8.self)
    }

    /// Lets the probe end, and returns its line.
    func finish() -> String {
        try? input.fileHandleForWriting.close()
        let result = line()
        process.waitUntilExit()
        return result
    }

    /// Closes its input, so a holding probe ends, and waits.
    func stop() {
        try? input.fileHandleForWriting.close()
        process.waitUntilExit()
    }

    func kill() {
        Darwin.kill(process.processIdentifier, SIGKILL)
        process.waitUntilExit()
    }
}
#endif
