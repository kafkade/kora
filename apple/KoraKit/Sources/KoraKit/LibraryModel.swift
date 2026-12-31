import Foundation
import Observation
#if os(iOS)
import UIKit
#endif

/// Where opening the library has got to (spec 006 data-model.md `StartupState`).
public struct StartupState: Equatable, Sendable {
    public enum Phase: Equatable, Sendable {
        case opening
        /// The key can't be read until the device is unlocked (row A9).
        case waitingForUnlock
        /// No library: only Try again, where offered, or closing kora (D3 A).
        case failed(StartupFailure)
        case open
    }

    public var phase: Phase
    /// The notices to show, once each.
    public var notices: [StartupNotice]
}

/// What the library screens observe (contracts/library-boundary.md `KoraKit`).
/// It holds copies of what the shared core returned and reloads them after
/// each change. A library in memory is forgotten when kora closes, as the
/// notice says (spec 004 FR-008); one `LibraryVault` opened is kept encrypted
/// on the device (spec 006).
@MainActor
@Observable
public final class LibraryModel {
    /// A refresh of several shows: "[done] of [total]".
    public struct Progress: Equatable, Sendable {
        public let done: Int
        public let total: Int
    }

    /// Every show, by title.
    public private(set) var shows: [ShowItem] = []
    /// Episodes of the shows that have been opened, newest first.
    public private(set) var episodes: [ShowID: [EpisodeItem]] = [:]
    /// Set once the library can't be used; every screen shows its message.
    public private(set) var failure: LibraryFailure?
    /// Shows whose refresh is running.
    public var refreshing: Set<ShowID> { Set(refreshCounts.keys) }
    /// How many refreshes started here are waiting on each show. Only a
    /// refresh's own outcome clears it, so a show stays "Refreshing…" while
    /// any request for it is still running.
    private var refreshCounts: [ShowID: Int] = [:]
    /// The running refresh of several shows, if any.
    public private(set) var progress: Progress?
    /// Shows that failed in the last refresh of several shows.
    public private(set) var failedShows: [ShowID] = []
    /// Opening the library, and the notices to show once it is open.
    public private(set) var startup = StartupState(phase: .open, notices: [])

    @ObservationIgnored private var service: LibraryService?
    @ObservationIgnored private var coordinator: RefreshCoordinator?
    @ObservationIgnored private let makeTransport: @MainActor () -> any FeedTransport
    @ObservationIgnored private let adjustEpisodes: @MainActor ([EpisodeItem]) -> [EpisodeItem]
    @ObservationIgnored private var tasks: [UUID: Task<Void, Never>] = [:]
    @ObservationIgnored private var vault: (any LibraryOpening)?
    @ObservationIgnored private var unlockWatch: Task<Void, Never>?

    /// `makeTransport` is called on the first refresh, never at launch (FR-033).
    init(service: LibraryService?,
         makeTransport: @escaping @MainActor () -> any FeedTransport,
         adjustEpisodes: @escaping @MainActor ([EpisodeItem]) -> [EpisodeItem] = { $0 }) {
        self.service = service
        self.makeTransport = makeTransport
        self.adjustEpisodes = adjustEpisodes
        coordinator = service.map { RefreshCoordinator(service: $0, makeTransport: makeTransport) }
        if service == nil { failure = .unavailable }
    }

    /// A model whose library `open(with:)` will open (spec 006).
    init(opening makeTransport: @escaping @MainActor () -> any FeedTransport,
         adjustEpisodes: @escaping @MainActor ([EpisodeItem]) -> [EpisodeItem] = { $0 }) {
        service = nil
        coordinator = nil
        self.makeTransport = makeTransport
        self.adjustEpisodes = adjustEpisodes
        startup = StartupState(phase: .opening, notices: [])
    }

    /// A new, empty library in memory.
    public convenience init(makeTransport: @escaping @MainActor () -> any FeedTransport) {
        self.init(service: try? LibraryService(), makeTransport: makeTransport)
    }

    /// Opens the library through `vault`, at launch and on Try again. Every
    /// attempt starts again from the lock and the facts; a failure never leads
    /// to an empty library (spec 006 contracts/launch.md).
    public func open(with vault: any LibraryOpening) async {
        self.vault = vault
        unlockWatch?.cancel()
        unlockWatch = nil
        startup.phase = .opening
        switch await vault.open() {
        case let .opened(library, notices):
            let service = LibraryService(library: library)
            self.service = service
            coordinator = RefreshCoordinator(service: service, makeTransport: makeTransport)
            failure = nil
            startup = StartupState(phase: .open, notices: notices)
            await reload()
        case .waitingForUnlock:
            startup.phase = .waitingForUnlock
            watchForUnlock()
        case let .failed(failure):
            startup.phase = .failed(failure)
        }
    }

    /// Try again, from a failure that offers it or while waiting for unlock.
    public func tryAgain() async {
        guard let vault else { return }
        switch startup.phase {
        case .waitingForUnlock: break
        case let .failed(failure) where LibraryMessages.offersTryAgain(failure): break
        default: return
        }
        await open(with: vault)
    }

    /// The listener dismissed a notice. Dismissing that kora started again
    /// removes it from the pointer, so it isn't shown again.
    public func dismiss(_ notice: StartupNotice) async {
        guard startup.notices.contains(notice) else { return }
        startup.notices.removeAll { $0 == notice }
        if notice == .startedAgain, let vault {
            await vault.dismissStartedAgain()
        }
    }

    /// Decides again when the system says protected data is available (row A9).
    private func watchForUnlock() {
        #if os(iOS)
        unlockWatch = Task { [weak self] in
            let available = NotificationCenter.default.notifications(
                named: UIApplication.protectedDataDidBecomeAvailableNotification)
            for await _ in available {
                guard let self, !Task.isCancelled else { return }
                if self.startup.phase == .waitingForUnlock { await self.tryAgain() }
                return
            }
        }
        #endif
    }

    public func show(_ id: ShowID) -> ShowItem? {
        shows.first { $0.showID == id }
    }

    /// The shows that failed in the last refresh of several, with their reasons.
    public var failedShowItems: [ShowItem] {
        failedShows.compactMap { id in
            show(id).flatMap { item in
                if case .failed = item.lastRefresh { item } else { nil }
            }
        }
    }

    public var isRefreshingAll: Bool { progress != nil }

    public func reload() async {
        guard let service else { return }
        guard let shows = check(await service.shows()) else { return }
        self.shows = shows
        let present = Set(shows.map(\.showID))
        episodes = episodes.filter { present.contains($0.key) }
        for show in episodes.keys {
            await loadEpisodes(of: show)
        }
    }

    public func loadEpisodes(of show: ShowID) async {
        guard let service else { return }
        switch await service.episodes(of: show) {
        case let .success(items):
            episodes[show] = adjustEpisodes(items)
        case .failure(.notFound):
            episodes[show] = nil
        case let .failure(failure):
            _ = check(Result<Void, LibraryFailure>.failure(failure))
        }
    }

    /// The show that has or had an equivalent address, if any.
    public func find(address: String) async -> ShowID? {
        guard let service, case let .success(show) = await service.find(address: address) else {
            return nil
        }
        return show
    }

    /// Adds a show from the bytes its preview retrieved; nothing is retrieved
    /// again (FR-001).
    public func add(address: String, feed: Data) async -> Result<ShowID, LibraryFailure> {
        guard let service else { return .failure(.unavailable) }
        let result = await service.add(address: address, feed: feed)
        _ = check(result)
        await reload()
        return result.map(\.show)
    }

    /// Removes a show with everything belonging to it (D5).
    public func remove(_ show: ShowID) async -> Result<Void, LibraryFailure> {
        guard let service else { return .failure(.unavailable) }
        let result = await service.remove(show)
        _ = check(result)
        episodes[show] = nil
        failedShows.removeAll { $0 == show }
        await reload()
        return result
    }

    /// What importing an OPML file would do. Changes nothing and makes no
    /// request (spec 004 FR-019).
    public func importSummary(_ data: Data) async -> Result<ImportSummary, LibraryFailure> {
        guard let service else { return .failure(.unavailable) }
        return await service.readImport(data)
    }

    /// Adds the new shows in an OPML file, then reads their feeds, four at a
    /// time, as one stoppable refresh (D8 A). Returns how many were added.
    public func importShows(_ data: Data) async -> Result<Int, LibraryFailure> {
        guard let service else { return .failure(.unavailable) }
        let result = await service.importShows(data)
        _ = check(result)
        await reload()
        if case let .success(added) = result, !added.isEmpty, !isRefreshingAll {
            start(added, counted: true)
        }
        return result.map(\.count)
    }

    /// Titles of the shows an export would leave out unless the listener
    /// includes them.
    public func privateExportTitles() async -> Result<[String], LibraryFailure> {
        guard let service else { return .failure(.unavailable) }
        return await service.privateExportTitles()
    }

    /// The library as OPML text, with private shows only when chosen.
    public func exportSubscriptions(includePrivate: Bool) async -> Result<String, LibraryFailure> {
        guard let service else { return .failure(.unavailable) }
        return await service.exportSubscriptions(includePrivate: includePrivate)
    }

    /// Refreshes one show, unless it is already refreshing.
    public func refresh(_ show: ShowID) {
        start([show], counted: false)
    }

    /// Refreshes every show, at most four feeds at once.
    public func refreshAll() {
        guard !isRefreshingAll else { return }
        start(shows.map(\.showID), counted: true)
    }

    /// Refreshes the shows that failed last time.
    public func retryFailed() {
        guard !isRefreshingAll else { return }
        start(failedShowItems.map(\.showID), counted: true)
    }

    /// Stops every refresh. Shows not yet refreshed stay as they were.
    public func stopRefreshing() {
        for task in tasks.values { task.cancel() }
    }

    private func start(_ shows: [ShowID], counted: Bool) {
        guard let coordinator, !shows.isEmpty else { return }
        let id = UUID()
        for show in shows { refreshCounts[show, default: 0] += 1 }
        if counted {
            progress = Progress(done: 0, total: shows.count)
            failedShows = []
        }
        tasks[id] = Task {
            let outcomes = await coordinator.refresh(shows) { show, _ in
                self.finishedRefreshing(show)
                if counted, let progress = self.progress {
                    self.progress = Progress(done: progress.done + 1, total: progress.total)
                }
                Task { await self.reloadAfterRefresh(of: show) }
            }
            if counted {
                failedShows = shows.filter { outcomes[$0] == .failed }
                progress = nil
            }
            await reload()
            tasks[id] = nil
        }
    }

    private func finishedRefreshing(_ show: ShowID) {
        let remaining = (refreshCounts[show] ?? 1) - 1
        refreshCounts[show] = remaining > 0 ? remaining : nil
    }

    private func reloadAfterRefresh(of show: ShowID) async {
        guard let service, let shows = check(await service.shows()) else { return }
        self.shows = shows
        if episodes[show] != nil { await loadEpisodes(of: show) }
    }

    /// Records a failure that makes the library unusable.
    private func check<T>(_ result: Result<T, LibraryFailure>) -> T? {
        switch result {
        case let .success(value):
            return value
        case .failure(.unavailable):
            failure = .unavailable
            return nil
        case .failure:
            return nil
        }
    }

    /// Waits for every refresh to finish, as pull to refresh does.
    public func waitForRefreshes() async {
        while let task = tasks.values.first {
            await task.value
        }
    }

    func settle() async { await waitForRefreshes() }
}
