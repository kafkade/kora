import Foundation
import KoraTrustLabKit
import SwiftUI

/// SC-002, quickstart step 1: write every sentinel into a vault, simulate a
/// crash, relaunch, then scan every file the app wrote.
@MainActor
enum SentinelSession {
    static let name = "Sentinel session"

    static var path: String {
        get throws { try LabPaths.directory("session").appendingPathComponent("vault.db").path }
    }

    /// The device-local key from the Keychain, generated in Rust on first use.
    static func deviceLocalKey(accessibility: KeychainAccessibility = .afterFirstUnlockThisDeviceOnly) throws -> Data {
        if let key = try LabKeys.vault.read(account: LabKeys.dlkAccount) { return key }
        let key = try generateKey()
        try LabKeys.vault.store(key, account: LabKeys.dlkAccount, accessibility: accessibility, synchronizable: false)
        return key
    }

    static func write(log: LabLog) {
        do {
            let sentinels = try LabPaths.sentinels()
            let key = try deviceLocalKey()
            let path = try path
            let vault = try vaultState(path: path, keyBytes: key) == .absent
                ? LabVault.create(path: path, keyBytes: key)
                : LabVault.open(path: path, keyBytes: key)
            try vault.writeSentinelSession(sentinels: sentinels)
            log.add(name, .info, "wrote \(sentinels.count) sentinels; rows now \(try vault.sentinelRows())")
            try vault.close()
        } catch {
            log.add(name, .fail, "write failed: \(describe(error))")
        }
    }

    /// Leaves the vault mid-transaction and quits, as a crash would.
    static func crash(log: LabLog) {
        do {
            let vault = try LabVault.open(path: try path, keyBytes: try deviceLocalKey())
            try vault.simulateCrash(sentinels: try LabPaths.sentinels())
            exit(0)
        } catch {
            log.add(name, .fail, "crash simulation failed: \(describe(error))")
        }
    }

    static func check(log: LabLog) {
        do {
            let sentinels = try LabPaths.sentinels()
            let key = try LabKeys.vault.read(account: LabKeys.dlkAccount)
            let state = try vaultState(path: try path, keyBytes: key)
            log.add(name, state == .open ? .pass : .fail, "vault state after relaunch: \(state)")
            let findings = try scanDirectory(path: LabPaths.container.path, sentinels: sentinels)
            let files = (FileManager.default.subpaths(atPath: LabPaths.container.path) ?? []).count
            log.add(name, findings.isEmpty ? .pass : .fail,
                    "scanned \(files) paths in the container: \(findings.count) sentinel matches")
            for finding in findings {
                let relative = finding.path.replacingOccurrences(of: LabPaths.container.path, with: "~")
                log.add(name, .fail, "match: \(relative) sentinel \(finding.sentinelIndex + 1) \(finding.encoding)")
            }
        } catch {
            log.add(name, .fail, "check failed: \(describe(error))")
        }
    }
}

struct SentinelSessionView: View {
    let log: LabLog

    var body: some View {
        StepList(
            title: SentinelSession.name,
            note: "1. Write. 2. Simulate a crash (the app quits). 3. Relaunch and check. Then export the container (Xcode › Devices and Simulators › Download Container) and run scripts/trust_scan.py on it."
        ) {
            Button("1. Write the sentinel session") { SentinelSession.write(log: log) }
            Button("2. Simulate a crash and quit") { SentinelSession.crash(log: log) }
            Button("3. Check after relaunch") { SentinelSession.check(log: log) }
            Button("Reset lab data and keys", role: .destructive) {
                do {
                    try LabPaths.reset()
                    try LabKeys.vault.deleteAll()
                    log.add(SentinelSession.name, .info, "lab files and vault keys removed")
                } catch {
                    log.add(SentinelSession.name, .fail, "reset failed: \(describe(error))")
                }
            }
        }
    }
}
