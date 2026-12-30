import Foundation
import Testing
@testable import KoraKit

/// Expected values from the Rust parser for the same fixtures (tasks T017).
struct FixtureCase: Sendable, CustomTestStringConvertible {
    let file: String
    let outcome: Outcome

    enum Outcome: Sendable {
        case show(title: String, episodes: Int, first: (title: String, published: Int64?, duration: UInt64?))
        case failure(PreviewFailure)
    }

    var testDescription: String { file }
}

let fixtureCases: [FixtureCase] = [
    FixtureCase(file: "rss_mixed.xml", outcome: .show(
        title: "Mixed Example Show", episodes: 2,
        first: ("Episode Two", 1_704_151_800, 1_800))),
    FixtureCase(file: "atom_chapters.xml", outcome: .show(
        title: "Atom Example", episodes: 2, first: ("First Entry", 1_704_844_800, nil))),
    FixtureCase(file: "chapters_edge.xml", outcome: .show(
        title: "Edge Chapters", episodes: 1, first: ("Ten Minutes", nil, 600))),
    FixtureCase(file: "chapters_unordered.xml", outcome: .show(
        title: "Unordered", episodes: 1, first: ("Shuffled", nil, nil))),
    FixtureCase(file: "malformed.xml", outcome: .failure(.malformed)),
    FixtureCase(file: "rss1.rdf", outcome: .failure(.notAFeed)),
    FixtureCase(file: "json_feed.json", outcome: .failure(.notAFeed)),
]

@Suite struct BoundaryTests {
    @Test(arguments: fixtureCases)
    func fixtureParity(_ testCase: FixtureCase) throws {
        let result = KoraBoundary.readPreview(try fixture(testCase.file))
        switch testCase.outcome {
        case let .show(title, episodes, first):
            let preview = try result.get()
            #expect(preview.title == title)
            #expect(preview.episodes.count == episodes)
            let episode = try #require(preview.episodes.first)
            #expect(episode.title == first.title)
            #expect(episode.publishedUtcSecs == first.published)
            #expect(episode.durationSecs == first.duration)
        case let .failure(expected):
            #expect(result.failure == expected)
        }
    }

    @Test func boundaryErrorsMapToCategories() {
        let cases: [(KoraError, PreviewFailure)] = [
            (.AddressEmpty, .invalidAddress(.empty)),
            (.AddressMalformed, .invalidAddress(.malformed)),
            (.AddressUnsupportedScheme, .invalidAddress(.unsupportedScheme)),
            (.AddressMissingHost, .invalidAddress(.missingHost)),
            (.FeedMalformed, .malformed),
            (.FeedEncoding, .malformed),
            (.FeedUnsupported, .notAFeed),
        ]
        for (error, expected) in cases {
            #expect(PreviewFailure(error) == expected, "\(error)")
        }
    }

    @Test func addressesAreCheckedByTheSharedCore() throws {
        let request = try KoraBoundary.prepare(address: "  https://example.com/feed.xml ").get()
        #expect(request.url == URL(string: "https://example.com/feed.xml"))
        #expect(!request.isPrivate)
        #expect(!request.wasInsecure)
        // Plain http is tried over https, never used (spec 004 D7).
        for address in ["http://example.com/feed", "feed://example.com/feed"] {
            let insecure = try KoraBoundary.prepare(address: address).get()
            #expect(insecure.url == URL(string: "https://example.com/feed"))
            #expect(insecure.wasInsecure)
        }
        #expect(KoraBoundary.prepare(address: "not a url").failure == .invalidAddress(.malformed))
        #expect(KoraBoundary.readPreview(Data()).failure == .malformed)
    }

    @Test func feedRequestRedactsAddress() throws {
        for address in ["https://example.com/feed?token=abc123def456ghi789",
                        "https://example.com/public.xml"] {
            let request = try KoraBoundary.prepare(address: address).get()
            var dumped = ""
            dump(request, to: &dumped)
            for rendered in [String(describing: request), String(reflecting: request),
                             "\(request)", dumped] {
                #expect(!rendered.contains("example"), "\(rendered)")
                #expect(!rendered.contains("abc123"), "\(rendered)")
                #expect(!rendered.contains("https"), "\(rendered)")
            }
        }
        #expect(try KoraBoundary.prepare(
            address: "https://example.com/feed?token=abc123def456ghi789").get().isPrivate)
    }
}

extension Result {
    var failure: Failure? {
        if case let .failure(error) = self { return error }
        return nil
    }
}
