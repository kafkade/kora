import KoraKit
import SwiftUI

/// One episode: title, its show where the list mixes shows, date and duration
/// where known, its state in words, never colour alone, and where it stopped
/// with the time left (D9, FR-005, FR-034).
struct EpisodeRow: View {
    let episode: EpisodeItem
    /// Up Next and search list episodes from several shows.
    var showsShowTitle = false

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(episode.title.isEmpty ? "Untitled episode" : episode.title)
            if showsShowTitle {
                Text(episode.showTitle)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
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
            if let position = LibraryMessages.position(of: episode) {
                Text(position)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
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

/// What can be done to an episode: change Up Next or its played state. Nothing
/// here plays audio; "Play Next" only changes the queue (FR-030).
struct EpisodeActions: View {
    @Environment(AppModel.self) private var app
    let episode: EpisodeItem
    /// In Up Next, which adds moving it.
    var inUpNextList = false

    var body: some View {
        let library = app.library
        let id = episode.episodeID
        Button("Play Next", systemImage: "text.insert") {
            Task { await library.playNext(id) }
        }
        Button("Add to End", systemImage: "text.append") {
            Task { await library.addToEnd(id) }
        }
        if inUpNextList {
            Button("Move Up", systemImage: "arrow.up") {
                Task { await library.moveUp(id) }
            }
            .disabled(library.upNext.first?.episodeID == id)
            Button("Move Down", systemImage: "arrow.down") {
                Task { await library.moveDown(id) }
            }
            .disabled(library.upNext.last?.episodeID == id)
        }
        if episode.inUpNext {
            Button("Remove from Up Next", systemImage: "minus.circle") {
                Task { await library.removeFromUpNext(id) }
            }
        }
        if episode.status == .played {
            Button("Mark as Unplayed", systemImage: "circle") {
                Task { await library.markUnplayed(id) }
            }
        } else {
            Button("Mark as Played", systemImage: "checkmark.circle") {
                Task { await library.markPlayed(id) }
            }
        }
    }
}

extension View {
    /// An episode's actions as a context menu, swipe actions and VoiceOver
    /// actions, so each has a way that needs no pointer (FR-035).
    func episodeActions(_ episode: EpisodeItem, inUpNextList: Bool = false) -> some View {
        modifier(EpisodeActionsModifier(episode: episode, inUpNextList: inUpNextList))
    }
}

private struct EpisodeActionsModifier: ViewModifier {
    @Environment(AppModel.self) private var app
    let episode: EpisodeItem
    let inUpNextList: Bool

    func body(content: Content) -> some View {
        let library = app.library
        let id = episode.episodeID
        content
            .contextMenu { EpisodeActions(episode: episode, inUpNextList: inUpNextList) }
            .accessibilityActions { EpisodeActions(episode: episode, inUpNextList: inUpNextList) }
            .swipeActions(edge: .leading) {
                Button("Play Next", systemImage: "text.insert") {
                    Task { await library.playNext(id) }
                }
                .tint(.indigo)
            }
            .swipeActions(edge: .trailing) {
                if inUpNextList {
                    Button("Remove", systemImage: "minus.circle", role: .destructive) {
                        Task { await library.removeFromUpNext(id) }
                    }
                }
                if episode.status == .played {
                    Button("Unplayed", systemImage: "circle") {
                        Task { await library.markUnplayed(id) }
                    }
                } else {
                    Button("Played", systemImage: "checkmark.circle") {
                        Task { await library.markPlayed(id) }
                    }
                    .tint(.green)
                }
            }
    }
}

/// A list of episodes. On Mac its selection is the episode the Episode menu
/// acts on; on iPhone, rows aren't selected.
struct EpisodeList<Content: View>: View {
    @Environment(AppModel.self) private var app
    @ViewBuilder let content: () -> Content

    var body: some View {
        #if os(macOS)
        @Bindable var app = app
        List(selection: $app.selectedEpisode, content: content)
        #else
        List(content: content)
        #endif
    }
}
