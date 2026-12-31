import AppKit
import KoraKit
import SwiftUI

@main
struct KoraMacApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @State private var model = AppModel()
    @FocusedValue(\.searchedEpisodes) private var searchedEpisodes

    init() {
        // Nothing from an earlier import or export stays behind (spec 004).
        TemporaryFiles.emptyOwnFolder()
    }

    var body: some Scene {
        // One main window with the standard app, Edit, Window and Help menus.
        Window("kora", id: "library") {
            StartupGate {
                MacLibrary()
            }
            .frame(minWidth: 640, minHeight: 400)
            .libraryPresentations()
            .background(NotRestorable())
            .environment(model)
        }
        .commands {
            CommandGroup(replacing: .newItem) {
                Button("Add a Show…") { model.showingAddShow = true }
                    .keyboardShortcut("n")
                    .disabled(!model.library.isOpen)
                Button("Import Subscriptions…") { model.showingImport = true }
                    .keyboardShortcut("i", modifiers: [.command, .shift])
                    .disabled(!model.library.isOpen)
                Button("Export Subscriptions…") { model.showingExport = true }
                    .keyboardShortcut("e", modifiers: [.command, .shift])
                    .disabled(model.library.shows.isEmpty)
            }
            CommandGroup(after: .newItem) {
                Divider()
                Button("Refresh All") { model.library.refreshAll() }
                    .keyboardShortcut("r")
                    .disabled(model.library.shows.isEmpty || model.library.isRefreshingAll)
                Button("Refresh Show") {
                    if let show = model.selection { model.library.refresh(show) }
                }
                .keyboardShortcut("r", modifiers: [.command, .shift])
                .disabled(model.selection == nil)
                Button("Stop Refreshing") { model.library.stopRefreshing() }
                    .keyboardShortcut(".")
                    .disabled(model.library.refreshing.isEmpty)
                Divider()
                Button("Remove Show…") { model.confirmingRemoval = model.selection }
                    .keyboardShortcut(.delete)
                    .disabled(model.selection == nil)
            }
            CommandMenu("Episode") {
                EpisodeMenu(episode: selectedEpisode)
                    .environment(model)
            }
        }
    }

    /// The selected episode, in Up Next, an open show or search results.
    private var selectedEpisode: EpisodeItem? {
        guard let id = model.selectedEpisode else { return nil }
        return model.library.episode(id) ?? searchedEpisodes?.first { $0.episodeID == id }
    }
}

/// The window: the sidebar, and Up Next, a show or search results beside it
/// (D1). The search field is in the toolbar; its text is kept only here.
private struct MacLibrary: View {
    @Environment(AppModel.self) private var model
    @State private var query = ""

    var body: some View {
        NavigationSplitView {
            LibrarySidebar()
                .navigationSplitViewColumnWidth(min: 200, ideal: 240)
        } detail: {
            if !query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                SearchView(text: query) { show in
                    query = ""
                    model.selection = show
                }
                .navigationTitle("Search")
            } else if model.showingUpNext {
                UpNextView()
            } else if let show = model.selection {
                ShowView(show: show)
            } else {
                Text(model.library.shows.isEmpty ? "Add a show to begin." : "Choose a show.")
                    .foregroundStyle(.secondary)
            }
        }
        .searchable(text: $query, placement: .toolbar, prompt: "Search")
        .autocorrectionDisabled()
        // Choosing in the sidebar leaves the search; starting a search leaves
        // the selected episode.
        .onChange(of: model.selection) { query = "" }
        .onChange(of: model.showingUpNext) { query = "" }
        .onChange(of: query) { model.selectedEpisode = nil }
        .toolbar {
            ToolbarItemGroup(placement: .navigation) {
                AddMenu()
                Button("Refresh All", systemImage: "arrow.clockwise") {
                    model.library.refreshAll()
                }
                .help("Refresh every show")
                .disabled(model.library.shows.isEmpty || model.library.isRefreshingAll)
            }
        }
    }
}

/// The Episode menu: the selected episode's Up Next and played actions, with
/// ⌥⌘↑ and ⌥⌘↓ to move it in Up Next (contracts/screens.md § Actions).
private struct EpisodeMenu: View {
    @Environment(AppModel.self) private var model
    let episode: EpisodeItem?

    var body: some View {
        let library = model.library
        let id = episode?.episodeID
        let queued = id.flatMap { id in library.upNext.firstIndex { $0.episodeID == id } }
        Button("Play Next") { act { await library.playNext($0) } }
            .disabled(episode == nil)
        Button("Add to End") { act { await library.addToEnd($0) } }
            .disabled(episode == nil)
        Divider()
        Button("Move Up") { act { await library.moveUp($0) } }
            .keyboardShortcut(.upArrow, modifiers: [.command, .option])
            .disabled(queued == nil || queued == 0)
        Button("Move Down") { act { await library.moveDown($0) } }
            .keyboardShortcut(.downArrow, modifiers: [.command, .option])
            .disabled(queued == nil || queued == library.upNext.count - 1)
        Button("Remove from Up Next") { act { await library.removeFromUpNext($0) } }
            .disabled(queued == nil)
        Divider()
        if episode?.status == .played {
            Button("Mark as Unplayed") { act { await library.markUnplayed($0) } }
        } else {
            Button("Mark as Played") { act { await library.markPlayed($0) } }
                .disabled(episode == nil)
        }
    }

    private func act(_ action: @escaping @MainActor (EpisodeID) async -> Void) {
        guard let id = episode?.episodeID else { return }
        Task { await action(id) }
    }
}

/// The window's title is a show's name, so neither kora nor the system keeps
/// window state for the next launch (D1, research R11).
final class AppDelegate: NSObject, NSApplicationDelegate {
    func application(_ app: NSApplication, shouldSaveSecureApplicationState coder: NSCoder) -> Bool {
        false
    }

    func application(_ app: NSApplication, shouldRestoreSecureApplicationState coder: NSCoder)
        -> Bool
    {
        false
    }
}

/// Opts the hosting window out of state restoration.
private struct NotRestorable: NSViewRepresentable {
    func makeNSView(context: Context) -> NSView { WindowWatcher() }
    func updateNSView(_ view: NSView, context: Context) {}

    private final class WindowWatcher: NSView {
        override func viewDidMoveToWindow() {
            super.viewDidMoveToWindow()
            window?.isRestorable = false
        }
    }
}
