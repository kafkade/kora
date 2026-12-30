#if DEBUG
import Foundation
import KafkadeTestSupport
import Testing
@testable import KoraKit

/// The Debug UI test fixture (spec 006 data-model.md `UI test fixture`).
@Suite struct UITestFixtureTests {
    @Test func resetSeedsACreationTheVaultFinishesWithTheFixtureKey() async throws {
        let base = TemporaryRoot()
        let location = LibraryLocation(root: base.url.appendingPathComponent("kora-uitest"))
        let keychain = KeychainDouble()
        #expect(UITestFixture.reset(at: location, keychain: keychain, accessGroup: "group"))
        let vault = LibraryVault(location: location, keychain: keychain, accessGroup: "group",
                                 service: LibraryItems.uiTestService,
                                 protection: FakeProtection())
        guard case let .opened(library, _) = await vault.open() else {
            Issue.record("the fixture didn't open")
            return
        }
        #expect(try library.shows().isEmpty)
        await vault.close()
        let item = try #require(LibraryItems.databaseKey(
            library: UITestFixture.libraryID, service: LibraryItems.uiTestService,
            accessGroup: "group"))
        #expect(keychain.read(item, prompt: nil) == .found(UITestFixture.key))
        let secrets = try String(contentsOf: URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().appendingPathComponent("../../../KoraUITests/secrets.txt")
            .standardizedFileURL, encoding: .utf8)
        #expect(secrets.contains(UITestFixture.key.map { String(format: "%02x", $0) }.joined()))
    }

    @Test func resetRefusesAnyOtherFolder() {
        let base = TemporaryRoot()
        let apps = LibraryLocation(root: base.url.appendingPathComponent("kora"))
        #expect(!UITestFixture.reset(at: apps, keychain: KeychainDouble(), accessGroup: "group"))
        #expect(!FileManager.default.fileExists(atPath: apps.root.path))
    }
}
#endif
