import Foundation
import Testing
@testable import KoraKit

/// FR-004: creating the app's model makes no network request. The only
/// networking is the preview transport, created on first use (research R12).
@MainActor
@Test func launchMakesNoRequests() {
    let factory = RecordingFactory()
    let model = AppModel(makeTransport: factory.make)
    #expect(factory.count == 0)
    _ = model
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
