import Foundation
import Testing
@testable import KoraKit

/// contracts/library-boundary.md `LibraryService`: calls in order, off the main
/// thread, with typed failures and fixed messages.
@Suite struct LibraryServiceTests {
    @Test func addListAndRemove() async throws {
        let service = try TestLibrary.service()
        let feed = try fixture("rss_mixed.xml")
        let added = try await service.add(address: "https://example.com/feed.xml", feed: feed).get()
        #expect(!added.alreadyPresent)

        let shows = try await service.shows().get()
        #expect(shows.map(\.title) == ["Mixed Example Show"])
        #expect(shows.first?.showID == added.show)
        let episodes = try await service.episodes(of: added.show).get()
        #expect(episodes.map(\.title) == ["Episode Two", "Episode One"])
        #expect(episodes.allSatisfy { $0.showID == added.show && $0.status == .unplayed })

        let again = try await service.add(address: "http://example.com/feed.xml/", feed: Data()).get()
        #expect(again.alreadyPresent)
        #expect(again.show == added.show)
        #expect(try await service.find(address: "feed://example.com/feed.xml").get() == added.show)

        try await service.remove(added.show).get()
        #expect(try await service.shows().get().isEmpty)
        #expect(await service.remove(added.show).failure == .notFound)
        #expect(await service.episodes(of: added.show).failure == .notFound)
    }

    @Test func failuresAreTyped() async throws {
        let service = try TestLibrary.service()
        let feed = try fixture("rss_mixed.xml")
        #expect(await service.add(address: "not a url", feed: feed).failure
            == .feed(.invalidAddress(.malformed)))
        #expect(await service.add(address: "https://example.com/a", feed: Data("x".utf8)).failure
            == .feed(.malformed))
        #expect(await service.add(address: "https://example.com/b",
                                  feed: try fixture("json_feed.json")).failure == .feed(.notAFeed))
        // IDs of the wrong length are simply not in the library.
        #expect(await service.episodes(of: ShowID(Data([1, 2, 3]))).failure == .notFound)
        #expect(try await service.shows().get().isEmpty)
    }

    @Test func boundaryErrorsMapToFailures() {
        let cases: [(KoraError, LibraryFailure)] = [
            (.NotFound, .notFound),
            (.LibraryUnavailable, .unavailable),
            (.RandomnessUnavailable, .randomnessUnavailable),
            (.OpmlNotXml, .opml(.notXml)),
            (.OpmlTruncated, .opml(.truncated)),
            (.OpmlNotOpml, .opml(.notOpml)),
            (.OpmlEncoding, .opml(.encoding)),
            (.OpmlTooLarge, .opml(.tooLarge)),
            (.AddressEmpty, .feed(.invalidAddress(.empty))),
            (.FeedUnsupported, .feed(.notAFeed)),
        ]
        for (error, expected) in cases {
            #expect(LibraryFailure(error) == expected, "\(error)")
        }
        #expect(LibraryFailure(boundaryError: CancellationError()) == .internalFault)
    }

    @Test func messagesAreFixed() {
        #expect(LibraryFailure.unavailable.message
            == "Something went wrong and kora can't use this library. Close kora and open it again.")
        #expect(LibraryMessages.libraryLocation.hasPrefix("Your library is kept only on this "))
        #expect(LibraryMessages.keepACopy
            == "Until then, export your subscriptions to keep a copy.")
        #expect(!LibraryMessages.importNotice.contains("saved"))
        let failures: [LibraryFailure] = [
            .notFound, .unavailable, .randomnessUnavailable, .internalFault,
            .opml(.notXml), .opml(.truncated), .opml(.encoding), .opml(.tooLarge),
        ]
        for failure in failures {
            #expect(!failure.message.isEmpty)
            #expect(!failure.message.contains("example"))
        }
        #expect(LibraryMessages.removeTitle("Mixed Example Show") == "Remove Mixed Example Show?")
        #expect(LibraryMessages.progress(3, of: 7) == "3 of 7")
        #expect(LibraryMessages.failedCount(2) == "2 shows couldn't be refreshed")
        #expect(LibraryMessages.failedCount(1) == "1 show couldn't be refreshed")
    }

    @Test func recordedFailuresUseSpec002Messages() {
        let cases: [(RefreshFailure, Bool, PreviewFailure)] = [
            (.offline, false, .offline),
            (.unreachable, false, .cannotReachServer),
            (.unreachable, true, .insecureServer),
            (.tooManyRedirects, true, .insecureServer),
            (.timedOut, true, .timedOut),
            (.httpStatus(status: 404), false, .serverError(404)),
            (.tooLarge, false, .tooLarge),
            (.malformed, false, .malformed),
            (.encoding, false, .malformed),
            (.unsupported, false, .notAFeed),
        ]
        for (reason, insecure, expected) in cases {
            #expect(LibraryMessages.refreshFailure(reason, wasInsecure: insecure)
                == expected.message, "\(reason)")
        }
        #expect(PreviewFailure.insecureServer.message
            == "This show's server may not offer a secure connection.")
    }
}
