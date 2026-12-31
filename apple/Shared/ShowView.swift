import KoraKit
import SwiftUI

/// One show: its description, then its episodes, newest first (Story 1), with
/// refresh and remove (FR-006, FR-011), and each episode's Up Next and played
/// actions (FR-024, FR-026). System components only.
struct ShowView: View {
    @Environment(AppModel.self) private var app
    let show: ShowID

    var body: some View {
        let library = app.library
        Group {
            if let item = library.show(show) {
                EpisodeList {
                    Section {
                        ShowHeader(show: item, refreshing: library.refreshing.contains(show))
                    }
                    Section("Episodes") {
                        if let episodes = library.episodes[show] {
                            if episodes.isEmpty {
                                Text("This feed has no audio episodes.")
                                    .foregroundStyle(.secondary)
                            }
                            ForEach(episodes) { episode in
                                EpisodeRow(episode: episode)
                                    .tag(episode.episodeID)
                                    .episodeActions(episode)
                            }
                        } else {
                            ProgressView()
                        }
                    }
                }
                .navigationTitle(item.title)
                .toolbar {
                    #if os(iOS)
                    ToolbarItem(placement: .primaryAction) {
                        Menu {
                            ShowActions(show: show)
                        } label: {
                            Label("More", systemImage: "ellipsis.circle")
                        }
                        .accessibilityIdentifier("showMore")
                    }
                    #else
                    ToolbarItemGroup(placement: .primaryAction) {
                        ShowActions(show: show)
                    }
                    #endif
                }
            } else {
                Text("This show isn't in your library.")
                    .foregroundStyle(.secondary)
            }
        }
        .task(id: show) { await library.loadEpisodes(of: show) }
    }
}

private struct ShowHeader: View {
    let show: ShowItem
    let refreshing: Bool

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            InitialsTile(title: show.title, size: 56)
            Text(show.title)
                .font(.title3.bold())
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityAddTraits(.isHeader)
            if !show.description.isEmpty {
                Text(show.description)
                    .foregroundStyle(.secondary)
            }
            if refreshing {
                ProgressView("Refreshing…")
            } else if let reason = show.failureMessage {
                Text("Couldn't refresh: \(reason)")
                    .font(.subheadline)
            }
        }
        .padding(.vertical, 4)
    }
}
