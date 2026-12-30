import Foundation
import Testing
@testable import KoraKit

/// No message, notice or failure text holds a key, library id, path or library
/// content (spec 006 FR-012).
@Suite struct DiagnosticsTests {
    private let sentinels = [
        String(repeating: "5e", count: 32),
        String(repeating: "c3", count: 16),
        "/private/var/kora-sentinel",
        "KORA-SENTINEL",
        "library-pointer",
        "library.db",
    ]

    private func check(_ text: String, _ context: String) {
        for sentinel in sentinels {
            #expect(!text.lowercased().contains(sentinel.lowercased()), "\(context): \(text)")
        }
    }

    @Test func messagesCarryNoContent() {
        for category in allRefusals {
            for phase in [StartupFailure.Phase.refused, .creationFailed, .maintenanceFailed] {
                for rolledBack in [false, true] {
                    let failure = StartupFailure(phase: phase, category: category,
                                                 rolledBack: rolledBack)
                    let message = LibraryMessages.startup(failure)
                    check(message.title + " " + message.body, "\(category)")
                    check(String(describing: failure) + String(reflecting: failure),
                          "\(category)")
                    var mirrored = ""
                    dump(failure, to: &mirrored)
                    check(mirrored, "\(category)")
                }
            }
        }
        for notice in [StartupNotice.journalRepaired, .keyCheckRepaired, .startedAgain] {
            check(LibraryMessages.notice(notice), "\(notice)")
        }
        check(LibraryMessages.waitingForUnlock, "waiting")
        check(LibraryMessages.getHelp.joined(), "get help")
        let failures: [LibraryFailure] = [.notFound, .unavailable, .randomnessUnavailable,
                                          .internalFault, .opml(.notXml)]
        for failure in failures {
            var mirrored = ""
            dump(failure, to: &mirrored)
            check(failure.message + String(describing: failure) + mirrored, "\(failure)")
        }
    }

    @Test func aRefusedOpenCarriesNoPath() async {
        let root = TemporaryRoot()
        let vault = LibraryVault(
            location: LibraryLocation(root: root.url.appendingPathComponent("KORA-SENTINEL")),
            keychain: LoggingKeychain(.init(), log: EventLog()), accessGroup: "group",
            protection: FakeProtection())
        try? FileManager.default.createDirectory(
            at: root.url.appendingPathComponent("KORA-SENTINEL"), withIntermediateDirectories: true)
        try? Data("garbage".utf8).write(
            to: root.url.appendingPathComponent("KORA-SENTINEL/library-pointer"))
        let outcome = await vault.open()
        var text = ""
        dump(outcome, to: &text)
        check(text, "outcome")
        await vault.close()
    }
}
