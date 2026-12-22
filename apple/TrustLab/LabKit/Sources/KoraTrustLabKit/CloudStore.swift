import CloudKit
import Foundation

/// One record as CloudKit stores it: the only fields kora writes are `kind`
/// and `payload` (contracts/sync-record.md).
public struct CloudRecord: Sendable, Identifiable {
    public var id: String { recordName }
    public let recordName: String
    public let kind: Int64
    public let payload: Data
    /// Every field outside `payload` that Apple can see, as text, for the
    /// sentinel inspection (SC-006).
    public let visibleFields: [String: String]
}

/// The trust lab's CloudKit adapter: private database, one zone `kora`, one
/// record type `K`. No `encryptedValues`, references or assets. Create it only
/// when the iCloud entitlement is present (`KORA_LAB_CLOUD = icloud`).
public final class CloudStore: @unchecked Sendable {
    public static let containerIdentifier = "iCloud.com.kafkade.kora"
    public static let zoneName = "kora"
    static let recordType = "K"

    private let container: CKContainer
    private let database: CKDatabase
    private let zoneID = CKRecordZone.ID(zoneName: CloudStore.zoneName)

    public init(container: CKContainer) {
        self.container = container
        self.database = container.privateCloudDatabase
    }

    public func accountStatus() async throws -> CKAccountStatus {
        try await container.accountStatus()
    }

    /// The account's user record name, to detect an Apple account switch.
    public func userRecordName() async throws -> String {
        try await container.userRecordID().recordName
    }

    public func ensureZone() async throws {
        _ = try await database.modifyRecordZones(saving: [CKRecordZone(zoneID: zoneID)], deleting: [])
    }

    public func save(recordName: String, kind: Kind, payload: Data) async throws {
        let record = CKRecord(
            recordType: Self.recordType, recordID: CKRecord.ID(recordName: recordName, zoneID: zoneID))
        record["kind"] = Int64(kind.rawValue) as NSNumber
        record["payload"] = payload as NSData
        let (saved, _) = try await database.modifyRecords(saving: [record], deleting: [])
        for (_, result) in saved { _ = try result.get() }
    }

    /// Every record in the zone, with what Apple can see of it.
    public func fetchAll() async throws -> [CloudRecord] {
        var records: [CloudRecord] = []
        var token: CKServerChangeToken?
        var more = true
        while more {
            let changes = try await database.recordZoneChanges(inZoneWith: zoneID, since: token)
            for (_, result) in changes.modificationResultsByID {
                let record = try result.get().record
                records.append(Self.summary(record))
            }
            token = changes.changeToken
            more = changes.moreComing
        }
        return records.sorted { $0.recordName < $1.recordName }
    }

    /// Deletes the whole zone. Reported done only when CloudKit confirms.
    public func deleteZone() async throws {
        let (_, deleted) = try await database.modifyRecordZones(saving: [], deleting: [zoneID])
        for (_, result) in deleted { try result.get() }
    }

    /// Whether the zone exists; a deleted zone is the cloud-deletion marker
    /// other devices honor (contracts/deletion-matrix.md).
    public func zoneExists() async throws -> Bool {
        let zones = try await database.allRecordZones()
        return zones.contains { $0.zoneID == zoneID }
    }

    static func summary(_ record: CKRecord) -> CloudRecord {
        var visible: [String: String] = [
            "recordName": record.recordID.recordName,
            "recordType": record.recordType,
            "zone": record.recordID.zoneID.zoneName,
        ]
        if let created = record.creationDate { visible["creationDate"] = created.ISO8601Format() }
        if let modified = record.modificationDate { visible["modificationDate"] = modified.ISO8601Format() }
        for key in record.allKeys() where key != "payload" {
            visible[key] = record[key].map { String(describing: $0) } ?? ""
        }
        let payload = (record["payload"] as? Data) ?? Data()
        visible["payloadSize"] = String(payload.count)
        return CloudRecord(
            recordName: record.recordID.recordName,
            kind: (record["kind"] as? Int64) ?? 0,
            payload: payload,
            visibleFields: visible)
    }
}
