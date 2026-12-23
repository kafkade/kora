import CloudKit
import KoraTrustLabKit

/// The CloudKit store, only when the lab was built with the iCloud
/// entitlement (`KORA_LAB_CLOUD = icloud`); creating a container without it
/// would crash.
enum LabCloud {
    static func store() -> CloudStore? {
        #if KORA_LAB_ICLOUD
        return CloudStore(container: CKContainer(identifier: CloudStore.containerIdentifier))
        #else
        return nil
        #endif
    }

    static let blockedNote =
        "Blocked: the lab was built without iCloud. Once the maintainer's team and the container iCloud.com.kafkade.kora exist, set KORA_LAB_CLOUD = icloud in apple/Config/Local.xcconfig."
}
