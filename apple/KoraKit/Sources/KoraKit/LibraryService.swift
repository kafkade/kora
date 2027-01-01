import Foundation

/// The only owner of the shared core's `Library` (contracts/library-boundary.md).
/// An actor, so calls run one at a time, in order, off the main thread. Every
/// call returns a typed failure with a fixed message; nothing here can trap.
public actor LibraryService {
    private let library: Library

    /// A library `LibraryVault` opened (spec 006).
    public init(library: Library) {
        self.library = library
    }

    /// The show that has or had an address equivalent to `address`.
    public func find(address: String) -> Result<ShowID?, LibraryFailure> {
        call { try library.findShow(address: address).map(ShowID.init) }
    }

    /// Adds a show from the bytes its preview retrieved, without retrieving
    /// again. `alreadyPresent` means an equivalent address was in the library.
    public func add(address: String, feed: Data)
        -> Result<(show: ShowID, alreadyPresent: Bool), LibraryFailure>
    {
        call {
            let added = try library.addShow(address: address, bytes: feed)
            return (ShowID(added.show), added.alreadyPresent)
        }
    }

    public func remove(_ show: ShowID) -> Result<Void, LibraryFailure> {
        call { try library.removeShow(show: show.bytes) }
    }

    public func shows() -> Result<[ShowItem], LibraryFailure> {
        call { try library.shows() }
    }

    public func episodes(of show: ShowID) -> Result<[EpisodeItem], LibraryFailure> {
        call { try library.episodes(show: show.bytes) }
    }

    /// What importing an OPML file would do; changes nothing.
    public func readImport(_ data: Data) -> Result<ImportSummary, LibraryFailure> {
        call { try library.readImport(bytes: data) }
    }

    /// Adds the new shows in an OPML file, in file order, not yet read.
    public func importShows(_ data: Data) -> Result<[ShowID], LibraryFailure> {
        call { try library.importShows(bytes: data).map(ShowID.init) }
    }

    /// Titles of the shows whose addresses carry a credential.
    public func privateExportTitles() -> Result<[String], LibraryFailure> {
        call { try library.privateExportTitles() }
    }

    /// Every show as OPML, with private ones only when asked.
    public func exportSubscriptions(includePrivate: Bool) -> Result<String, LibraryFailure> {
        call { try library.exportSubscriptions(includePrivate: includePrivate) }
    }

    /// Up Next, in order.
    public func upNext() -> Result<[EpisodeItem], LibraryFailure> {
        call { try library.upNext() }
    }

    /// Puts the episode first in Up Next, moving it if it's already there.
    public func playNext(_ episode: EpisodeID) -> Result<Void, LibraryFailure> {
        call { try library.playNext(episode: episode.bytes) }
    }

    /// Puts the episode last in Up Next, moving it if it's already there.
    public func addToEnd(_ episode: EpisodeID) -> Result<Void, LibraryFailure> {
        call { try library.addToEnd(episode: episode.bytes) }
    }

    /// Moves a queued episode before another, or to the end when `before` is nil.
    public func move(_ episode: EpisodeID, before: EpisodeID?) -> Result<Void, LibraryFailure> {
        call { try library.moveUpNext(episode: episode.bytes, before: before?.bytes) }
    }

    public func removeFromUpNext(_ episode: EpisodeID) -> Result<Void, LibraryFailure> {
        call { try library.removeFromUpNext(episode: episode.bytes) }
    }

    /// Marks the episode played; it leaves Up Next.
    public func markPlayed(_ episode: EpisodeID) -> Result<Void, LibraryFailure> {
        call { try library.markPlayed(episode: episode.bytes) }
    }

    /// Marks the episode unplayed, from the start.
    public func markUnplayed(_ episode: EpisodeID) -> Result<Void, LibraryFailure> {
        call { try library.markUnplayed(episode: episode.bytes) }
    }

    /// Shows and episodes whose titles contain `text`, ignoring capitals and
    /// accents. Makes no request.
    public func search(_ text: String) -> Result<SearchResults, LibraryFailure> {
        call { try library.search(text: text) }
    }

    /// What to retrieve to refresh a show. Its address is wrapped at once in a
    /// redacting `FeedRequest`.
    func beginRefresh(_ show: ShowID) -> Result<RefreshTicket, LibraryFailure> {
        call { RefreshTicket(try library.beginRefresh(show: show.bytes)) }
    }

    func completeRefresh(_ ticket: RefreshTicket, feed: Data) -> Result<RefreshResult, LibraryFailure> {
        call {
            switch try library.completeRefresh(request: ticket.request, bytes: feed) {
            case let .updated(newEpisodes, followUp):
                return .updated(newEpisodes: Int(clamping: newEpisodes),
                                followUp: followUp.map(RefreshTicket.init))
            case let .failed(reason):
                return .failed(reason)
            case .discarded:
                return .discarded
            }
        }
    }

    func failRefresh(_ ticket: RefreshTicket, _ failure: PreviewFailure) -> Result<Void, LibraryFailure> {
        call { try library.failRefresh(request: ticket.request, reason: failure.refreshFailure) }
    }

    private func call<T>(_ body: () throws -> T) -> Result<T, LibraryFailure> {
        do {
            return .success(try body())
        } catch {
            return .failure(LibraryFailure(boundaryError: error))
        }
    }
}

/// One show's refresh, as the shared core asked for it. The address it holds
/// may carry a credential, so every textual or reflected form shows only the
/// kind of request (data-model.md `Refresh request`).
struct RefreshTicket: Sendable, CustomStringConvertible, CustomDebugStringConvertible,
    CustomReflectable
{
    let show: ShowID
    let feed: FeedRequest?
    let isAnnounced: Bool
    private let url: String
    private let isPrivate: Bool

    init(_ request: RefreshRequest) {
        show = ShowID(request.show)
        url = request.url
        isPrivate = request.isPrivate
        isAnnounced = request.kind == .announced
        feed = URL(string: request.url).map { FeedRequest(url: $0, isPrivate: request.isPrivate) }
    }

    /// The request handed back to the shared core, which checks it still applies.
    var request: RefreshRequest {
        RefreshRequest(show: show.bytes, url: url, isPrivate: isPrivate,
                       kind: isAnnounced ? .announced : .current)
    }

    var description: String { "RefreshTicket(announced: \(isAnnounced))" }
    var debugDescription: String { description }
    var customMirror: Mirror {
        Mirror(self, children: ["isAnnounced": isAnnounced], displayStyle: .struct)
    }
}

/// What handing back a refresh did.
enum RefreshResult: Sendable {
    case updated(newEpisodes: Int, followUp: RefreshTicket?)
    /// The bytes weren't a readable feed; the reason was recorded.
    case failed(RefreshFailure)
    /// The show was removed, or its address changed, meanwhile.
    case discarded
}
