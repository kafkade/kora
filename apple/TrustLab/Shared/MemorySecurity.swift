import Foundation
import KoraTrustLabKit
import SwiftUI

/// The cost of SQLCipher's `cipher_memory_security` (research R1): open, write
/// and query timings with it on and off. Memory is read from Xcode's gauges
/// during the run.
@MainActor
enum MemorySecurity {
    static let name = "cipher_memory_security"

    static func run(log: LabLog) {
        for on in [true, false] {
            do {
                let directory = try LabPaths.directory("memory/\(UUID().uuidString)")
                defer { try? FileManager.default.removeItem(at: directory) }
                let path = directory.appendingPathComponent("vault.db").path
                let key = try generateKey()
                let clock = ContinuousClock()
                try LabVault.create(path: path, keyBytes: key).close()
                var vault: LabVault?
                let open = try clock.measure { vault = try LabVault.open(path: path, keyBytes: key) }
                guard let vault else { continue }
                try vault.setMemorySecurity(on: on)
                let write = try clock.measure { try vault.writeBulk(rows: 1_000) }
                let query = try clock.measure { _ = try vault.sortEverything() }
                try vault.close()
                log.add(name, .info, "\(on ? "on" : "off"): open \(open), 1,000 writes \(write), sorted query \(query)")
            } catch {
                log.add(name, .fail, "\(on ? "on" : "off"): \(describe(error))")
            }
        }
    }
}

struct MemorySecurityView: View {
    let log: LabLog

    var body: some View {
        StepList(title: MemorySecurity.name, note: "Run on the iPhone with Xcode's memory gauge open; repeat three times.") {
            Button("Measure on and off") { MemorySecurity.run(log: log) }
        }
    }
}
