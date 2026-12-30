import Foundation
import Observation

/// The "Add a show" screen's state (data-model.md `PreviewState`; spec 004
/// Story 1). Lives in memory only: nothing is stored (FR-022). A successful
/// preview's bytes are kept so the show can be added without retrieving again.
@MainActor
@Observable
public final class PreviewModel {
    public enum State: Equatable, Sendable {
        case idle
        case checking
        case loading
        case loaded(FeedPreview)
        /// An equivalent current or earlier address is in the library already.
        case alreadyInLibrary(ShowID)
        case failed(PreviewFailure)
    }

    public private(set) var state: State = .idle
    @ObservationIgnored private let transport: any FeedTransport
    @ObservationIgnored private let library: LibraryModel?
    @ObservationIgnored private var task: Task<Void, Never>?
    /// The entered address and the bytes of the loaded preview.
    @ObservationIgnored private var loaded: (address: String, feed: Data)?

    public init(transport: any FeedTransport, library: LibraryModel? = nil) {
        self.transport = transport
        self.library = library
    }

    /// Checks the address with the shared core, then retrieves and reads the
    /// feed. An invalid address never reaches the network (FR-019); a new
    /// submission cancels the one in flight.
    public func submit(address: String) {
        task?.cancel()
        task = nil
        loaded = nil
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
        task = Task { [transport, library] in
            // An address already in the library isn't retrieved (FR-002).
            if let library, let show = await library.find(address: address) {
                guard !Task.isCancelled else { return }
                self.state = .alreadyInLibrary(show)
                return
            }
            let fetched = await transport.fetch(request)
            guard !Task.isCancelled else { return }
            let result: Result<FeedPreview, PreviewFailure>
            switch fetched {
            case .failure(.cannotReachServer) where request.wasInsecure:
                result = .failure(.insecureServer)
            case let .failure(failure):
                result = .failure(failure)
            case let .success(data):
                // Parse off the main actor; large feeds take a moment.
                result = await Task.detached { KoraBoundary.readPreview(data) }.value
            }
            guard !Task.isCancelled else { return }
            switch result {
            case let .success(preview):
                if case let .success(data) = fetched { self.loaded = (address, data) }
                self.state = .loaded(preview)
            case let .failure(failure):
                self.state = .failed(failure)
            }
        }
    }

    /// Adds the loaded preview's show to the library from the bytes already
    /// retrieved (FR-001). The show's ID, also when it was there already.
    public func add() async -> Result<ShowID, LibraryFailure> {
        guard let library, let loaded else { return .failure(.notFound) }
        return await library.add(address: loaded.address, feed: loaded.feed)
    }

    /// Cancels a retrieval in flight without reporting a failure.
    public func cancel() {
        task?.cancel()
        task = nil
        if state == .loading || state == .checking {
            loaded = nil
            state = .idle
        }
    }

    /// Waits for the current retrieval to finish (tests).
    func settle() async {
        await task?.value
    }
}
