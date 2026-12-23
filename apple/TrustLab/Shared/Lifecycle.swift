import Foundation
import KoraTrustLabKit
import SwiftUI

/// SC-005, FR-011 to FR-015: each row of contracts/key-lifecycle.md "Events",
/// with its expected result, the actions the lab automates, and a field for
/// what was observed. iCloud steps need `KORA_LAB_CLOUD = icloud`.
@MainActor @Observable
final class Lifecycle {
    static let name = "Sync walk-through"

    static let events: [(String, String)] = [
        ("Create vault", "DLK generated; vault created explicitly; no RK until sync or recovery is enabled"),
        ("Enable sync", "RK v1 generated and synchronizable; this device registered; recovery envelope written if a recovery key exists"),
        ("Create recovery key", "Identity shown once; only its recipient kept (encrypted); envelope written for the current RK"),
        ("Second device, iCloud Keychain on", "RK arrives through iCloud Keychain; the device registers and builds its own vault"),
        ("Second device, iCloud Keychain off", "No RK arrives; kora explains and offers recovery-key entry"),
        ("Remove a device", "Marked removed; listener told to also remove it from the Apple account; RK rotated to v+1; envelope rewritten"),
        ("iCloud sign-out", "Sync stops; the local vault stays usable"),
        ("Apple account switch", "Detected by a changed user record; sync pauses; nothing uploaded to the new account"),
        ("Reinstall", "Recovers through sync or the recovery key; never silently starts empty"),
        ("Restore OS backup to new hardware", "DLK doesn't migrate; vault unavailable; recover through sync or recovery key"),
        ("Passcode removed", "Items survive; the threat model records the weaker protection"),
        ("Lose every device, recovery key saved", "New device + Apple account + recovery key unwraps RK and restores"),
        ("Lose every device and the recovery key", "Unrecoverable; neither kafkade nor Apple can restore it"),
        ("Older root key or envelope served", "Refused below the pinned version; sync pauses with an integrity message"),
    ]

    let ring = LabKeyRing.empty()
    let registry = LabRegistry()
    var recipient: String?
    var shownIdentity: String?
    var removalMessage: String?

    /// Loads every root key version from the Keychain.
    func loadRing(log: LabLog) {
        do {
            for item in try LabKeys.root.items() where item.account.hasPrefix("rk.") {
                if let version = UInt32(item.account.dropFirst(3)),
                   let key = try LabKeys.root.read(account: item.account) {
                    try ring.acceptRoot(version: version, root: key)
                }
            }
            log.add(Self.name, .info, "root key versions loaded; current \(try ring.currentVersion()), pinned \(try ring.pinnedVersion())")
        } catch {
            log.add(Self.name, .fail, "load: \(describe(error))")
        }
    }

    func store(version: UInt32) throws {
        try LabKeys.root.store(
            try ring.rootKey(version: version), account: LabKeys.rootAccount(version),
            accessibility: .afterFirstUnlock, synchronizable: true)
    }

    func enableSync(cloud: CloudStore, log: LabLog) async {
        do {
            if try ring.currentVersion() == 0 {
                try ring.acceptRoot(version: 1, root: try generateKey())
            }
            try store(version: try ring.currentVersion())
            try await cloud.ensureZone()
            let device = try generateDeviceId()
            try registry.register(deviceId: device, name: "This device (lab)", clock: 1)
            let content = Data("registry:\(device.map { String(format: "%02x", $0) }.joined()):authorized".utf8)
            let name = UUID().uuidString
            try await cloud.save(recordName: name, kind: .deviceRegistry, payload: try ring.seal(recordName: name, kind: .deviceRegistry, content: content))
            log.add(Self.name, .pass, "sync enabled: RK v\(try ring.currentVersion()) synchronizable; device registered")
        } catch {
            log.add(Self.name, .fail, "enable sync: \(describe(error))")
        }
    }

    func createRecoveryKey(cloud: CloudStore, log: LabLog) async {
        do {
            let pair = try KoraTrustLabKit.createRecoveryKey()
            recipient = pair.recipient
            shownIdentity = pair.identity
            let version = try ring.currentVersion()
            let name = UUID().uuidString
            let envelope = try wrapRootKey(recipient: pair.recipient, recordName: name, version: version, root: try ring.rootKey(version: version))
            try await cloud.save(recordName: name, kind: .recoveryEnvelope, payload: envelope)
            log.add(Self.name, .pass, "recovery key created; envelope for RK v\(version) saved")
        } catch {
            log.add(Self.name, .fail, "recovery key: \(describe(error))")
        }
    }

    /// Registers a synthetic second device and removes it, rotating RK.
    func removeDevice(cloud: CloudStore, log: LabLog) async {
        do {
            let other = try generateDeviceId()
            try registry.register(deviceId: other, name: "Removed device (lab)", clock: 2)
            let name = UUID().uuidString
            let removal = try registry.remove(deviceId: other, clock: 3, ring: ring, recoveryRecipient: recipient, envelopeRecord: name)
            try store(version: removal.newRkVersion)
            if let envelope = removal.envelope {
                try await cloud.save(recordName: name, kind: .recoveryEnvelope, payload: envelope)
            }
            removalMessage = "The removed device keeps what it already has. To stop it reading new data, also remove it from your Apple account, or sign it out of iCloud."
            log.add(Self.name, .pass, "device removed; RK rotated to v\(removal.newRkVersion); envelope rewritten \(removal.envelope != nil); notice \(removal.notice)")
        } catch {
            log.add(Self.name, .fail, "remove: \(describe(error))")
        }
    }

    func recover(identity: String, cloud: CloudStore, log: LabLog) async {
        do {
            let envelopes = try await cloud.fetchAll().filter { $0.kind == Int64(Kind.recoveryEnvelope.rawValue) }
            var best: RecoveredRoot?
            for record in envelopes {
                if let root = try? unwrapRootKey(identity: identity, recordName: record.recordName, pinnedVersion: try ring.pinnedVersion(), payload: record.payload),
                   root.version > (best?.version ?? 0) {
                    best = root
                }
            }
            guard let best else {
                log.add(Self.name, .info, "no envelope opened: the recovery key is wrong, or none exists. Neither kafkade nor Apple can restore the library.")
                return
            }
            try ring.acceptRoot(version: best.version, root: best.key)
            log.add(Self.name, .pass, "recovered RK v\(best.version) from \(envelopes.count) envelope(s)")
        } catch {
            log.add(Self.name, .fail, "recover: \(describe(error))")
        }
    }

    func openAll(cloud: CloudStore, log: LabLog) async {
        do {
            var opened = 0, rolledBack = 0, failed = 0
            for record in try await cloud.fetchAll() where record.kind != Int64(Kind.recoveryEnvelope.rawValue) {
                let kind = Kind(rawValue: UInt8(clamping: record.kind)) ?? .changeBatch
                do {
                    _ = try ring.open(recordName: record.recordName, kind: kind, payload: record.payload)
                    opened += 1
                } catch LabError.RolledBack {
                    rolledBack += 1
                } catch {
                    failed += 1
                }
            }
            log.add(Self.name, .info, "records opened \(opened), refused as rollback \(rolledBack), failed \(failed)")
            log.add(Self.name, .info, "account: \(try await cloud.userRecordName().count)-character user record (compare across events; not logged)")
        } catch {
            log.add(Self.name, .fail, "open all: \(describe(error))")
        }
    }
}

struct LifecycleView: View {
    let log: LabLog
    @State private var model = Lifecycle()
    @State private var identity = ""
    @State private var observed: [String: String] = [:]
    private let cloud = LabCloud.store()

    var body: some View {
        StepList(title: Lifecycle.name, note: "Walk every event on the iPhone and the Mac. Record what you observed against the expected result.") {
            if let cloud {
                Section("Actions") {
                    Button("Load root keys from the Keychain") { model.loadRing(log: log) }
                    Button("Enable sync") { Task { await model.enableSync(cloud: cloud, log: log) } }
                    Button("Create recovery key") { Task { await model.createRecoveryKey(cloud: cloud, log: log) } }
                    if let shown = model.shownIdentity {
                        Text("Recovery key (shown once; save it for the recovery row): \(shown)")
                            .font(.footnote.monospaced()).textSelection(.enabled)
                        Button("I saved it; hide") { model.shownIdentity = nil }
                    }
                    Button("Remove a device") { Task { await model.removeDevice(cloud: cloud, log: log) } }
                    if let message = model.removalMessage { Text(message).font(.callout) }
                    SecureField("Recovery key", text: $identity)
                    Button("Recover with the recovery key") { Task { await model.recover(identity: identity, cloud: cloud, log: log) } }
                    Button("Fetch and open every record") { Task { await model.openAll(cloud: cloud, log: log) } }
                }
            } else {
                Section { Label(LabCloud.blockedNote, systemImage: "pause.circle") }
            }
            Section("Events") {
                ForEach(Lifecycle.events, id: \.0) { event, expected in
                    VStack(alignment: .leading, spacing: 4) {
                        Text(event).font(.headline)
                        Text("Expected: \(expected)").font(.callout)
                        TextField("Observed", text: Binding(
                            get: { observed[event, default: ""] },
                            set: { observed[event] = $0 }))
                        Button("Record") { log.add(Lifecycle.name, .info, "\(event): observed \(observed[event, default: ""])") }
                    }
                }
            }
        }
    }
}
