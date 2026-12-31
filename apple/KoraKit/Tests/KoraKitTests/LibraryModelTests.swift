import Foundation
import Testing
@testable import KoraKit

/// What the library screens observe: reloaded after each change.
@MainActor
@Suite struct LibraryModelTests {
    private func model(_ server: FeedServer = FeedServer()) -> LibraryModel {
        TestLibrary.model(makeTransport: { server })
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

    /// A show with episodes A, B and C, opened, so its episodes are loaded.
    private func queueable(_ library: LibraryModel) async throws -> (ShowID, [EpisodeID]) {
        let show = try await library.add(address: "https://example.com/q.xml",
                                         feed: rss("Queue", episodes: ["A", "B", "C"])).get()
        await library.loadEpisodes(of: show)
        let ids = try #require(library.episodes[show]).map(\.episodeID)
        #expect(ids.count == 3)
        return (show, ids)
    }

    @Test func queueActionsReload() async throws {
        let library = model()
        let (show, ids) = try await queueable(library)
        let (a, b, c) = (ids[0], ids[1], ids[2])
        func titles() -> [String] { library.upNext.map(\.title) }

        try await library.addToEnd(a).get()
        try await library.addToEnd(b).get()
        try await library.playNext(c).get()
        #expect(titles() == ["C", "A", "B"])
        #expect(library.upNext.allSatisfy { $0.inUpNext })
        #expect(library.episodes[show]?.allSatisfy { $0.inUpNext } == true)
        #expect(library.shows.first?.queuedEpisodes == 3)
        #expect(library.upNext.first?.showTitle == "Queue")

        // The accessibility actions and the Mac's ⌥⌘↑ and ⌥⌘↓.
        try await library.moveDown(c).get()
        #expect(titles() == ["A", "C", "B"])
        try await library.moveDown(c).get()
        #expect(titles() == ["A", "B", "C"])
        try await library.moveDown(c).get()
        #expect(titles() == ["A", "B", "C"])
        try await library.moveUp(b).get()
        #expect(titles() == ["B", "A", "C"])
        try await library.moveUp(b).get()
        #expect(titles() == ["B", "A", "C"])

        // A drag, as the list reports it.
        try await library.move(fromOffsets: [0], toOffset: 3).get()
        #expect(titles() == ["A", "C", "B"])
        try await library.move(fromOffsets: [2], toOffset: 0).get()
        #expect(titles() == ["B", "A", "C"])
        try await library.move(fromOffsets: [1], toOffset: 1).get()
        #expect(titles() == ["B", "A", "C"])

        try await library.removeFromUpNext(a).get()
        #expect(titles() == ["B", "C"])
        #expect(library.episodes[show]?.first { $0.episodeID == a }?.inUpNext == false)
        #expect(await library.moveUp(a).failure == .notFound)

        try await library.remove(show).get()
        #expect(library.upNext.isEmpty)
    }

    @Test func playedActionsReload() async throws {
        let library = model()
        let (show, ids) = try await queueable(library)
        try await library.addToEnd(ids[0]).get()
        try await library.addToEnd(ids[1]).get()

        try await library.markPlayed(ids[0]).get()
        #expect(library.upNext.map(\.title) == ["B"])
        #expect(library.episodes[show]?.first?.status == .played)
        #expect(library.shows.first?.playedEpisodes == 1)

        try await library.markUnplayed(ids[0]).get()
        #expect(library.episodes[show]?.first?.status == .unplayed)
        #expect(library.shows.first?.playedEpisodes == 0)
        // Marking unplayed doesn't queue it again.
        #expect(library.upNext.map(\.title) == ["B"])
    }

    @Test func searchMakesNoRequests() async throws {
        let server = FeedServer()
        let library = model(server)
        _ = try await queueable(library)
        let revision = library.revision

        // The show is titled "Queue": only the search text is in capitals.
        let term = "QUEUE"
        let found = try await library.search(term).get()
        #expect(found.shows.map(\.title) == ["Queue"])
        #expect(found.episodes.isEmpty)
        let episodes = try await library.search("b").get()
        #expect(episodes.episodes.map(\.title) == ["B"])
        #expect(episodes.totalEpisodes == 1)
        #expect(try await library.search("   ").get().shows.isEmpty)

        #expect(server.requests.isEmpty)
        // Searching changes nothing, and the model keeps no search text.
        #expect(library.revision == revision)
        let kept = String(describing: Mirror(reflecting: library).children.map(\.value))
        #expect(!kept.contains(term))
    }

    @Test func positionIsWritten() {
        func episode(_ status: EpisodeStatus, position: UInt64, left: UInt64?) -> EpisodeItem {
            EpisodeItem(id: Data(count: 16), show: Data(count: 16), showTitle: "S", title: "E",
                        publishedUtcSecs: nil, durationSecs: nil, status: status,
                        positionMs: position, timeLeftMs: left, inUpNext: false, inFeed: true)
        }
        let minutes30: UInt64 = 1_800_000
        let at30 = LibraryMessages.duration(milliseconds: minutes30)
        #expect(LibraryMessages.position(of: episode(.inProgress, position: minutes30,
                                                     left: minutes30))
            == "At \(at30) · \(at30) left")
        // Unknown duration, or nothing left: no time left.
        #expect(LibraryMessages.position(of: episode(.inProgress, position: minutes30, left: nil))
            == "At \(at30)")
        #expect(LibraryMessages.position(of: episode(.inProgress, position: minutes30, left: 0))
            == "At \(at30)")
        #expect(LibraryMessages.position(of: episode(.unplayed, position: 0, left: 60_000)) == nil)
        #expect(LibraryMessages.position(of: episode(.played, position: minutes30, left: 0)) == nil)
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

/// Stands in for `LibraryVault`: hands over a real encrypted library with the
/// given notices.
private final class StubOpening: LibraryOpening, @unchecked Sendable {
    let root = TemporaryRoot()
    let notices: [StartupNotice]
    private(set) var dismissed = 0

    init(notices: [StartupNotice]) {
        self.notices = notices
    }

    func open() async -> VaultOutcome {
        try? FileManager.default.createDirectory(at: root.url, withIntermediateDirectories: true)
        guard let library = try? Library.create(folder: root.url.path,
                                                key: Data(repeating: 9, count: 32))
        else { return .failed(StartupFailure(phase: .creationFailed, category: .failed)) }
        return .opened(library, notices)
    }

    func dismissStartedAgain() async -> Bool {
        dismissed += 1
        return true
    }
}

@MainActor
@Suite struct LibraryModelStartupTests {
    @Test func repairNoticeIsShown() async throws {
        let model = LibraryModel(opening: { FeedServer() })
        #expect(model.startup.phase == .opening)
        let opening = StubOpening(notices: [.journalRepaired, .keyCheckRepaired, .startedAgain])
        await model.open(with: opening)
        #expect(model.startup.phase == .open)
        #expect(model.startup.notices == [.journalRepaired, .keyCheckRepaired, .startedAgain])
        #expect(model.failure == nil)

        // Each shows once: dismissed, it is gone.
        await model.dismiss(.journalRepaired)
        await model.dismiss(.journalRepaired)
        #expect(model.startup.notices == [.keyCheckRepaired, .startedAgain])
        #expect(opening.dismissed == 0)
        await model.dismiss(.startedAgain)
        #expect(opening.dismissed == 1)
        await model.dismiss(.keyCheckRepaired)
        #expect(model.startup.notices.isEmpty)

        // The library works.
        _ = try await model.add(address: "https://example.com/feed.xml",
                                feed: try fixture("rss_mixed.xml")).get()
        #expect(model.shows.map(\.title) == ["Mixed Example Show"])
    }

    @Test func aFailureNeverShowsAnEmptyLibrary() async {
        final class Failing: LibraryOpening, @unchecked Sendable {
            var attempts = 0
            let category: Refusal
            init(_ category: Refusal) { self.category = category }
            func open() async -> VaultOutcome {
                attempts += 1
                return .failed(StartupFailure(phase: .refused, category: category))
            }
            func dismissStartedAgain() async -> Bool { false }
        }
        let model = LibraryModel(opening: { FeedServer() })
        let missing = Failing(.keyMissing)
        await model.open(with: missing)
        #expect(model.startup.phase == .failed(StartupFailure(phase: .refused,
                                                              category: .keyMissing)))
        #expect(await model.add(address: "https://example.com/feed.xml", feed: Data()).failure
            == .unavailable)
        // KeyMissing offers no Try again.
        await model.tryAgain()
        #expect(missing.attempts == 1)

        let busy = Failing(.busy)
        await model.open(with: busy)
        await model.tryAgain()
        #expect(busy.attempts == 2)
    }
}
