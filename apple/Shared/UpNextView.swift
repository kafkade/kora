import KoraKit
import SwiftUI

/// Up Next: the queue the listener builds by hand, in order, reordered by
/// dragging, by the Move Up and Move Down actions, or on Mac with ⌥⌘↑ and ⌥⌘↓
/// (Story 4, FR-024, FR-035). Nothing here plays audio (FR-030).
struct UpNextView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        let library = app.library
        EpisodeList {
            if library.failure != nil {
                Section {
                    Text(LibraryMessages.unavailable)
                }
            }
            if library.upNext.isEmpty {
                Section {
                    EmptyUpNext()
                }
            } else {
                Section {
                    ForEach(library.upNext) { episode in
                        EpisodeRow(episode: episode, showsShowTitle: true)
                            .tag(episode.episodeID)
                            .episodeActions(episode, inUpNextList: true)
                    }
                    .onMove { source, offset in
                        Task { await library.move(fromOffsets: source, toOffset: offset) }
                    }
                }
            }
        }
        .navigationTitle("Up Next")
        #if os(iOS)
        .toolbar {
            ToolbarItem(placement: .primaryAction) {
                EditButton()
                    .disabled(library.upNext.isEmpty)
            }
        }
        #endif
    }
}

/// What Up Next says when nothing is queued.
private struct EmptyUpNext: View {
    var body: some View {
        VStack(spacing: 12) {
            Text(LibraryMessages.upNextEmpty)
                .font(.title2.bold())
                .accessibilityAddTraits(.isHeader)
            Text(LibraryMessages.upNextHint)
                .foregroundStyle(.secondary)
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
        .padding(.vertical, 12)
    }
}
