import Foundation
import KafkadeKeychain
import KafkadeTestSupport
import Testing
@testable import KoraKit

/// spec 006 data-model.md `Database key item` (FR-014).
@Suite struct LibraryItemsTests {
    @Test func itemIsDeviceOnlyAfterFirstUnlock() throws {
        let id = Data(repeating: 0xab, count: 16)
        let item = try #require(LibraryItems.databaseKey(library: id, accessGroup: "group"))
        #expect(item.name == "database." + String(repeating: "ab", count: 16))
        #expect(item.service == "kora.library")
        #expect(item.accessGroup == "group")
        // Apple's "this device only" class: never synced, restored only to this device.
        #expect(item.availability == .afterFirstUnlock)
        #expect(item.faceID == .notRequired)
        #expect(LibraryItems.databaseKey(library: Data(count: 15), accessGroup: "group") == nil)
        #expect(LibraryItems.uiTestService != LibraryItems.service)
    }

    @Test func aMissingAccessGroupIsNil() {
        // The test bundle has no KoraKeychainAccessGroup key.
        #expect(LibraryItems.accessGroup(in: Bundle(for: BundleMarker.self)) == nil)
    }

    @Test func noAccessGroupRefusesBeforeAnything() async {
        let root = TemporaryRoot()
        let vault = LibraryVault(location: LibraryLocation(root: root.url),
                                 keychain: KeychainDouble(), accessGroup: nil)
        guard case let .failed(failure) = await vault.open() else {
            Issue.record("not refused")
            return
        }
        #expect(failure == StartupFailure(phase: .refused, category: .noAccessGroup))
        #expect(!FileManager.default.fileExists(atPath: root.url.path))
    }
}

private final class BundleMarker {}
