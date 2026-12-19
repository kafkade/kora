import Foundation
import Observation

/// The show preview screen's state (data-model.md `PreviewState`). Lives in
/// memory only: nothing is stored (FR-022).
@MainActor
@Observable
public final class PreviewModel {
    public enum State: Equatable, Sendable {
        case idle
        case checking
        case loading
        case loaded(FeedPreview)
        case failed(PreviewFailure)
    }

    public private(set) var state: State = .idle
    @ObservationIgnored private let transport: any FeedTransport
    @ObservationIgnored private var task: Task<Void, Never>?

    public init(transport: any FeedTransport) {
        self.transport = transport
    }

    /// Checks the address with the shared core, then retrieves and reads the
    /// feed. An invalid address never reaches the network (FR-019); a new
    /// submission cancels the one in flight.
    public func submit(address: String) {
        task?.cancel()
        task = nil
        state = .checking
        let request: FeedRequest
        switch KoraBoundary.prepare(address: address) {
        case let .failure(failure):
            state = .failed(failure)
            return
        case let .success(checked):
            request = checked
        }
        state = .loading
        task = Task { [transport] in
            let fetched = await transport.fetch(request)
            guard !Task.isCancelled else { return }
            let result: Result<FeedPreview, PreviewFailure>
            switch fetched {
            case let .failure(failure):
                result = .failure(failure)
            case let .success(data):
                // Parse off the main actor; large feeds take a moment.
                result = await Task.detached { KoraBoundary.readPreview(data) }.value
            }
            guard !Task.isCancelled else { return }
            switch result {
            case let .success(preview): self.state = .loaded(preview)
            case let .failure(failure): self.state = .failed(failure)
            }
        }
    }

    /// Cancels a retrieval in flight without reporting a failure.
    public func cancel() {
        task?.cancel()
        task = nil
        if state == .loading || state == .checking {
            state = .idle
        }
    }

    /// Waits for the current retrieval to finish (tests).
    func settle() async {
        await task?.value
    }
}
