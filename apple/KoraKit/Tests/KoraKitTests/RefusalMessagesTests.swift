import Foundation
import Testing
@testable import KoraKit

/// Every category in spec 006 contracts/refusals.md.
let allRefusals: [Refusal] = [
    .unsafeDatabaseCode, .libraryMissing, .notEncrypted, .wrongKey, .damaged, .wrongKeyOrDamaged,
    .needsRepair, .busy, .alreadyExists, .cantWrite, .failed, .pointerUnreadable, .newerKora,
    .libraryWithoutPointer, .unexpectedFiles, .notProtected, .keyUnreadable, .keyMissing,
    .notKoraLibrary, .keyExists, .keyNotSaved, .noRandomness, .noAccessGroup,
]

/// spec 006 contracts/refusals.md: each refusal's words and actions (FR-008,
/// FR-009, D3 A).
@Suite struct RefusalMessagesTests {
    @Test func everyRefusalHasItsOwnMessage() {
        let bodies = allRefusals.map {
            LibraryMessages.startup(StartupFailure(phase: .refused, category: $0)).body
        }
        #expect(Set(bodies).count == allRefusals.count)
        #expect(bodies.allSatisfy { !$0.isEmpty })
    }

    @Test func refusalOffersOnlyTryAgainAndHelp() {
        let tryAgain: Set<Refusal> = [
            .libraryMissing, .wrongKey, .wrongKeyOrDamaged, .needsRepair, .busy, .cantWrite,
            .failed, .notProtected, .keyUnreadable, .keyNotSaved, .noRandomness,
        ]
        for category in allRefusals {
            let message = LibraryMessages.startup(StartupFailure(phase: .refused, category: category))
            #expect(message.offersGetHelp, "\(category)")
            #expect(message.offersTryAgain == tryAgain.contains(category), "\(category)")
            // No erase, reset or new library is ever offered.
            for word in ["erase", "reset", "delete", "new library"] {
                #expect(!message.body.lowercased().contains("\(word) your"), "\(category)")
            }
        }
    }

    @Test func eachPhaseFramesTheMessage() {
        let titles = [StartupFailure.Phase.refused, .creationFailed, .maintenanceFailed].map {
            LibraryMessages.startup(StartupFailure(phase: $0, category: .failed)).title
        }
        #expect(titles == ["kora didn't open your library",
                           "kora couldn't finish making your library",
                           "kora opened your library but couldn't finish preparing it"])
        // Only a refusal says nothing changed.
        let creation = LibraryMessages.startup(StartupFailure(phase: .creationFailed,
                                                              category: .keyUnreadable))
        #expect(!creation.body.contains("Nothing was changed"))
    }

    @Test func rolledBackRefusalSaysSo() {
        for category in [Refusal.newerKora, .notKoraLibrary, .failed] {
            let plain = LibraryMessages.startup(StartupFailure(phase: .refused, category: category))
            let rolled = LibraryMessages.startup(StartupFailure(phase: .refused, category: category,
                                                                rolledBack: true))
            #expect(rolled.body.contains("finished rolling back an unfinished save"))
            #expect(!plain.body.contains("rolling back"))
            #expect(!rolled.body.contains("Nothing was changed"))
            #expect(!rolled.body.contains("left it as it is"))
        }
        // Only a refusal can have rolled back.
        #expect(!StartupFailure(phase: .creationFailed, category: .failed, rolledBack: true)
            .rolledBack)
    }

    @Test func getHelpClaimsNothingUnverified() {
        let copy = (LibraryMessages.getHelp + [LibraryMessages.getHelpLinkNote]).joined(separator: " ")
            .lowercased()
        for claim in ["is safe", "is unchanged", "still here", "is present", "intact"] {
            #expect(!copy.contains(claim), "\(claim)")
        }
        #expect(LibraryMessages.getHelpURL.absoluteString == "https://kora.kafkade.com")
    }
}
