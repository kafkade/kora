import Foundation
import KoraTrustLabKit
import SwiftUI

/// FR-008, FR-013: which lab Keychain items exist, with their accessibility
/// and synchronization, after sign-out, account switch, reinstall and an
/// OS-backup restore. Item data is never shown.
@MainActor
enum KeychainBehaviour {
    static let name = "Keychain behaviour"

    static func store(log: LabLog, accessibility: KeychainAccessibility) {
        do {
            try LabKeys.vault.store(try generateKey(), account: LabKeys.dlkAccount, accessibility: accessibility, synchronizable: false)
            try LabKeys.root.store(try generateKey(), account: LabKeys.rootAccount(1), accessibility: accessibility, synchronizable: false)
            log.add(name, .info, "stored DLK and device-only RK v1 with \(accessibility.rawValue)")
        } catch {
            log.add(name, .fail, "store: \(describe(error))")
        }
    }

    /// Enabling sync: RK becomes synchronizable, so it can't stay
    /// `ThisDeviceOnly` (research R4).
    static func promote(log: LabLog, accessibility: KeychainAccessibility) {
        do {
            guard let root = try LabKeys.root.read(account: LabKeys.rootAccount(1)) else {
                log.add(name, .fail, "promote: no RK v1 stored")
                return
            }
            let synced: KeychainAccessibility = accessibility == .whenUnlockedThisDeviceOnly ? .whenUnlocked : .afterFirstUnlock
            try LabKeys.root.store(root, account: LabKeys.rootAccount(1), accessibility: synced, synchronizable: true)
            log.add(name, .info, "RK v1 now synchronizable with \(synced.rawValue)")
        } catch {
            log.add(name, .fail, "promote: \(describe(error))")
        }
    }

    static func list(log: LabLog) {
        do {
            let items = try LabKeys.vault.items() + LabKeys.root.items()
            let text = items.map { "\($0.account) sync=\($0.synchronizable) \($0.accessibility?.rawValue ?? "?")" }
            log.add(name, .info, "items: " + (text.isEmpty ? "none" : text.joined(separator: "; ")))
            guard let key = try LabKeys.vault.read(account: LabKeys.dlkAccount) else {
                log.add(name, .info, "no DLK stored; key-in-container check skipped")
                return
            }
            // FR-008: the vault key must not be stored beside the ciphertext,
            // raw or as hex, anywhere in the container.
            let hex = Data(key.map { String(format: "%02x", $0) }.joined().utf8)
            let root = LabPaths.container
            var files = 0
            var matches = 0
            for relative in FileManager.default.subpaths(atPath: root.path) ?? [] {
                let url = root.appendingPathComponent(relative)
                guard (try? url.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true,
                      let data = try? Data(contentsOf: url) else { continue }
                files += 1
                if data.range(of: key) != nil || data.range(of: hex) != nil { matches += 1 }
            }
            log.add(name, matches == 0 ? .pass : .fail, "DLK bytes found in \(matches) of \(files) container files")
        } catch {
            log.add(name, .fail, "list: \(describe(error))")
        }
    }
}

struct KeychainBehaviourView: View {
    let log: LabLog
    @State private var accessibility = KeychainAccessibility.afterFirstUnlockThisDeviceOnly
    @State private var observed = ""

    var body: some View {
        StepList(
            title: KeychainBehaviour.name,
            note: "Store, then list after each event: iCloud sign-out, Apple account switch, reinstall, OS-backup restore to another device. Record what you did in the note."
        ) {
            Picker("Accessibility", selection: $accessibility) {
                Text("When unlocked, this device").tag(KeychainAccessibility.whenUnlockedThisDeviceOnly)
                Text("After first unlock, this device").tag(KeychainAccessibility.afterFirstUnlockThisDeviceOnly)
            }
            Button("Store DLK and device-only RK") { KeychainBehaviour.store(log: log, accessibility: accessibility) }
            Button("Enable sync: make RK synchronizable") { KeychainBehaviour.promote(log: log, accessibility: accessibility) }
            Button("List items") { KeychainBehaviour.list(log: log) }
            TextField("Event just performed (for the results)", text: $observed)
            Button("Record event") {
                log.add(KeychainBehaviour.name, .info, "event: \(observed)")
                observed = ""
            }
        }
    }
}
