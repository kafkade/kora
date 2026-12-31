import Foundation

/// Why a library action failed. Messages are fixed text per category: they never
/// include an address, a title or text from a feed or the system (FR-036).
public enum LibraryFailure: Error, Equatable, Hashable, Sendable {
    /// The show or episode isn't in the library any more.
    case notFound
    /// The library can't be trusted after a fault; kora must be reopened.
    case unavailable
    /// No new identity could be made; nothing changed.
    case randomnessUnavailable
    /// The address or feed couldn't be read.
    case feed(PreviewFailure)
    /// An OPML file couldn't be read.
    case opml(OpmlProblem)
    /// The chosen file couldn't be opened.
    case fileUnreadable
    /// Anything else, including a Rust panic, whose text is discarded.
    case internalFault

    public enum OpmlProblem: Equatable, Hashable, Sendable {
        case notXml
        case truncated
        case notOpml
        case encoding
        case tooLarge
    }

    public var message: String {
        switch self {
        case .notFound:
            "This is no longer in your library."
        case .unavailable:
            LibraryMessages.unavailable
        case .randomnessUnavailable:
            "kora couldn't add this right now. Nothing changed. Try again."
        case let .feed(failure):
            failure.message
        case .opml(.notXml), .opml(.notOpml):
            "This file isn't an OPML subscription list."
        case .opml(.truncated):
            "This file is incomplete."
        case .opml(.encoding):
            "This file's text can't be read."
        case .opml(.tooLarge):
            "This file is larger than kora can read (10 MB)."
        case .fileUnreadable:
            "kora couldn't open this file."
        case .internalFault:
            PreviewFailure.internalFault.message
        }
    }
}

extension LibraryFailure {
    init(_ error: KoraError) {
        switch error {
        case .NotFound: self = .notFound
        case .LibraryUnavailable: self = .unavailable
        case .RandomnessUnavailable: self = .randomnessUnavailable
        case .OpmlNotXml: self = .opml(.notXml)
        case .OpmlTruncated: self = .opml(.truncated)
        case .OpmlNotOpml: self = .opml(.notOpml)
        case .OpmlEncoding: self = .opml(.encoding)
        case .OpmlTooLarge: self = .opml(.tooLarge)
        case .AddressEmpty, .AddressMalformed, .AddressUnsupportedScheme, .AddressMissingHost,
             .FeedMalformed, .FeedEncoding, .FeedUnsupported:
            self = .feed(PreviewFailure(error))
        }
    }

    /// Any other error, including a Rust panic (`UniffiInternalError.rustPanic`),
    /// is an internal fault; its message is discarded because it may quote input.
    init(boundaryError error: any Error) {
        if let error = error as? KoraError {
            self.init(error)
        } else {
            self = .internalFault
        }
    }
}

/// Fixed wording from contracts/screens.md § Wording.
public enum LibraryMessages {
    /// The notice on Library, and before adding a show (D2, FR-008).
    /// Where the library lives, on the Library screen until backups (#84)
    /// exist (spec 006 FR-005, contracts/refusals.md § Notices).
    public static var libraryLocation: String {
        #if os(macOS)
        "Your library is kept only on this Mac. Backups come later."
        #else
        "Your library is kept only on this iPhone. Backups come later."
        #endif
    }
    /// Added by whichever of spec 004 PR 3 and spec 006 PR 3 merged second.
    public static let keepACopy = "Until then, export your subscriptions to keep a copy."
    public static let unavailable =
        "Something went wrong and kora can't use this library. Close kora and open it again."
    /// A failed retrieval of an address that began as `http` (D7).
    public static let insecureServer =
        "This show's server may not offer a secure connection."
    public static let noLongerInFeed = "No longer in the feed"
    /// Search found nothing (contracts/screens.md § Wording).
    public static let noMatches = "No matches in your library"
    public static let upNextEmpty = "Up Next is empty"
    public static let upNextHint = "Choose Play Next or Add to End on an episode to queue it."

    /// "Showing 200 of 1,234 episodes", when a search found more than it lists.
    public static func moreEpisodes(shown: Int, total: Int) -> String? {
        guard total > shown else { return nil }
        return "Showing \(shown.formatted()) of \(total.formatted()) episodes"
    }

    /// Where an episode in progress stopped, and the time left when the
    /// duration is known and something is left: "At 30 min · 30 min left".
    /// Nil unless the episode is in progress (FR-005, D3).
    public static func position(of episode: EpisodeItem) -> String? {
        guard episode.status == .inProgress else { return nil }
        var parts = ["At \(duration(milliseconds: episode.positionMs))"]
        if let left = episode.timeLeftMs, left > 0 {
            parts.append("\(duration(milliseconds: left)) left")
        }
        return parts.joined(separator: " · ")
    }

    /// A length in hours, minutes and seconds, at most two units, in the
    /// device's language: "1 hr, 5 min".
    public static func duration(milliseconds: UInt64) -> String {
        Duration.seconds(Int64(clamping: milliseconds / 1000))
            .formatted(.units(allowed: [.hours, .minutes, .seconds], width: .abbreviated,
                              maximumUnitCount: 2))
    }

    /// An episode's state in words, never colour alone (FR-005, FR-034).
    public static func status(of episode: EpisodeItem) -> String {
        let status = switch episode.status {
        case .unplayed: "Unplayed"
        case .inProgress: "In progress"
        case .played: "Played"
        }
        var parts = [status]
        if episode.inUpNext { parts.append("In Up Next") }
        if !episode.inFeed { parts.append(noLongerInFeed) }
        return parts.joined(separator: ", ")
    }

    /// "Remove [show]?"
    public static func removeTitle(_ show: String) -> String {
        "Remove \(show)?"
    }

    public static let removeMessage =
        "This removes the show and its episodes, their Up Next entries, and their played state and positions."

    /// "[n] of [total]"
    public static func progress(_ done: Int, of total: Int) -> String {
        "\(done) of \(total)"
    }

    /// "[n] shows couldn't be refreshed"
    public static func failedCount(_ count: Int) -> String {
        count == 1 ? "1 show couldn't be refreshed" : "\(count) shows couldn't be refreshed"
    }

    /// Why a show's last refresh failed: spec 002's message for the category,
    /// or the insecure-server message for an address that began as `http`.
    public static func refreshFailure(_ reason: RefreshFailure, wasInsecure: Bool) -> String {
        PreviewFailure(reason, wasInsecure: wasInsecure).message
    }
}

extension PreviewFailure {
    /// The transport's category, as the shared core records it.
    var refreshFailure: RefreshFailure {
        switch self {
        case .offline: .offline
        case .timedOut: .timedOut
        case let .serverError(status): .httpStatus(status: UInt16(clamping: status))
        case .tooLarge: .tooLarge
        case .notAFeed: .unsupported
        case .malformed: .malformed
        // The transport reports any other failure to reach the server, and a
        // response it can't use, as unreachable.
        case .cannotReachServer, .insecureServer, .internalFault, .invalidAddress: .unreachable
        }
    }

    /// The category a recorded failure is shown as.
    init(_ reason: RefreshFailure, wasInsecure: Bool) {
        switch reason {
        case .offline: self = .offline
        case .unreachable, .tooManyRedirects:
            self = wasInsecure ? .insecureServer : .cannotReachServer
        case .timedOut: self = .timedOut
        case let .httpStatus(status): self = .serverError(Int(status))
        case .tooLarge: self = .tooLarge
        case .malformed, .encoding: self = .malformed
        case .unsupported: self = .notAFeed
        }
    }
}

// MARK: Opening the library (spec 006 contracts/refusals.md)

/// A failure's words: a heading from its phase and a message from its
/// category. Neither holds a path, file name, key, id, title, address or count.
public struct StartupMessage: Equatable, Sendable {
    public let title: String
    public let body: String
    /// Try again is offered only where trying again can change the result.
    public let offersTryAgain: Bool
    /// Get help is always offered; nothing else ever is (D3 A).
    public var offersGetHelp: Bool { true }
}

extension LibraryMessages {
    /// What a failure to open or make the library says.
    public static func startup(_ failure: StartupFailure) -> StartupMessage {
        let wording = refusal(failure.category)
        var body = wording.statement
        if failure.rolledBack {
            body += " " + rolledBack
        } else if failure.phase == .refused, let unchanged = wording.unchanged {
            body += " " + unchanged
        }
        return StartupMessage(title: title(failure.phase), body: body,
                              offersTryAgain: offersTryAgain(failure))
    }

    /// Whether Try again can change the result for this failure.
    public static func offersTryAgain(_ failure: StartupFailure) -> Bool {
        refusal(failure.category).tryAgain
    }

    /// Each phase's heading (contracts/refusals.md § Rules, Three phases).
    static func title(_ phase: StartupFailure.Phase) -> String {
        switch phase {
        case .refused: "kora didn't open your library"
        case .creationFailed: "kora couldn't finish making your library"
        case .maintenanceFailed: "kora opened your library but couldn't finish preparing it"
        }
    }

    /// Replaces any "nothing was changed" when the database first rolled back an
    /// unfinished save (table B row B11).
    static let rolledBack =
        "kora first finished rolling back an unfinished save, which loses nothing that was saved."

    /// A category's statement, the clause that says nothing changed (shown only
    /// for a refusal with no rollback), and whether Try again is offered.
    static func refusal(_ category: Refusal)
        -> (statement: String, unchanged: String?, tryAgain: Bool)
    {
        switch category {
        case .unsafeDatabaseCode:
            ("This copy of kora can't open its library safely, so it hasn't tried.", nil, false)
        case .libraryMissing:
            ("kora's library isn't on this device, but signs of it are. kora won't start a new "
                + "library in its place.", nil, true)
        case .notEncrypted:
            ("kora's library file isn't encrypted, so it isn't one kora made.",
             "kora left it as it is.", false)
        case .wrongKey:
            ("kora's key doesn't match its library.", "Nothing was changed.", true)
        case .damaged:
            ("kora's library looks damaged.", "kora left it as it is, so nothing more is lost.",
             false)
        case .wrongKeyOrDamaged:
            ("kora's library doesn't open: either its key doesn't match or the file is damaged.",
             "Nothing was changed.", true)
        case .needsRepair:
            ("kora stopped while saving, and can't safely finish the repair.",
             "Nothing was changed.", true)
        case .busy:
            ("Another copy of kora is using the library. Close it, then try again.", nil, true)
        case .alreadyExists:
            ("kora found library files where it expected none, and left them alone.", nil, false)
        case .cantWrite:
            ("kora can open its library but can't save to it. Check the free space on this "
                + "device, then try again.", nil, true)
        case .failed:
            ("kora couldn't open its library. Nothing was deleted or replaced.", nil, true)
        case .pointerUnreadable:
            ("kora can't read the note that says which library is yours, so it hasn't opened or "
                + "made one.", nil, false)
        case .newerKora:
            ("This library was saved by a newer version of kora. Update kora to open it.", nil,
             false)
        case .libraryWithoutPointer:
            ("kora found library files but not the note that says which is yours, so it hasn't "
                + "opened or made one.", nil, false)
        case .unexpectedFiles:
            ("kora found files it doesn't recognise beside its library, and left them alone.",
             nil, false)
        case .notProtected:
            ("kora couldn't confirm its library's files are protected on this device, so it "
                + "hasn't opened them.", nil, true)
        case .keyUnreadable:
            ("kora couldn't read its key from this device's keychain.", "Nothing was changed.",
             true)
        case .keyMissing:
            ("kora's library is here, but its key isn't on this device. kora won't start a new "
                + "library in its place.", nil, false)
        case .notKoraLibrary:
            ("kora's library file belongs to something else.", "kora left it as it is.", false)
        case .keyExists:
            ("kora found a key it didn't expect, and left it alone.", nil, false)
        case .keyNotSaved:
            ("kora couldn't keep a key for a new library on this device, so it didn't make one.",
             nil, true)
        case .noRandomness:
            ("kora couldn't make a new key on this device just now.", nil, true)
        case .noAccessGroup:
            ("This copy of kora is missing a setting it needs to keep its key.",
             "Nothing was changed.", false)
        }
    }

    /// While the key can't be read yet (row A9).
    public static let opening = "Opening your library…"

    public static var waitingForUnlock: String {
        #if os(macOS)
        "kora can't read its key yet. Try again after you sign in."
        #else
        "Unlock your iPhone to open your library."
        #endif
    }

    /// A notice, shown once after the library opens.
    public static func notice(_ notice: StartupNotice) -> String {
        switch notice {
        case .journalRepaired:
            "kora stopped while saving last time. It finished the repair safely; anything saved "
                + "before then is here."
        case .keyCheckRepaired:
            "kora repaired a small file it uses to check its key. Your library is unchanged."
        case .startedAgain:
            "This device had a kora library before, but neither it nor its key is here now, as "
                + "after setting up a new device from a backup. kora has started a new, empty "
                + "library."
        }
    }

    /// Get help (Q5): what kora has and hasn't done, and where to read more.
    /// It doesn't claim the library is present or unchanged.
    public static let getHelpTitle = "Get help"
    public static let getHelp = [
        "kora hasn't deleted or replaced anything while trying to open your library.",
        "Deleting kora removes what kora keeps on this device.",
        "kora's wiki explains what each message means and what you can do.",
    ]
    public static let getHelpLinkTitle = "Open kora's wiki"
    public static let getHelpLinkNote = "Nothing is sent unless you follow the link."
    public static let getHelpURL = URL(string: "https://kora.kafkade.com")!
}

// MARK: Import and export (spec 004 contracts/screens.md)

extension LibraryMessages {
    public static let importTitle = "Import Subscriptions"
    public static let exportTitle = "Export Subscriptions"

    /// "[n] new shows"
    public static func newShows(_ count: Int) -> String {
        count == 1 ? "1 new show" : "\(count) new shows"
    }

    /// "[n] already in your library"
    public static func alreadyPresent(_ count: Int) -> String {
        "\(count) already in your library"
    }

    /// "[n] can't be imported"
    public static func skipped(_ count: Int) -> String {
        "\(count) can't be imported"
    }

    /// "Import [n] shows"
    public static func importAction(_ count: Int) -> String {
        count == 1 ? "Import 1 Show" : "Import \(count) Shows"
    }

    /// Before confirming: kora reads each new show's feed, and keeps nothing.
    public static let importNotice =
        "kora reads each new show's feed, a few at a time, which contacts each show's server."

    /// Why an entry can't be imported.
    public static func skipReason(_ reason: SkipReason) -> String {
        switch reason {
        case .missingAddress: "It has no feed address."
        case .addressEmpty: "Its feed address is empty."
        case .addressMalformed: "Its feed address isn't a valid web address."
        case .addressUnsupportedScheme: "Its feed address isn't a web address."
        case .addressMissingHost: "Its feed address has no host."
        }
    }

    /// The private-feeds choice before an export.
    public static let privateExportMessage =
        "These shows have private addresses. Anyone who has the file could use them."
    public static let leaveThemOut = "Leave Them Out"
    public static let includeThem = "Include Them"
}
