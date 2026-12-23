import Foundation
import KoraTrustLabKit
import SwiftUI

/// SC-006, FR-021: every visible field of every record in zone `kora`,
/// checked for sentinels, after normal use and after cloud deletion.
@MainActor
enum RecordInspection {
    static let name = "Record inspection"

    static func run(cloud: CloudStore, log: LabLog) async {
        do {
            let sentinels = try LabPaths.sentinels()
            let records = try await cloud.fetchAll()
            var hits = 0
            var fields = Set<String>()
            for record in records {
                fields.formUnion(record.visibleFields.keys)
                for value in record.visibleFields.values where sentinels.contains(where: { value.contains($0) }) {
                    hits += 1
                }
                if sentinels.contains(where: { record.payload.range(of: Data($0.utf8)) != nil }) {
                    hits += 1
                }
            }
            let sizes = Set(records.map { $0.payload.count }).sorted()
            log.add(name, hits == 0 ? .pass : .fail,
                    "\(records.count) records; visible fields \(fields.sorted().joined(separator: ", ")); payload sizes \(sizes); sentinel matches \(hits)")
        } catch {
            log.add(name, .fail, "inspection: \(describe(error))")
        }
    }

    /// Writes synthetic records of each data kind, sealed under the current
    /// root key, so there is something to inspect.
    static func writeSamples(cloud: CloudStore, log: LabLog) async {
        do {
            let ring = try LabKeyRing.newRoot()
            try await cloud.ensureZone()
            let sentinels = try LabPaths.sentinels()
            for kind in [Kind.changeBatch, .snapshot, .tombstoneBatch] {
                let name = UUID().uuidString
                let content = Data(sentinels.joined(separator: "\n").utf8)
                try await cloud.save(recordName: name, kind: kind, payload: try ring.seal(recordName: name, kind: kind, content: content))
            }
            log.add(name, .info, "wrote 3 sample records containing every sentinel, encrypted")
        } catch {
            log.add(name, .fail, "samples: \(describe(error))")
        }
    }
}

struct RecordInspectionView: View {
    let log: LabLog
    private let cloud = LabCloud.store()

    var body: some View {
        StepList(title: RecordInspection.name, note: "Write samples, inspect; then use Deletion matrix › Delete cloud data and inspect again. Also check the zone in the CloudKit Console.") {
            if let cloud {
                Button("Write sample records") { Task { await RecordInspection.writeSamples(cloud: cloud, log: log) } }
                Button("Inspect every record") { Task { await RecordInspection.run(cloud: cloud, log: log) } }
            } else {
                Label(LabCloud.blockedNote, systemImage: "pause.circle")
            }
        }
    }
}
