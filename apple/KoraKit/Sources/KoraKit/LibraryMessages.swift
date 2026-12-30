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
    public static let nothingIsSaved =
        "Nothing is saved yet. This build forgets your library when it closes."
    public static let unavailable =
        "Something went wrong and kora can't use this library. Close kora and open it again."
    /// A failed retrieval of an address that began as `http` (D7).
    public static let insecureServer =
        "This show's server may not offer a secure connection."
    public static let noLongerInFeed = "No longer in the feed"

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
