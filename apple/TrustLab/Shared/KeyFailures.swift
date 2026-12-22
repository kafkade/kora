import Foundation
import KoraTrustLabKit
import SwiftUI

/// SC-003, quickstart step 2: every missing, wrong, corrupted and truncated
/// case must leave the original bytes unchanged and create no vault.
@MainActor
enum KeyFailures {
    static let name = "Key failures"

    struct Case {
        let label: String
        let damage: (URL) throws -> Void
        let useWrongKey: Bool
        let useNoKey: Bool
        let expected: VaultState
    }

    static let cases: [Case] = [
        Case(label: "missing key", damage: { _ in }, useWrongKey: false, useNoKey: true, expected: .locked),
        Case(label: "wrong key", damage: { _ in }, useWrongKey: true, useNoKey: false, expected: .unavailable),
        Case(label: "truncated file", damage: { url in
            let data = try Data(contentsOf: url)
            try data.prefix(data.count - 1000).write(to: url)
        }, useWrongKey: false, useNoKey: false, expected: .damaged),
        Case(label: "flipped bytes", damage: { url in
            var data = try Data(contentsOf: url)
            data[data.count - 2048] ^= 0xFF
            try data.write(to: url)
        }, useWrongKey: false, useNoKey: false, expected: .damaged),
    ]

    static func run(log: LabLog) {
        for item in cases {
            do {
                let directory = try LabPaths.directory("key-failures/\(UUID().uuidString)")
                defer { try? FileManager.default.removeItem(at: directory) }
                let path = directory.appendingPathComponent("vault.db")
                let key = try generateKey()
                let vault = try LabVault.create(path: path.path, keyBytes: key)
                try vault.writeSentinelSession(sentinels: try LabPaths.sentinels())
                try vault.close()
                try item.damage(path)
                let before = try snapshot(directory)
                let key2 = item.useNoKey ? nil : (item.useWrongKey ? try generateKey() : key)
                let state = try vaultState(path: path.path, keyBytes: key2)
                var created = false
                if let key2 {
                    created = (try? LabVault.open(path: path.path, keyBytes: key2)) != nil && item.expected != .open
                    _ = try? LabVault.create(path: path.path, keyBytes: key2)
                }
                let unchanged = try snapshot(directory) == before
                let passed = state == item.expected && unchanged && !created
                log.add(name, passed ? .pass : .fail,
                        "\(item.label): state \(state), expected \(item.expected); bytes unchanged \(unchanged); replacement vault \(created)")
            } catch {
                log.add(name, .fail, "\(item.label): \(describe(error))")
            }
        }
    }

    /// File names and contents, compared byte for byte.
    static func snapshot(_ directory: URL) throws -> [String: Data] {
        var files: [String: Data] = [:]
        for name in try FileManager.default.contentsOfDirectory(atPath: directory.path) {
            files[name] = try Data(contentsOf: directory.appendingPathComponent(name))
        }
        return files
    }
}

struct KeyFailuresView: View {
    let log: LabLog

    var body: some View {
        StepList(
            title: KeyFailures.name,
            note: "Each case uses a fresh synthetic vault. Expected: locked, unavailable or damaged; never a new vault; bytes unchanged."
        ) {
            Button("Run every case") { KeyFailures.run(log: log) }
        }
    }
}
