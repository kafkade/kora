import Foundation
import Testing
@testable import KoraKit

/// FR-004 (spec 002) and FR-033 (spec 004): creating the app's model and its
/// empty library makes no network request. The only networking is the
/// preview and refresh transport, created on first use (research R12).
@MainActor
@Test func launchMakesNoRequests() async {
    let factory = RecordingFactory()
    let model = AppModel(makeTransport: factory.make)
    await model.library.reload()
    #expect(model.library.shows.isEmpty)
    #expect(model.library.failure == nil)
    #expect(model.library.progress == nil)
    #expect(factory.count == 0)
}

@MainActor
final class RecordingFactory {
    private(set) var count = 0

    func make() -> any FeedTransport {
        count += 1
        return UnusedTransport()
    }
}

struct UnusedTransport: FeedTransport {
    func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure> {
        Issue.record("the transport must not be used")
        return .failure(.internalFault)
    }
}
