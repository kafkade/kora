import KoraKit
import SwiftUI

/// One episode in a show: title, date and duration where known, and its state
/// in words, never colour alone (D9, FR-005, FR-034).
struct EpisodeRow: View {
    let episode: EpisodeItem

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(episode.title.isEmpty ? "Untitled episode" : episode.title)
            let details = Self.details(published: episode.publishedUtcSecs,
                                       duration: episode.durationSecs)
            if !details.isEmpty {
                Text(details)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
            Text(LibraryMessages.status(of: episode))
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        .accessibilityElement(children: .combine)
    }

    /// Date and duration in the device's locale and time zone.
    static func details(published: Int64?, duration: UInt64?) -> String {
        var parts: [String] = []
        if let published {
            parts.append(Date(timeIntervalSince1970: TimeInterval(published))
                .formatted(date: .abbreviated, time: .omitted))
        }
        if let duration {
            parts.append(Duration.seconds(Int64(clamping: duration))
                .formatted(.units(allowed: [.hours, .minutes, .seconds], width: .abbreviated,
                                  maximumUnitCount: 2)))
        }
        return parts.joined(separator: " · ")
    }
}
