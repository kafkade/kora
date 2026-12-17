import Foundation
import Testing
@testable import KoraKit

/// contracts/feed-preview.md, with a stub transport (research R11). Every test
/// uses its own URLs, because suites share the stub and run in parallel.
@Suite struct FeedPreviewServiceTests {
    private func service(maxBytes: Int = FeedPreviewService.defaultMaxBytes) -> FeedPreviewService {
        FeedPreviewService(configuration: StubURLProtocol.configuration(), maxBytes: maxBytes)
    }

    private func request(_ address: String) throws -> FeedRequest {
        try KoraBoundary.prepare(address: address).get()
    }

    @Test(arguments: ["rss_mixed.xml", "atom_chapters.xml", "chapters_edge.xml",
                      "chapters_unordered.xml"])
    func previewShowsFixtureEpisodes(_ file: String) async throws {
        let body = try fixture(file)
        StubURLProtocol.serve("https://example.com/\(file)", .init(body: body))
        let data = try await service().fetch(try request("https://example.com/\(file)")).get()
        #expect(data == body)
        let expected = try KoraBoundary.readPreview(body).get()
        #expect(try KoraBoundary.readPreview(data).get() == expected)
    }

    @Test func sizeLimit() async throws {
        #expect(FeedPreviewService.defaultMaxBytes == 26_214_400)
        StubURLProtocol.serve("https://example.com/declared", .init(
            headers: ["Content-Length": "2048"], body: Data(count: 2048)))
        StubURLProtocol.serve("https://example.com/streamed", .init(body: Data(count: 2048)))
        StubURLProtocol.serve("https://example.com/fits", .init(body: Data(count: 1024)))
        let limited = service(maxBytes: 1024)
        #expect(await limited.fetch(try request("https://example.com/declared")).failure == .tooLarge)
        #expect(await limited.fetch(try request("https://example.com/streamed")).failure == .tooLarge)
        #expect(try await limited.fetch(try request("https://example.com/fits")).get().count == 1024)
    }

    @Test func timeouts() async throws {
        StubURLProtocol.serve("https://example.com/slow", .init(error: .timedOut))
        #expect(await service().fetch(try request("https://example.com/slow")).failure == .timedOut)
    }

    @Test func redirectLimitAndScheme() async throws {
        for hop in 0..<6 {
            StubURLProtocol.serve("https://example.com/hop\(hop)", .init(
                status: 301, headers: ["Location": "https://example.com/hop\(hop + 1)"]))
        }
        StubURLProtocol.serve("https://example.com/hop6", .init(body: try fixture("rss_mixed.xml")))
        StubURLProtocol.serve("https://example.com/hop1-ok", .init(
            status: 302, headers: ["Location": "/hop6"]))
        StubURLProtocol.serve("https://example.com/insecure", .init(
            status: 301, headers: ["Location": "http://example.com/feed"]))
        let client = service()
        // Six redirects is one too many; five (hop1 → hop6) is allowed.
        #expect(await client.fetch(try request("https://example.com/hop0")).failure
            == .cannotReachServer)
        #expect(try await client.fetch(try request("https://example.com/hop1")).get().isEmpty == false)
        #expect(try await client.fetch(try request("https://example.com/hop1-ok")).get().isEmpty == false)
        #expect(await client.fetch(try request("https://example.com/insecure")).failure
            == .cannotReachServer)
        #expect(!StubURLProtocol.requests.contains { $0.url?.scheme == "http" })
    }

    @Test func eachFailureHasItsOwnMessage() async throws {
        let cases: [(StubURLProtocol.Response, PreviewFailure)] = [
            (.init(error: .notConnectedToInternet), .offline),
            (.init(error: .networkConnectionLost), .offline),
            (.init(error: .timedOut), .timedOut),
            (.init(error: .cannotFindHost), .cannotReachServer),
            (.init(error: .secureConnectionFailed), .cannotReachServer),
            (.init(status: 404), .serverError(404)),
            (.init(status: 500), .serverError(500)),
        ]
        for (index, (response, expected)) in cases.enumerated() {
            StubURLProtocol.serve("https://example.com/case\(index)", response)
            let result = await service().fetch(try request("https://example.com/case\(index)"))
            #expect(result.failure == expected)
        }
        // Every distinct failure, including the reading ones, has its own message.
        let failures = Set(cases.map(\.1) + [.tooLarge, .notAFeed, .malformed, .internalFault])
        #expect(Set(failures.map(\.message)).count == failures.count)
    }

    @Test func sessionIsEphemeral() {
        let configuration = service().configuration
        #expect(configuration.urlCache == nil)
        #expect(configuration.httpCookieStorage == nil)
        #expect(configuration.urlCredentialStorage == nil)
        #expect(configuration.requestCachePolicy == .reloadIgnoringLocalCacheData)
        #expect(configuration.waitsForConnectivity == false)
        #expect(configuration.timeoutIntervalForRequest == 30)
        #expect(configuration.timeoutIntervalForResource == 60)
    }

    @Test func failureMessagesNeverContainAddress() async throws {
        let address = "https://private.example.com/feed?token=abc123def456ghi789"
        StubURLProtocol.serve(address, .init(status: 403))
        let failure = try #require(await service().fetch(try request(address)).failure)
        for rendered in [failure.message, "\(failure)", String(reflecting: failure)] {
            #expect(!rendered.contains("example"))
            #expect(!rendered.contains("abc123"))
        }
    }

    @Test func noKoraUserAgent() async throws {
        StubURLProtocol.serve("https://example.com/ua", .init(body: try fixture("rss_mixed.xml")))
        _ = await service().fetch(try request("https://example.com/ua"))
        let sent = try #require(StubURLProtocol.requests.last {
            $0.url?.absoluteString == "https://example.com/ua"
        })
        #expect(sent.value(forHTTPHeaderField: "User-Agent") == nil)
        #expect(sent.httpShouldHandleCookies == false)
    }
}
