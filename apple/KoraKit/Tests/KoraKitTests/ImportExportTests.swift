import Foundation
import Testing
@testable import KoraKit

/// spec 004 Story 3 in KoraKit: the summary first, then feeds read four at a
/// time; files checked by size before reading; nothing left in the temporary
/// folder.
@MainActor
@Suite struct ImportExportTests {
    /// An OPML file with `count` shows at https://example.com/<n>.xml, one
    /// entry without an address, and one repeated.
    private func opml(_ count: Int) -> Data {
        let outlines = (0..<count).map {
            "<outline text=\"Show \($0)\" type=\"rss\" xmlUrl=\"https://example.com/\($0).xml\"/>"
        }
        return Data("""
            <?xml version="1.0" encoding="UTF-8"?>
            <opml version="2.0"><body>
            \(outlines.joined(separator: "\n"))
            <outline text="No Address" type="rss"/>
            <outline text="Again" type="rss" xmlUrl="https://example.com/0.xml"/>
            </body></opml>
            """.utf8)
    }

    @Test func summaryMakesNoRequests() async throws {
        let server = FeedServer()
        let library = TestLibrary.model(makeTransport: { server })
        let summary = try await library.importSummary(opml(3)).get()
        #expect(summary.new.map(\.title) == ["Show 0", "Show 1", "Show 2"])
        #expect(summary.alreadyPresent.map(\.title) == ["Again"])
        #expect(summary.skipped.map(\.reason) == [.missingAddress])
        #expect(server.requests.isEmpty)
        #expect(library.shows.isEmpty)
    }

    @Test func importedShowsAreRead() async throws {
        let server = FeedServer(delay: .milliseconds(50))
        for n in 0..<6 {
            server.serve("https://example.com/\(n).xml", .success(rss("Show \(n)", episodes: ["One"])))
        }
        let library = TestLibrary.model(makeTransport: { server })
        #expect(try await library.importShows(opml(6)).get() == 6)
        await library.waitForRefreshes()
        #expect(server.requests.count == 6)
        #expect(server.mostAtOnce <= RefreshCoordinator.maxConcurrent)
        #expect(server.mostAtOnce > 1)
        #expect(library.shows.count == 6)
        #expect(library.shows.allSatisfy { $0.lastRefresh == .succeeded })
        // Importing the same file again adds nothing and reads nothing.
        #expect(try await library.importShows(opml(6)).get() == 0)
        await library.waitForRefreshes()
        #expect(server.requests.count == 6)
    }

    @Test func failedShowsStayWithTheirReason() async throws {
        let server = FeedServer()
        server.serve("https://example.com/0.xml", .failure(.offline))
        let library = TestLibrary.model(makeTransport: { server })
        _ = try await library.importShows(opml(1)).get()
        await library.waitForRefreshes()
        #expect(library.shows.count == 1)
        #expect(library.failedShowItems.map(\.title) == ["Show 0"])
    }

    @Test func exportLeavesPrivateShowsOutUnlessChosen() async throws {
        let library = TestLibrary.model(makeTransport: { FeedServer() })
        let file = Data("""
            <?xml version="1.0"?><opml version="2.0"><body>
            <outline text="Public" type="rss" xmlUrl="https://example.com/public.xml"/>
            <outline text="Private" type="rss" xmlUrl="https://example.com/feed?token=abc123def456ghi789"/>
            </body></opml>
            """.utf8)
        _ = try await library.importShows(file).get()
        await library.waitForRefreshes()
        #expect(try await library.privateExportTitles().get() == ["Private"])
        let left = try await library.exportSubscriptions(includePrivate: false).get()
        #expect(!left.contains("abc123def456ghi789"))
        #expect(left.contains("public.xml"))
        let all = try await library.exportSubscriptions(includePrivate: true).get()
        #expect(all.contains("abc123def456ghi789"))
    }

    @Test func oversizedFileIsRefusedBeforeReading() throws {
        let root = TemporaryRoot()
        try FileManager.default.createDirectory(at: root.url, withIntermediateDirectories: true)
        let large = root.url.appendingPathComponent("large.opml")
        FileManager.default.createFile(atPath: large.path, contents: nil)
        let handle = try FileHandle(forWritingTo: large)
        try handle.truncate(atOffset: UInt64(SubscriptionFiles.maximumBytes + 1))
        try handle.close()
        // Unreadable, so any attempt to read it would fail differently.
        try FileManager.default.setAttributes([.posixPermissions: 0], ofItemAtPath: large.path)
        #expect(SubscriptionFiles.read(large) == .failure(.opml(.tooLarge)))

        let small = root.url.appendingPathComponent("small.opml")
        try opml(1).write(to: small)
        #expect(SubscriptionFiles.read(small) == .success(opml(1)))
        try FileManager.default.setAttributes([.posixPermissions: 0], ofItemAtPath: small.path)
        #expect(SubscriptionFiles.read(small) == .failure(.fileUnreadable))
        for file in [large, small] {
            try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file.path)
        }
    }

    @Test func temporaryFilesAreRemoved() throws {
        let root = TemporaryRoot()
        let nested = root.url.appendingPathComponent("folder", isDirectory: true)
        try FileManager.default.createDirectory(at: nested, withIntermediateDirectories: true)
        try opml(1).write(to: root.url.appendingPathComponent(SubscriptionFiles.exportName))
        try opml(1).write(to: nested.appendingPathComponent("copy.opml"))
        TemporaryFiles.empty(root.url)
        #expect(FileManager.default.fileExists(atPath: root.url.path))
        #expect(try FileManager.default.contentsOfDirectory(atPath: root.url.path).isEmpty)
    }
}
