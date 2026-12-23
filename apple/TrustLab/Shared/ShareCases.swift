import KoraTrustLabKit
import SwiftUI

/// SC-009, FR-027: the exact items handed to the share sheet for every case
/// in contracts/share-contract.md. Nothing is logged or stored but the
/// outcome.
@MainActor
enum ShareCases {
    static let name = "Share cases"
    static let publicFeed = "https://feeds.example.org/show.xml"
    static let privateFeed = "https://members.example.org/feed.xml?token=KORA-SENTINEL-TOKEN-91ac"

    static func input(
        episode: String? = "Episode 42", item: String?, channel: String?, feed: String, position: Bool = false
    ) -> ShareInput {
        ShareInput(
            showTitle: "Synthetic Show", episodeTitle: episode, itemLink: item, channelLink: channel,
            feedAddress: feed, includePosition: position, positionMs: 754_000)
    }

    static let cases: [(String, ShareInput)] = [
        ("Public episode with item link", input(item: "https://example.org/episodes/42", channel: "https://example.org/show", feed: publicFeed)),
        ("Public episode without item link", input(item: nil, channel: "https://example.org/show", feed: publicFeed)),
        ("Show", input(episode: nil, item: nil, channel: "https://example.org/show", feed: publicFeed)),
        ("Private feed, public website link", input(item: nil, channel: "https://example.org/show", feed: privateFeed)),
        ("Private feed, no public link", input(item: nil, channel: nil, feed: privateFeed)),
        ("Position chosen", input(item: "https://example.org/episodes/42", channel: nil, feed: publicFeed, position: true)),
        ("Link flagged private", input(item: "https://example.org/listen?auth=0123456789abcdef0123456789abcdef", channel: nil, feed: publicFeed)),
    ]

    static func payload(_ input: ShareInput) -> SharePayload? {
        try? buildSharePayload(input: input)
    }

    static func run(log: LabLog) {
        for (label, input) in cases {
            guard let payload = payload(input) else {
                log.add(name, .fail, "\(label): no payload")
                continue
            }
            let items = [payload.text] + (payload.share.publicLink.map { [$0] } ?? [])
            let leaked = items.contains { $0.contains("KORA-SENTINEL") || $0.contains("members.example.org") || $0.lowercased().contains("kora") }
            let note = payload.share.noPublicLink ? "; app says no public link exists" : ""
            log.add(name, leaked ? .fail : .pass, "\(label): \(items.count) item(s): \(items.joined(separator: " | "))\(note)")
        }
    }
}

struct ShareCasesView: View {
    let log: LabLog

    var body: some View {
        StepList(title: ShareCases.name, note: "Each row shows exactly what the share sheet receives. Share opens the system sheet with those items only.") {
            Button("Record every case") { ShareCases.run(log: log) }
            ForEach(ShareCases.cases, id: \.0) { label, input in
                if let payload = ShareCases.payload(input) {
                    VStack(alignment: .leading, spacing: 4) {
                        Text(label).font(.headline)
                        Text("Text: \(payload.text)").font(.callout)
                        Text("URL: \(payload.share.publicLink ?? "none")").font(.callout)
                        if let link = payload.share.publicLink, let url = URL(string: link) {
                            ShareLink(item: url, message: Text(payload.text))
                        } else {
                            ShareLink(item: payload.text)
                        }
                    }
                }
            }
        }
    }
}
