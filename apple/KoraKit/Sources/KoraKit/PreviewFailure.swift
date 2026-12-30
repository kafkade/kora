/// Why a preview failed (data-model.md `PreviewFailure`). Messages are fixed
/// text per category: they never include an address, host, response body or
/// system error text (FR-010, FR-021).
public enum PreviewFailure: Error, Equatable, Hashable, Sendable {
    case invalidAddress(InvalidAddressReason)
    case offline
    case timedOut
    case cannotReachServer
    /// An address that began as `http` couldn't be reached over `https` (D7).
    case insecureServer
    case serverError(Int)
    case tooLarge
    case notAFeed
    case malformed
    case internalFault

    public enum InvalidAddressReason: Equatable, Hashable, Sendable {
        case empty
        case malformed
        case unsupportedScheme
        case missingHost
    }

    public var message: String {
        switch self {
        case .invalidAddress(.empty):
            "Enter the address of a podcast feed."
        case .invalidAddress(.malformed):
            "This isn't a valid web address."
        case .invalidAddress(.unsupportedScheme):
            "kora can only read web addresses that start with https:// or http://."
        case .invalidAddress(.missingHost):
            "This address is missing the name of its server."
        case .offline:
            "You're offline. Connect to the internet and try again."
        case .timedOut:
            "The server took too long to respond."
        case .cannotReachServer:
            "kora couldn't reach this feed's server."
        case .insecureServer:
            LibraryMessages.insecureServer
        case let .serverError(status):
            "The server returned an error (status \(status))."
        case .tooLarge:
            "This feed is larger than kora can preview (25 MB)."
        case .notAFeed:
            "This address isn't a podcast feed kora can read."
        case .malformed:
            "This feed is damaged or incomplete."
        case .internalFault:
            "Something went wrong inside kora. Try again."
        }
    }
}

extension PreviewFailure {
    init(_ error: KoraError) {
        switch error {
        case .AddressEmpty: self = .invalidAddress(.empty)
        case .AddressMalformed: self = .invalidAddress(.malformed)
        case .AddressUnsupportedScheme: self = .invalidAddress(.unsupportedScheme)
        case .AddressMissingHost: self = .invalidAddress(.missingHost)
        case .FeedMalformed, .FeedEncoding: self = .malformed
        case .FeedUnsupported: self = .notAFeed
        // Library and file errors never come from a preview.
        case .NotFound, .LibraryUnavailable, .RandomnessUnavailable, .OpmlNotXml,
             .OpmlTruncated, .OpmlNotOpml, .OpmlEncoding, .OpmlTooLarge:
            self = .internalFault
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
