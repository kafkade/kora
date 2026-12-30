import Foundation
import Testing
@testable import KoraKit

/// What the library screens observe: reloaded after each change.
@MainActor
@Suite struct LibraryModelTests {
    private func model(_ server: FeedServer = FeedServer()) -> LibraryModel {
        LibraryModel(makeTransport: { server })
    }

    @Test func addReloadsAndRemoveForgets() async throws {
        let library = model()
        #expect(library.shows.isEmpty)
        #expect(library.failure == nil)
        let show = try await library.add(address: "https://example.com/feed.xml",
                                         feed: try fixture("rss_mixed.xml")).get()
        #expect(library.shows.map(\.title) == ["Mixed Example Show"])
        await library.loadEpisodes(of: show)
        #expect(library.episodes[show]?.count == 2)

        try await library.remove(show).get()
        #expect(library.shows.isEmpty)
        #expect(library.episodes[show] == nil)
        #expect(await library.remove(show).failure == .notFound)
    }

    @Test func showsAreListedByTitle() async throws {
        let library = model()
        for (name, title) in [("b", "beta"), ("a", "Álpha"), ("c", "Gamma")] {
            _ = await library.add(address: "https://example.com/\(name)",
                                  feed: rss(title, episodes: ["One"]))
        }
        #expect(library.shows.map(\.title) == ["Álpha", "beta", "Gamma"])
    }

    @Test func previewHandsItsBytesToAdd() async throws {
        let server = FeedServer()
        server.serve("https://example.com/feed.xml", .success(try fixture("rss_mixed.xml")))
        let library = model(server)
        let preview = PreviewModel(transport: server, library: library)
        preview.submit(address: "https://example.com/feed.xml")
        await preview.settle()
        guard case .loaded = preview.state else {
            Issue.record("the preview did not load: \(preview.state)")
            return
        }
        let show = try await preview.add().get()
        #expect(library.shows.map(\.showID) == [show])
        // Added from the preview's bytes, without retrieving again.
        #expect(server.requests.count == 1)

        // An equivalent address is recognized before anything is retrieved.
        preview.submit(address: "http://example.com/feed.xml/")
        await preview.settle()
        #expect(preview.state == .alreadyInLibrary(show))
        #expect(server.requests.count == 1)
    }

    @Test func insecureAddressFailureSaysSo() async {
        let server = FeedServer()
        let preview = PreviewModel(transport: server, library: model(server))
        preview.submit(address: "http://example.com/old.xml")
        await preview.settle()
        #expect(preview.state == .failed(.insecureServer))
        #expect(server.requests.map(\.absoluteString) == ["https://example.com/old.xml"])
    }

    @Test func episodeStatusIsWritten() {
        func episode(_ status: EpisodeStatus, upNext: Bool = false, inFeed: Bool = true)
            -> EpisodeItem
        {
            EpisodeItem(id: Data(count: 16), show: Data(count: 16), showTitle: "S", title: "E",
                        publishedUtcSecs: nil, durationSecs: nil, status: status, positionMs: 0,
                        timeLeftMs: nil, inUpNext: upNext, inFeed: inFeed)
        }
        let cases: [(EpisodeItem, String)] = [
            (episode(.unplayed), "Unplayed"),
            (episode(.inProgress), "In progress"),
            (episode(.played), "Played"),
            (episode(.unplayed, upNext: true), "Unplayed, In Up Next"),
            (episode(.played, inFeed: false), "Played, No longer in the feed"),
        ]
        for (item, words) in cases {
            #expect(LibraryMessages.status(of: item) == words)
        }
    }
}
