#if DEBUG
import Foundation

/// Debug-only support for the UI tests (research R12). Launched with
/// `UITestSupport.launchArgument`, kora replaces the network with synthetic
/// feeds and failures, and gives one named episode a position, since the player
/// that would record one doesn't exist yet (research R6). Compiled out of
/// Release; `scripts/apple.py`'s Release check looks for its absence.
///
/// Every title and address here starts with `KORA-UITEST` or uses the host
/// `kora-ui-test.invalid`, so the storage scan can look for them
/// (`apple/KoraUITests/sentinels.txt`).
public struct UITestSupport: Sendable {
    public static let launchArgument = "--kora-ui-test-support"
    /// The episode that gets a position.
    static let halfwayEpisode = "KORA-UITEST Alpha Halfway"
    static let halfwayPositionMs: UInt64 = 1_800_000

    private let transport = SyntheticTransport()

    static func fromLaunchArguments() -> UITestSupport? {
        ProcessInfo.processInfo.arguments.contains(launchArgument) ? UITestSupport() : nil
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
/// | `/offline.xml` | Offline | Offline |
/// | anything else | Can't reach the server | The same |
final class SyntheticTransport: FeedTransport, @unchecked Sendable {
    private let lock = NSLock()
    private var counts: [String: Int] = [:]

    func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure> {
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
        default:
            return .failure(.cannotReachServer)
        }
    }

    /// An RSS feed whose titles all start with `KORA-UITEST <show>`.
    private static func feed(_ show: String, _ episodes: [(String, Int, Int?)]) -> Data {
        let formatter = DateFormatter()
        formatter.locale = Locale(identifier: "en_US_POSIX")
        formatter.timeZone = TimeZone(identifier: "UTC")
        formatter.dateFormat = "EEE, dd MMM yyyy HH:mm:ss Z"
        let items = episodes.map { title, published, duration in
            let date = formatter.string(from: Date(timeIntervalSince1970: TimeInterval(published)))
            let length = duration.map { "<itunes:duration>\($0)</itunes:duration>" } ?? ""
            return """
                <item><title>KORA-UITEST \(show) \(title)</title>
                <guid>kora-ui-test-\(show)-\(title)</guid><pubDate>\(date)</pubDate>\(length)
                <enclosure url="https://kora-ui-test.invalid/\(show)/\(title).mp3" \
                type="audio/mpeg" length="1"/></item>
                """
        }
        return Data("""
            <?xml version="1.0" encoding="UTF-8"?>
            <rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
            <channel><title>KORA-UITEST \(show) Show</title>
            <description>KORA-UITEST \(show) description.</description>
            \(items.joined(separator: "\n"))
            </channel></rss>
            """.utf8)
    }
}
#endif
