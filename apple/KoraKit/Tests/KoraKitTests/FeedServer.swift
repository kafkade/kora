import Foundation
import Testing
@testable import KoraKit

/// A transport that serves canned results by address, records every request,
/// and tracks how many retrievals run at once. No real network is used.
final class FeedServer: FeedTransport, @unchecked Sendable {
    private let lock = NSLock()
    private var results: [String: Result<Data, PreviewFailure>] = [:]
    private var delays: [String: Duration] = [:]
    private var log: [URL] = []
    private var running = 0
    private var peak = 0
    private var held: Set<String> = []
    private var waiting: [String: [CheckedContinuation<Void, Never>]] = [:]
    private let delay: Duration

    init(delay: Duration = .zero) { self.delay = delay }

    /// `delay`, if given, replaces the server's delay for this address.
    func serve(_ address: String, _ result: Result<Data, PreviewFailure>,
               delay: Duration? = nil) {
        lock.withLock {
            results[address] = result
            delays[address] = delay
        }
    }

    var requests: [URL] { lock.withLock { log } }
    var mostAtOnce: Int { lock.withLock { peak } }

    /// Waits until at least `count` retrievals have started. A sync point for
    /// tests, instead of sleeping and hoping the retrievals began in time.
    func waitForRequests(_ count: Int) async {
        while requests.count < count {
            try? await Task.sleep(for: .milliseconds(5))
        }
    }

    /// Holds every retrieval of `address` open, after it is recorded, until
    /// `release(_:)`. Lets a test keep one refresh running for as long as it
    /// needs, whatever the machine's speed.
    func hold(_ address: String) {
        lock.withLock { _ = held.insert(address) }
    }

    func release(_ address: String) {
        let waiters = lock.withLock { () -> [CheckedContinuation<Void, Never>] in
            held.remove(address)
            return waiting.removeValue(forKey: address) ?? []
        }
        waiters.forEach { $0.resume() }
    }

    func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure> {
        let address = request.url.absoluteString
        let (result, wait) = lock.withLock { () -> (Result<Data, PreviewFailure>, Duration) in
            log.append(request.url)
            running += 1
            peak = max(peak, running)
            return (results[address] ?? .failure(.cannotReachServer), delays[address] ?? delay)
        }
        await withCheckedContinuation { (continuation: CheckedContinuation<Void, Never>) in
            let resumeNow = lock.withLock { () -> Bool in
                guard held.contains(address) else { return true }
                waiting[address, default: []].append(continuation)
                return false
            }
            if resumeNow { continuation.resume() }
        }
        if wait > .zero { try? await Task.sleep(for: wait) }
        lock.withLock { running -= 1 }
        return result
    }
}

/// A small RSS feed. `announce` adds an `itunes:new-feed-url`.
func rss(_ show: String, episodes: [String], announce: String? = nil) -> Data {
    let items = episodes.map { title in
        """
        <item><title>\(title)</title><guid>\(show)-\(title)</guid>
        <enclosure url="https://media.example.com/\(show)/\(title).mp3" type="audio/mpeg" length="1"/>
        </item>
        """
    }
    let moved = announce.map { "<itunes:new-feed-url>\($0)</itunes:new-feed-url>" } ?? ""
    return Data("""
        <?xml version="1.0"?>
        <rss version="2.0" xmlns:itunes="http://www.itunes.com/dtds/podcast-1.0.dtd">
        <channel><title>\(show)</title>\(moved)
        \(items.joined(separator: "\n"))
        </channel></rss>
        """.utf8)
}
