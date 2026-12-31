import Foundation
import Testing
@testable import KoraKit

/// Refresh when asked (D6): at most four feeds at once, each show once at a
/// time, stoppable, continuing past failures, `https` only (FR-011, FR-014 to
/// FR-017, SC-005).
@MainActor
@Suite struct RefreshCoordinatorTests {
    /// A library with `count` shows at https://example.com/<n>.xml.
    private func library(_ server: FeedServer, shows count: Int,
                         address: (Int) -> String = { "https://example.com/\($0).xml" })
        async throws -> LibraryModel
    {
        let library = TestLibrary.model(makeTransport: { server })
        for index in 0..<count {
            _ = try await library.add(address: address(index),
                                      feed: rss("Show \(index)", episodes: ["One"])).get()
        }
        return library
    }

    private func serveAll(_ server: FeedServer, _ count: Int, episodes: [String] = ["One", "Two"]) {
        for index in 0..<count {
            server.serve("https://example.com/\(index).xml",
                         .success(rss("Show \(index)", episodes: episodes)))
        }
    }

    @Test func retrievesAtMostFourAtOnce() async throws {
        let server = FeedServer(delay: .milliseconds(100))
        serveAll(server, 10)
        let library = try await library(server, shows: 10)
        library.refreshAll()
        #expect(library.progress == .init(done: 0, total: 10))
        await library.settle()
        #expect(server.requests.count == 10)
        #expect(server.mostAtOnce == 4)
        #expect(library.progress == nil)
        #expect(library.failedShows.isEmpty)
    }

    @Test func limitHoldsAcrossSeparateRefreshes() async throws {
        let server = FeedServer(delay: .milliseconds(300))
        serveAll(server, 8)
        let library = try await library(server, shows: 8)
        for show in library.shows.prefix(5) {
            library.refresh(show.showID)
        }
        library.refreshAll()
        await library.settle()
        #expect(server.requests.count == 8)
        #expect(server.mostAtOnce <= 4)
        #expect(library.refreshing.isEmpty)
        #expect(library.failedShows.isEmpty)
    }

    @Test(.timeLimit(.minutes(1))) func stoppingReleasesEverySlot() async throws {
        let slow = FeedServer(delay: .seconds(5))
        serveAll(slow, 8)
        let library = try await library(slow, shows: 8)
        for show in library.shows {
            library.refresh(show.showID)
        }
        library.refreshAll()
        // Wait until four retrievals have started, however slow the machine is,
        // then check that no fifth starts while all four are held for 5 seconds.
        await slow.waitForRequests(4)
        try await Task.sleep(for: .milliseconds(100))
        #expect(slow.requests.count == 4)
        library.stopRefreshing()
        await library.settle()
        #expect(library.refreshing.isEmpty)
        #expect(library.progress == nil)

        // Every slot came back: four new retrievals run at once.
        for index in 0..<8 {
            slow.serve("https://example.com/\(index).xml",
                       .success(rss("Show \(index)", episodes: ["One"])), delay: .milliseconds(200))
        }
        library.refreshAll()
        await library.settle()
        #expect(slow.requests.count == 12)
        #expect(library.failedShows.isEmpty)
    }

    @Test(.timeLimit(.minutes(1))) func aRunningRefreshJoinsRefreshAll() async throws {
        let server = FeedServer(delay: .milliseconds(20))
        serveAll(server, 2)
        let library = try await library(server, shows: 2)
        let held = try #require(library.shows.first { $0.title == "Show 0" }).showID
        // Show 0's retrieval stays open until the test releases it, then fails.
        server.serve("https://example.com/0.xml", .failure(.serverError(500)))
        server.hold("https://example.com/0.xml")
        library.refresh(held)
        await server.waitForRequests(1)
        library.refreshAll()
        #expect(library.progress == .init(done: 0, total: 2))
        while library.progress?.done != 1 {
            try await Task.sleep(for: .milliseconds(5))
        }
        // Show 1 is done; Show 0 is still the first refresh's, and still running.
        #expect(library.progress == .init(done: 1, total: 2))
        #expect(library.refreshing == [held])
        server.release("https://example.com/0.xml")
        await library.settle()
        #expect(server.requests.count == 2)
        #expect(library.refreshing.isEmpty)
        #expect(library.progress == nil)
        #expect(library.failedShows == [held])
        #expect(library.failedShowItems.map(\.title) == ["Show 0"])
    }

    @Test func oneRefreshPerShowAtATime() async throws {
        let server = FeedServer(delay: .milliseconds(200))
        serveAll(server, 1)
        let library = try await library(server, shows: 1)
        let show = try #require(library.shows.first?.showID)
        library.refresh(show)
        library.refresh(show)
        library.refreshAll()
        #expect(library.refreshing == [show])
        await library.settle()
        #expect(server.requests.count == 1)
        #expect(library.refreshing.isEmpty)
    }

    @Test func refreshesOneShowOrAll() async throws {
        let server = FeedServer()
        serveAll(server, 3)
        let library = try await library(server, shows: 3)
        let first = try #require(library.shows.first)
        await library.loadEpisodes(of: first.showID)
        library.refresh(first.showID)
        await library.settle()
        #expect(server.requests.count == 1)
        #expect(library.episodes[first.showID]?.count == 2)
        library.refreshAll()
        await library.settle()
        #expect(server.requests.count == 4)
    }

    @Test func requestsGoOnlyToTheShowsInvolved() async throws {
        let server = FeedServer()
        serveAll(server, 3)
        let library = try await library(server, shows: 3)
        let show = try #require(library.shows.first { $0.title == "Show 1" })
        library.refresh(show.showID)
        await library.settle()
        #expect(server.requests.map(\.absoluteString) == ["https://example.com/1.xml"])
    }

    @Test func stopsAndContinuesPastFailures() async throws {
        let server = FeedServer(delay: .milliseconds(50))
        serveAll(server, 6)
        server.serve("https://example.com/1.xml", .failure(.serverError(500)))
        server.serve("https://example.com/4.xml", .success(Data("not a feed".utf8)))
        let library = try await library(server, shows: 6)
        library.refreshAll()
        await library.settle()
        #expect(server.requests.count == 6)
        #expect(Set(library.failedShowItems.map(\.title)) == ["Show 1", "Show 4"])
        let failed = try #require(library.shows.first { $0.title == "Show 1" })
        #expect(failed.lastRefresh == .failed(reason: .httpStatus(status: 500)))
        let worked = try #require(library.shows.first { $0.title == "Show 2" })
        #expect(worked.lastRefresh == .succeeded)

        // A retry of the failed shows only.
        serveAll(server, 6)
        library.retryFailed()
        await library.settle()
        #expect(server.requests.count == 8)
        #expect(library.failedShowItems.isEmpty)

        // Stopping leaves shows not yet refreshed as they were.
        let slow = FeedServer(delay: .seconds(2))
        serveAll(slow, 8)
        let stopping = try await self.library(slow, shows: 8)
        stopping.refreshAll()
        try await Task.sleep(for: .milliseconds(100))
        stopping.stopRefreshing()
        await stopping.settle()
        #expect(slow.requests.count == 4)
        #expect(stopping.shows.allSatisfy { $0.lastRefresh == .succeeded })
        #expect(stopping.progress == nil)
        #expect(stopping.refreshing.isEmpty)
    }

    @Test func followsOneMovePerRefresh() async throws {
        let server = FeedServer()
        let library = try await library(server, shows: 1)
        server.serve("https://example.com/0.xml", .success(
            rss("Show 0", episodes: ["One"], announce: "https://new.example.com/feed")))
        server.serve("https://new.example.com/feed", .success(
            rss("Show 0", episodes: ["One"], announce: "https://third.example.com/feed")))
        library.refreshAll()
        await library.settle()
        #expect(server.requests.map(\.absoluteString)
            == ["https://example.com/0.xml", "https://new.example.com/feed"])
        // The next refresh starts from the new address and makes the next move.
        library.refreshAll()
        await library.settle()
        #expect(server.requests.map(\.absoluteString).suffix(2)
            == ["https://new.example.com/feed", "https://third.example.com/feed"])
        #expect(library.shows.count == 1)
    }

    @Test func nothingRefreshesUnasked() async throws {
        let factory = RecordingFactory()
        let library = TestLibrary.model(makeTransport: factory.make)
        _ = try await library.add(address: "https://example.com/feed.xml",
                                  feed: try fixture("rss_mixed.xml")).get()
        await library.reload()
        let show = try #require(library.shows.first)
        await library.loadEpisodes(of: show.showID)
        try await Task.sleep(for: .milliseconds(200))
        #expect(factory.count == 0)
    }

    @Test func insecureAddressesAreRetrievedSecurely() async throws {
        let server = FeedServer()
        let library = try await library(server, shows: 2) { "http://example.com/\($0).xml" }
        #expect(library.shows.allSatisfy { !$0.wasInsecure })
        serveAll(server, 2)
        library.refreshAll()
        await library.settle()
        #expect(server.requests.count == 2)
        #expect(server.requests.allSatisfy { $0.scheme == "https" })
    }

    @Test func failureMessagesNeverContainAddress() async throws {
        let server = FeedServer()
        let address = "https://private.example.com/feed?token=abc123def456ghi789"
        let library = TestLibrary.model(makeTransport: { server })
        _ = try await library.add(address: address, feed: rss("Private", episodes: ["One"])).get()
        for failure in [PreviewFailure.serverError(403), .offline, .cannotReachServer, .tooLarge] {
            server.serve(address, .failure(failure))
            library.refreshAll()
            await library.settle()
            let show = try #require(library.failedShowItems.first)
            guard case let .failed(reason) = show.lastRefresh else {
                Issue.record("expected a failure, got \(show.lastRefresh)")
                continue
            }
            let message = LibraryMessages.refreshFailure(reason, wasInsecure: show.wasInsecure)
            for rendered in [message, "\(show.lastRefresh)", String(reflecting: reason)] {
                #expect(!rendered.contains("example"))
                #expect(!rendered.contains("abc123"))
            }
        }
    }

    @Test func feedRequestRedactsAddress() async throws {
        let library = try TestLibrary.service()
        let address = "https://private.example.com/feed?token=abc123def456ghi789"
        let show = try await library.add(address: address, feed: rss("P", episodes: ["One"])).get()
        let ticket = try await library.beginRefresh(show.show).get()
        let feed = try #require(ticket.feed)
        #expect(feed.isPrivate)
        for value in [ticket as Any, feed as Any] {
            var dumped = ""
            dump(value, to: &dumped)
            for rendered in [String(describing: value), String(reflecting: value), dumped] {
                #expect(!rendered.contains("example"), "\(rendered)")
                #expect(!rendered.contains("abc123"), "\(rendered)")
                #expect(!rendered.contains("https"), "\(rendered)")
            }
        }
    }
}
