import Foundation

/// Retrieves a feed's bytes for a preview. The app's only network access;
/// created on first use, never at launch (FR-004).
public protocol FeedTransport: Sendable {
    func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure>
}
