import Foundation
import KoraTrustLabKit
import SwiftUI

/// FR-020: each row of contracts/deletion-matrix.md with the confirmation it
/// expects. Interrupted, offline and unavailable cases are run by turning the
/// network off or quitting mid-step, then running the step again.
@MainActor
enum DeletionMatrix {
    static let name = "Deletion matrix"

    static func localWipe(log: LabLog) {
        do {
            let path = try SentinelSession.path
            let report = try vaultWipe(path: path)
            try LabKeys.vault.delete(account: LabKeys.dlkAccount)
            let keyGone = try LabKeys.vault.read(account: LabKeys.dlkAccount) == nil
            let gone = !FileManager.default.fileExists(atPath: path) && keyGone
            log.add(name, gone && !report.cloudDeleted ? .pass : .fail,
                    "local wipe: vault and DLK absent \(gone); claims cloud deletion \(report.cloudDeleted)")
        } catch {
            log.add(name, .fail, "local wipe: \(describe(error))")
        }
    }

    static func deleteAudio(log: LabLog) {
        do {
            let directory = try LabPaths.directory("audio")
            let vaultDirectory = try LabPaths.directory("audio-vault/\(UUID().uuidString)")
            defer { try? FileManager.default.removeItem(at: vaultDirectory) }
            let vault = try LabVault.create(path: vaultDirectory.appendingPathComponent("vault.db").path, keyBytes: try generateKey())
            var names: [String] = []
            for _ in 0..<3 {
                let fileName = UUID().uuidString.lowercased() + ".m4a"
                try Data(repeating: 0, count: 1024).write(to: directory.appendingPathComponent(fileName))
                try vault.addAudio(fileName: fileName, episodeId: try generateDeviceId())
                names.append(fileName)
            }
            let result = try vault.deleteAudio(directory: directory.path, fileNames: names)
            try vault.close()
            log.add(name, result.failed.isEmpty ? .pass : .fail,
                    "audio: removed \(result.removed), failed \(result.failed.count) (listed for retry)")
        } catch {
            log.add(name, .fail, "audio: \(describe(error))")
        }
    }

    static func deleteCloud(cloud: CloudStore, log: LabLog) async {
        do {
            try await cloud.deleteZone()
            let exists = try await cloud.zoneExists()
            log.add(name, exists ? .fail : .pass, "cloud data: zone deletion confirmed by CloudKit; zone present on a fresh fetch \(exists)")
        } catch {
            log.add(name, .fail, "cloud data not deleted (shown as not done): \(describe(error))")
        }
    }

    /// On another device: a deleted zone is the marker. The device must not
    /// upload its state again without an explicit choice.
    static func checkMarker(cloud: CloudStore, log: LabLog) async {
        do {
            let exists = try await cloud.zoneExists()
            log.add(name, .info, exists
                ? "zone present: no cloud deletion seen"
                : "zone deleted: this device stops syncing and asks before uploading again")
        } catch {
            log.add(name, .fail, "marker check: \(describe(error))")
        }
    }
}

struct DeletionMatrixView: View {
    let log: LabLog
    private let cloud = LabCloud.store()

    var body: some View {
        StepList(title: DeletionMatrix.name, note: "Device removal is in Sync walk-through. For interrupted and offline cases, repeat a step with the network off, then on.") {
            Button("Local wipe") { DeletionMatrix.localWipe(log: log) }
            Button("Delete downloaded audio") { DeletionMatrix.deleteAudio(log: log) }
            if let cloud {
                Button("Delete cloud data", role: .destructive) { Task { await DeletionMatrix.deleteCloud(cloud: cloud, log: log) } }
                Button("Check for a cloud deletion (other device)") { Task { await DeletionMatrix.checkMarker(cloud: cloud, log: log) } }
            } else {
                Label(LabCloud.blockedNote, systemImage: "pause.circle")
            }
        }
    }
}
