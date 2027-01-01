import Foundation
import KafkadeKeychain
import KafkadeTestSupport
import Testing
@testable import KoraKit

/// Spec 008 FR-004 and FR-010: kora's own Keychain stores answer whether an
/// item exists and list items as kafkade-core v0.4.0 requires, and launch asks
/// neither (D3 A).
@Suite struct KeychainStoreTests {
    @Test func loggingKeychainConforms() {
        let store = LoggingKeychain(KeychainDouble(), log: EventLog())
        #expect(KeychainConformance.problems(in: store, accessGroup: "test.kora.group",
                                             otherAccessGroup: "test.kora.other") == [])
    }

    #if os(macOS)
    /// The probe runs only on the Mac, as `LibraryLockTests` do.
    @Test(.enabled(if: Probe.url != nil)) func probeKeychainConforms() throws {
        let device = ProbeDevice()
        #expect(try Probe.run(["keychain-check", device.keychain.path]) == "conforms")
    }
    #endif

    @Test func launchNeitherChecksNorListsItems() async {
        let device = VaultDevice()
        let keychain = LoggingKeychain(device.keychain, log: device.log)
        for _ in 0..<2 {
            let vault = device.vault(keychain: keychain)
            guard case .opened = await vault.open() else {
                Issue.record("the library didn't open")
                return
            }
            await vault.close()
        }
        #expect(device.log.all.contains("keychain.save"))
        #expect(!device.log.all.contains("keychain.exists"))
        #expect(!device.log.all.contains("keychain.list"))
    }
}
