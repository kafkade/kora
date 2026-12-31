#if DEBUG
import Foundation
import KafkadeKeychain

/// Debug-only support for the UI tests (research R12). Launched with
/// `UITestSupport.launchArgument`, kora replaces the network with synthetic
/// feeds and failures, and gives one named episode a position, since the player
/// that would record one doesn't exist yet (research R6). Compiled out of
/// Release; `scripts/apple.py`'s Release check looks for its absence.
///
/// Every title and address here starts with `KORA-UITEST` or uses the host
/// `kora-ui-test.invalid`, so the storage scan can look for them
/// (`apple/KoraUITests/sentinels.txt`). Every episode's GUID holds
/// `KORAUITESTCONTENT`, the marker kafkade-scan looks for
/// (`apple/KoraUITests/markers.txt`).
public struct UITestSupport: Sendable {
    public static let launchArgument = "--kora-ui-test-support"
    /// Every feed reports offline, so a relaunch shows only what was saved.
    public static let offlineArgument = "--kora-ui-test-offline"
    /// Arms the write rendezvous: the next write of the show titled
    /// `KORA-UITEST-PAUSE` pauses inside its transaction (spec 006 data-model.md
    /// `UI test fixture.rendezvous`). Rust reads it from the process's
    /// arguments; it matches `kora_store::rendezvous::ARM_ARGUMENT`.
    public static let armPauseArgument = "--kora-ui-test-arm-pause"
    /// The import file is the large synthetic library instead: 200 shows of
    /// 250 episodes each, 50,000 in all, for quickstart check 10 (SC-007).
    public static let largeLibraryArgument = "--kora-ui-test-large-library"
    static let largeShows = 200
    static let largeEpisodesPerShow = 250
    /// The episode that gets a position.
    static let halfwayEpisode = "KORA-UITEST Alpha Halfway"
    static let halfwayPositionMs: UInt64 = 1_800_000

    private let transport: SyntheticTransport

    /// The OPML file that replaces the system file picker: two shows the
    /// synthetic transport serves, one private show it can't reach (its token
    /// is in the scans' markers), one entry without an address.
    static let subscriptions = Data("""
        <?xml version="1.0" encoding="UTF-8"?>
        <opml version="2.0"><body>
        <outline text="KORA-UITEST Alpha" type="rss" xmlUrl="https://kora-ui-test.invalid/alpha.xml"/>
        <outline text="KORA-UITEST Beta" type="rss" xmlUrl="https://kora-ui-test.invalid/beta.xml"/>
        <outline text="KORA-UITEST Private" type="rss" \
        xmlUrl="https://kora-ui-test.invalid/private.xml?token=KORAUITESTPRIVATE01"/>
        <outline text="KORA-UITEST No Address" type="rss"/>
        </body></opml>
        """.utf8)

    /// The OPML file for the large synthetic library: `KORA-UITEST Large 001`
    /// to `200`, at `/large/001.xml` and so on.
    static let largeSubscriptions: Data = {
        let outlines = (1...largeShows).map { show in
            let number = String(format: "%03d", show)
            return "<outline text=\"KORA-UITEST Large \(number)\" type=\"rss\" "
                + "xmlUrl=\"https://kora-ui-test.invalid/large/\(number).xml\"/>"
        }
        return Data(("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<opml version=\"2.0\"><body>\n"
            + outlines.joined(separator: "\n") + "\n</body></opml>\n").utf8)
    }()

    /// The OPML file for the import variant of the stopped write: it holds the
    /// show titled `KORA-UITEST-PAUSE`, whose write pauses.
    static let pauseSubscriptions = Data("""
        <?xml version="1.0" encoding="UTF-8"?>
        <opml version="2.0"><body>
        <outline text="KORA-UITEST-PAUSE" type="rss" xmlUrl="https://kora-ui-test.invalid/pause.xml"/>
        </body></opml>
        """.utf8)

    static func fromLaunchArguments() -> UITestSupport? {
        let arguments = ProcessInfo.processInfo.arguments
        guard arguments.contains(launchArgument) else { return nil }
        return UITestSupport(transport: SyntheticTransport(
            offline: arguments.contains(offlineArgument),
            pauseArmed: arguments.contains(armPauseArgument)))
    }

    var makeTransport: @MainActor () -> any FeedTransport {
        { [transport] in transport }
    }

    var adjust: @MainActor ([EpisodeItem]) -> [EpisodeItem] {
        { episodes in episodes.map(Self.withPosition) }
    }

    private static func withPosition(_ episode: EpisodeItem) -> EpisodeItem {
        guard episode.title == halfwayEpisode, episode.status == .unplayed else { return episode }
        var adjusted = episode
        adjusted.status = .inProgress
        adjusted.positionMs = halfwayPositionMs
        adjusted.timeLeftMs = episode.durationSecs.map { $0 * 1000 }
            .flatMap { $0 > halfwayPositionMs ? $0 - halfwayPositionMs : nil }
        return adjusted
    }
}

/// Serves synthetic feeds by path, counting requests so a feed can change or
/// fail on a later retrieval:
///
/// | Path | Retrieval 1 | Later |
/// | --- | --- | --- |
/// | `/alpha.xml` | Three episodes | One new, one gone ("No longer in the feed") |
/// | `/beta.xml` | Two episodes | The same |
/// | `/flaky.xml` | One episode | Retrieval 2 fails with status 503, then works |
/// | `/pause.xml` | `KORA-UITEST-PAUSE`, one episode; once the write rendezvous is armed, a new description and episode, so a refresh writes the show | The same |
/// | `/offline.xml` | Offline | Offline |
/// | `/large/NNN.xml` | `KORA-UITEST Large NNN`, 250 episodes | The same |
/// | anything else | Can't reach the server | The same |
final class SyntheticTransport: FeedTransport, @unchecked Sendable {
    private let lock = NSLock()
    private var counts: [String: Int] = [:]
    private let offline: Bool
    private let pauseArmed: Bool

    init(offline: Bool = false, pauseArmed: Bool = false) {
        self.offline = offline
        self.pauseArmed = pauseArmed
    }

    func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure> {
        if offline { return .failure(.offline) }
        guard request.url.host() == "kora-ui-test.invalid", request.url.scheme == "https" else {
            return .failure(.cannotReachServer)
        }
        let path = request.url.path()
        let count = lock.withLock { () -> Int in
            counts[path, default: 0] += 1
            return counts[path]!
        }
        // Long enough for the UI tests to see progress.
        try? await Task.sleep(for: .milliseconds(300))
        switch (path, count) {
        case ("/alpha.xml", 1):
            return .success(Self.feed("Alpha", [
                ("Halfway", 1_767_225_600, 3600), ("Dropped", 1_767_139_200, 1200),
                ("First", 1_767_052_800, 1500),
            ]))
        case ("/alpha.xml", _):
            return .success(Self.feed("Alpha", [
                ("New", 1_767_312_000, 2400), ("Halfway", 1_767_225_600, 3600),
                ("First", 1_767_052_800, 1500),
            ]))
        case ("/pause.xml", _) where !pauseArmed:
            return .success(Self.feed("PAUSE", [("Before", 1_767_052_800, 600)],
                                      titleSuffix: "-PAUSE"))
        case ("/pause.xml", _):
            return .success(Self.feed("PAUSE", [
                ("After", 1_767_225_600, 600), ("Before", 1_767_052_800, 600),
            ], titleSuffix: "-PAUSE", descriptionSuffix: " PAUSE description, refreshed."))
        case ("/beta.xml", _):
            return .success(Self.feed("Beta", [
                ("Second", 1_767_225_600, 900), ("Opening", 1_767_052_800, nil),
            ]))
        case ("/flaky.xml", 2):
            return .failure(.serverError(503))
        case ("/flaky.xml", _):
            return .success(Self.feed("Flaky", [("Only", 1_767_052_800, 600)]))
        case ("/offline.xml", _):
            return .failure(.offline)
        case let (path, _) where path.hasPrefix("/large/") && path.hasSuffix(".xml"):
            let number = path.dropFirst("/large/".count).dropLast(".xml".count)
            // One a day, newest first, each 30 minutes long.
            let episodes = (1...UITestSupport.largeEpisodesPerShow).map { episode in
                ("\(number) Episode \(String(format: "%03d", episode))",
                 1_767_225_600 - episode * 86_400, Optional(1800))
            }
            return .success(Self.feed("Large", episodes, titleSuffix: " Large \(number)"))
        default:
            return .failure(.cannotReachServer)
        }
    }

    /// An RSS feed whose titles all start with `KORA-UITEST <show>`; the
    /// show's title is `KORA-UITEST<titleSuffix>` and its description
    /// `KORA-UITEST<descriptionSuffix>` if given.
    private static func feed(_ show: String, _ episodes: [(String, Int, Int?)],
                             titleSuffix: String? = nil,
                             descriptionSuffix: String? = nil) -> Data {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(identifier: "UTC")
        formatter.dateFormat = "EEE, dd MMM yyyy HH:mm:ss Z"
        let items = episodes.map { title, published, duration in
            let date = formatter.string(from: Date(timeIntervalSince1970: TimeInterval(published)))
            let length = duration.map { "<itunes:duration>\($0)</itunes:duration>" } ?? ""
            return """
                <item><title>KORA-UITEST \(show) \(title)</title>
                <guid>kora-ui-test-\(show)-\(title)-KORAUITESTCONTENT</guid><pubDate>\(date)</pubDate>\(length)
                <enclosure url="https://kora-ui-test.invalid/\(show)/\(title).mp3" \
                type="audio/mpeg" length="1"/></item>
                """
        }
        return Data("""
            <?xml version="1.0" encoding="UTF-8"?>
            <rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <channel><title>KORA-UITEST\(titleSuffix ?? " \(show) Show")</title>
            <description>KORA-UITEST\(descriptionSuffix ?? " \(show) description.")</description>
            \(items.joined(separator: "\n"))
            </channel></rss>
            """.utf8)
    }
}
/// The Debug UI test fixture (spec 006 data-model.md `UI test fixture`, Q6):
/// its own folder and Keychain service, apart from the apps', a made-up id and
/// a made-up key the container scan looks for (`apple/KoraUITests/secrets.txt`).
/// It is reset only when a test launches kora with `resetArgument`, and only
/// after checking both namespaces; relaunches keep it.
public enum UITestFixture {
    public static let resetArgument = "--kora-ui-test-reset"
    /// Removes the fixture's key item before opening, for the key-missing
    /// refusal (contracts/launch.md row A12); the fixture's namespace only.
    public static let removeKeyArgument = "--kora-ui-test-remove-key"
    static let folder = "kora-uitest"
    static let service = LibraryItems.uiTestService
    static let libraryID = Data(repeating: 0x4b, count: 16)
    /// In step with `apple/KoraUITests/secrets.txt`.
    static let key = Data((0x40..<0x60).map { UInt8($0) })

    static var location: LibraryLocation? { .applicationSupport(folder: folder) }

    /// The fixture's vault, with the system Keychain under the fixture's service.
    static func vault(accessGroup: String?) -> LibraryVault? {
        guard let location else { return nil }
        return LibraryVault(location: location, keychain: SystemKeychain(),
                            accessGroup: accessGroup, service: service)
    }

    /// Empties the fixture, then seeds an unfinished creation with its made-up
    /// id and key, so the vault finishes creating it with that key (row A18).
    /// Refuses unless the folder and service are the fixture's.
    @discardableResult
    static func reset(at location: LibraryLocation? = location,
                      keychain: any KeychainStore = SystemKeychain(),
                      accessGroup: String?) -> Bool
    {
        guard let accessGroup, let location, location.root.lastPathComponent == folder,
              service != LibraryItems.service,
              let item = LibraryItems.databaseKey(library: libraryID, service: service,
                                                  accessGroup: accessGroup),
              let folderURL = location.folder(libraryID),
              let pointer = try? pointerBytes(libraryId: libraryID, state: .creating,
                                              startedAgain: false)
        else { return false }
        try? FileManager.default.removeItem(at: location.root)
        guard keychain.delete(item) == .deleted else { return false }
        do {
            try FileManager.default.createDirectory(at: folderURL,
                                                    withIntermediateDirectories: true)
            try pointer.write(to: location.pointer)
        } catch {
            return false
        }
        return keychain.save(key, as: item, replacing: false) == .saved
    }

    /// Removes the fixture's key item, for the refusal checks (row A12).
    @discardableResult
    static func removeKeyItem(keychain: any KeychainStore = SystemKeychain(),
                              accessGroup: String?) -> Bool
    {
        guard let accessGroup,
              let item = LibraryItems.databaseKey(library: libraryID, service: service,
                                                  accessGroup: accessGroup)
        else { return false }
        return keychain.delete(item) == .deleted
    }

    /// The fixture folder's protection, read back, for the manual checks.
    static func protectionReadBack() -> Protection {
        guard let folder = location?.folder(libraryID) else { return .unreadable }
        return FolderProtection().check(folder)
    }
}
#endif
