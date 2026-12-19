import Foundation
import Testing
@testable import KoraKit

/// data-model.md `PreviewState`.
@MainActor
@Suite struct PreviewModelTests {
    @Test func invalidAddressMakesNoRequest() {
        let transport = CountingTransport(result: .success(Data()))
        let model = PreviewModel(transport: transport)
        model.submit(address: "not a url")
        #expect(model.state == .failed(.invalidAddress(.malformed)))
        #expect(transport.calls == 0)
    }

    @Test func loadsThenShowsPreview() async throws {
        let body = try fixture("rss_mixed.xml")
        let model = PreviewModel(transport: CountingTransport(result: .success(body)))
        model.submit(address: "https://example.com/feed")
        #expect(model.state == .loading)
        await model.settle()
        #expect(model.state == .loaded(try KoraBoundary.readPreview(body).get()))
    }

    @Test func transportFailureIsShown() async {
        let model = PreviewModel(transport: CountingTransport(result: .failure(.offline)))
        model.submit(address: "https://example.com/feed")
        await model.settle()
        #expect(model.state == .failed(.offline))
    }

    @Test func resubmitCancelsPrevious() async throws {
        let first = try fixture("rss_mixed.xml")
        let second = try fixture("chapters_edge.xml")
        let model = PreviewModel(transport: RoutedTransport(slow: first, fast: second))
        model.submit(address: "https://example.com/slow")
        model.submit(address: "https://example.com/fast")
        await model.settle()
        #expect(model.state == .loaded(try KoraBoundary.readPreview(second).get()))
        try await Task.sleep(for: .milliseconds(300))
        #expect(model.state == .loaded(try KoraBoundary.readPreview(second).get()))
    }

    @Test func leavingCancelsWithoutFailure() async throws {
        let model = PreviewModel(transport: RoutedTransport(slow: Data(), fast: Data()))
        model.submit(address: "https://example.com/slow")
        model.cancel()
        #expect(model.state == .idle)
        try await Task.sleep(for: .milliseconds(300))
        #expect(model.state == .idle)
    }

    @Test func nothingPersists() async throws {
        let body = try fixture("rss_mixed.xml")
        StubURLProtocol.serve("https://example.com/persist", .init(body: body))
        let start = Date()
        let model = PreviewModel(transport: FeedPreviewService(
            configuration: StubURLProtocol.configuration()))
        model.submit(address: "https://example.com/persist")
        await model.settle()
        guard case .loaded = model.state else {
            Issue.record("the preview did not load: \(model.state)")
            return
        }
        // FR-022 is about kora's data, so look for the previewed show and its
        // address in every defaults domain, rather than comparing keys: system
        // frameworks add their own keys at any time (CI run 50528741641:
        // AuthKit wrote AKLastLocale to the global domain mid-test).
        for (key, value) in UserDefaults.standard.dictionaryRepresentation() {
            #expect(!mentionsPreview(value), "defaults key \(key) holds preview data")
        }
        #if os(iOS)
        // The simulator's app container is private to this test run.
        let title = Data("Mixed Example Show".utf8)
        let manager = FileManager.default
        for directory in [manager.urls(for: .cachesDirectory, in: .userDomainMask)[0],
                          manager.urls(for: .documentDirectory, in: .userDomainMask)[0],
                          manager.temporaryDirectory] {
            let files = manager.enumerator(at: directory,
                                           includingPropertiesForKeys: [.contentModificationDateKey])
            while let url = files?.nextObject() as? URL {
                let modified = try? url.resourceValues(forKeys: [.contentModificationDateKey])
                    .contentModificationDate
                guard let modified, modified >= start,
                      let contents = try? Data(contentsOf: url) else { continue }
                #expect(contents.range(of: title) == nil, "\(url.lastPathComponent)")
            }
        }
        #endif
    }
}

@MainActor
final class CountingTransport: FeedTransport {
    nonisolated let result: Result<Data, PreviewFailure>
    private(set) var calls = 0

    init(result: Result<Data, PreviewFailure>) { self.result = result }

    nonisolated func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure> {
        await MainActor.run { calls += 1 }
        return result
    }
}

/// `/slow` waits two seconds (or until cancelled); anything else answers at once.
struct RoutedTransport: FeedTransport {
    let slow: Data
    let fast: Data

    func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure> {
        if request.url.path == "/slow" {
            try? await Task.sleep(for: .seconds(2))
            return .success(slow)
        }
        return .success(fast)
    }
}

/// Whether a stored value contains the previewed show's title or address.
private func mentionsPreview(_ value: Any) -> Bool {
    let needles = ["Mixed Example Show", "example.com/persist"]
    switch value {
    case let text as String:
        return needles.contains { text.contains($0) }
    case let data as Data:
        return needles.contains { data.range(of: Data($0.utf8)) != nil }
    case let array as [Any]:
        return array.contains(where: mentionsPreview)
    case let dictionary as [String: Any]:
        return dictionary.keys.contains(where: mentionsPreview)
            || dictionary.values.contains(where: mentionsPreview)
    default:
        return false
    }
}
