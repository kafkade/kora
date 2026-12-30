import Foundation

/// Refreshes shows when the listener asks (D6; contracts/library-boundary.md
/// `KoraKit`). It retrieves at most four feeds at once and each show only once
/// at a time, can be stopped, and continues past failures. Feeds come through
/// the preview's transport: `https` only, with its size, time and redirect
/// limits (FR-017). Addresses are wrapped in a redacting `FeedRequest` as soon
/// as they leave the shared core, and are never logged.
@MainActor
final class RefreshCoordinator {
    static let maxConcurrent = 4

    /// How one show's refresh ended.
    enum Outcome: Equatable, Sendable {
        case succeeded
        case failed
        /// Already refreshing, removed meanwhile, or no longer at that address.
        case skipped
        case stopped
    }

    private let service: LibraryService
    private let makeTransport: @MainActor () -> any FeedTransport
    private var transport: (any FeedTransport)?
    /// Each show's running refresh. A later request for the same show waits
    /// for it and gets its outcome, rather than starting another.
    private var inFlight: [ShowID: Task<Outcome, Never>] = [:]
    /// The app-wide limit on retrievals at once, across every `refresh` call.
    private let slots = Slots(RefreshCoordinator.maxConcurrent)

    /// `makeTransport` is called on the first refresh, never before (FR-033).
    init(service: LibraryService, makeTransport: @escaping @MainActor () -> any FeedTransport) {
        self.service = service
        self.makeTransport = makeTransport
    }

    /// Whether a show's refresh is running.
    func isRefreshing(_ show: ShowID) -> Bool { inFlight[show] != nil }

    /// Refreshes `shows`, calling `finished` once for each, when its outcome is
    /// known. A show already refreshing joins that refresh and gets its
    /// outcome. At most four feeds are retrieved at once across the app.
    /// Cancelling the calling task stops it: retrievals in flight are dropped
    /// without recording anything, and shows not yet started are left alone.
    func refresh(_ shows: [ShowID],
                 finished: @escaping @MainActor (ShowID, Outcome) -> Void = { _, _ in })
        async -> [ShowID: Outcome]
    {
        await withTaskGroup(of: (ShowID, Outcome).self,
                            returning: [ShowID: Outcome].self) { group in
            var outcomes: [ShowID: Outcome] = [:]
            var pending = shows[...]
            var running = 0
            while true {
                while running < Self.maxConcurrent, !Task.isCancelled,
                      let show = pending.popFirst() {
                    group.addTask { await self.refreshOne(show) }
                    running += 1
                }
                guard let (show, outcome) = await group.next() else { break }
                running -= 1
                outcomes[show] = outcome
                finished(show, outcome)
            }
            for show in pending {
                outcomes[show] = .stopped
                finished(show, .stopped)
            }
            return outcomes
        }
    }

    private func refreshOne(_ show: ShowID) async -> (ShowID, Outcome) {
        if let running = inFlight[show] {
            return (show, await running.value)
        }
        guard !Task.isCancelled else { return (show, .stopped) }
        let task = Task { await self.refreshing(show) }
        inFlight[show] = task
        // The caller owns this refresh: stopping the caller stops it.
        let outcome = await withTaskCancellationHandler {
            await task.value
        } onCancel: {
            task.cancel()
        }
        inFlight[show] = nil
        return (show, outcome)
    }

    private func refreshing(_ show: ShowID) async -> Outcome {
        guard await slots.acquire() else { return .stopped }
        defer { slots.release() }
        guard !Task.isCancelled else { return .stopped }
        let transport = transport ?? makeTransport()
        self.transport = transport

        guard case var .success(ticket) = await service.beginRefresh(show) else { return .skipped }
        // Follow at most one announced move per refresh (FR-016).
        while true {
            guard let feed = ticket.feed else {
                _ = await service.failRefresh(ticket, .cannotReachServer)
                return ticket.isAnnounced ? .succeeded : .failed
            }
            let fetched = await transport.fetch(feed)
            guard !Task.isCancelled else { return .stopped }
            let data: Data
            switch fetched {
            case let .failure(failure):
                _ = await service.failRefresh(ticket, failure)
                // A failed move leaves the show at its address; the refresh
                // itself worked (research R7).
                return ticket.isAnnounced ? .succeeded : .failed
            case let .success(retrieved):
                data = retrieved
            }
            switch await service.completeRefresh(ticket, feed: data) {
            case let .success(.updated(_, followUp)):
                guard let followUp, !ticket.isAnnounced else { return .succeeded }
                ticket = followUp
            case .success(.failed):
                return ticket.isAnnounced ? .succeeded : .failed
            case .success(.discarded):
                return .skipped
            case .failure:
                return .failed
            }
        }
    }
}

/// A counting semaphore for the main actor: `acquire` waits, first come first
/// served, until a slot is free. A waiter that is cancelled leaves the queue
/// and gets `false`; every `true` must be matched by one `release`.
@MainActor
final class Slots {
    private var free: Int
    private var waiting: [(id: UUID, continuation: CheckedContinuation<Bool, Never>)] = []

    init(_ count: Int) { free = count }

    func acquire() async -> Bool {
        if Task.isCancelled { return false }
        if free > 0 {
            free -= 1
            return true
        }
        let id = UUID()
        return await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                waiting.append((id, continuation))
            }
        } onCancel: {
            Task { @MainActor in self.cancel(id) }
        }
    }

    func release() {
        if waiting.isEmpty {
            free += 1
        } else {
            // The slot passes straight to the next waiter.
            waiting.removeFirst().continuation.resume(returning: true)
        }
    }

    private func cancel(_ id: UUID) {
        guard let index = waiting.firstIndex(where: { $0.id == id }) else { return }
        waiting.remove(at: index).continuation.resume(returning: false)
    }
}
