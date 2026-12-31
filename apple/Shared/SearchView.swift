import KoraKit
import SwiftUI

/// Search results for `text`: shows, then episodes, grouped, with the same
/// actions as the library (Story 6, FR-032). The text stays in the search
/// field; the library never keeps it, and searching makes no request.
struct SearchView: View {
    @Environment(AppModel.self) private var app
    let text: String
    /// Opens a show from the results.
    let open: (ShowID) -> Void
    @State private var results: SearchResults?

    var body: some View {
        let library = app.library
        EpisodeList {
            if let results {
                if results.shows.isEmpty && results.episodes.isEmpty {
                    Text(LibraryMessages.noMatches)
                        .foregroundStyle(.secondary)
                        .accessibilityIdentifier("noMatches")
                }
                if !results.shows.isEmpty {
                    Section("Shows") {
                        ForEach(results.shows) { show in
                            Button {
                                open(show.showID)
                            } label: {
                                ShowRow(show: show)
                            }
                            .buttonStyle(.plain)
                        }
                    }
                }
                if !results.episodes.isEmpty {
                    Section {
                        ForEach(results.episodes) { episode in
                            EpisodeRow(episode: episode, showsShowTitle: true)
                                .tag(episode.episodeID)
                                .episodeActions(episode)
                        }
                    } header: {
                        Text("Episodes")
                    } footer: {
                        if let more = LibraryMessages.moreEpisodes(
                            shown: results.episodes.count,
                            total: Int(clamping: results.totalEpisodes))
                        {
                            Text(more)
                        }
                    }
                }
            }
        }
        .task(id: SearchKey(text: text, revision: library.revision)) {
            // Waits for typing to pause before searching a large library.
            try? await Task.sleep(for: .milliseconds(150))
            guard !Task.isCancelled else { return }
            if case let .success(found) = await library.search(text) {
                results = found
            }
        }
        // So the Mac's Episode menu can act on a selected result.
        .focusedSceneValue(\.searchedEpisodes, results?.episodes)
    }
}

/// When to search again: the text changed, or the library did.
private struct SearchKey: Equatable {
    let text: String
    let revision: Int
}

extension FocusedValues {
    /// The episodes a search lists, for the Mac's Episode menu.
    @Entry var searchedEpisodes: [EpisodeItem]?
}
