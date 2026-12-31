import KoraKit
import SwiftUI

/// The iPhone's Library screen: the search field, the notice, then shows by
/// title (D1, D2). While searching it lists the results instead (FR-032).
/// System components only.
struct LibraryView: View {
    @Environment(AppModel.self) private var app
    /// The search text, kept only by this screen while it shows.
    @State private var query = ""

    var body: some View {
        Group {
            if query.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                shows
            } else {
                SearchView(text: query) { app.selection = $0 }
            }
        }
        #if os(iOS)
        .searchable(text: $query, placement: .navigationBarDrawer(displayMode: .always),
                    prompt: "Search")
        .textInputAutocapitalization(.never)
        #else
        .searchable(text: $query, prompt: "Search")
        #endif
        .autocorrectionDisabled()
        .navigationTitle("Library")
        .toolbar {
            ToolbarItemGroup(placement: .primaryAction) {
                Menu {
                    Button("Refresh All", systemImage: "arrow.clockwise") {
                        app.library.refreshAll()
                    }
                    .disabled(app.library.shows.isEmpty || app.library.isRefreshingAll)
                    Button("Export Subscriptions…", systemImage: "square.and.arrow.up") {
                        app.showingExport = true
                    }
                    .disabled(app.library.shows.isEmpty)
                } label: {
                    Label("More", systemImage: "ellipsis.circle")
                }
                .accessibilityIdentifier("libraryMore")
                AddMenu()
            }
        }
    }

    private var shows: some View {
        let library = app.library
        return List {
            Section {
                NoticeBanner()
                LibraryLocationNotice()
                if library.failure != nil {
                    Text(LibraryMessages.unavailable)
                }
                #if DEBUG
                if let export = app.lastSyntheticExport {
                    Text(export).accessibilityIdentifier("syntheticExport")
                }
                #endif
            }
            RefreshStatus()
            if library.shows.isEmpty {
                Section {
                    EmptyLibrary()
                }
            } else {
                Section("Shows") {
                    ForEach(library.shows) { show in
                        NavigationLink(value: show.showID) {
                            ShowRow(show: show)
                        }
                    }
                }
            }
        }
        .refreshable {
            library.refreshAll()
            await library.waitForRefreshes()
        }
    }
}

/// The Mac's sidebar: Up Next, the shows, then the notice at the bottom (D1, D2).
struct LibrarySidebar: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        let library = app.library
        List(selection: selection) {
            Label("Up Next", systemImage: "list.bullet")
                .badge(library.upNext.count)
                .tag(SidebarItem.upNext)
            Section("Shows") {
                if library.shows.isEmpty {
                    EmptyLibrary()
                }
                ForEach(library.shows) { show in
                    ShowRow(show: show)
                        .tag(SidebarItem.show(show.showID))
                        .contextMenu { ShowActions(show: show.showID) }
                }
            }
        }
        .safeAreaInset(edge: .bottom) {
            VStack(alignment: .leading, spacing: 8) {
                NoticeBanner()
                RefreshStatus()
                if library.failure != nil {
                    Text(LibraryMessages.unavailable)
                        .font(.footnote)
                }
                LibraryLocationNotice()
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(12)
        }
        .navigationTitle("Library")
    }

    /// Up Next or the open show.
    private var selection: Binding<SidebarItem?> {
        Binding(get: {
            app.showingUpNext ? .upNext : app.selection.map(SidebarItem.show)
        }, set: { item in
            switch item {
            case .upNext:
                app.selection = nil
                app.showingUpNext = true
            case let .show(show):
                app.selection = show
            case nil:
                app.selection = nil
                app.showingUpNext = false
            }
        })
    }
}

/// What the Mac's sidebar lists: Up Next first, then the shows (D1).
enum SidebarItem: Hashable {
    case upNext
    case show(ShowID)
}

/// What the library says when it has no shows.
struct EmptyLibrary: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        VStack(spacing: 12) {
            Text("Your library is empty")
                .font(.title2.bold())
                .accessibilityAddTraits(.isHeader)
            Text("Add a show from its feed address.")
                .foregroundStyle(.secondary)
            Button("Add a Show") { app.showingAddShow = true }
                .buttonStyle(.borderedProminent)
        }
        .multilineTextAlignment(.center)
        .frame(maxWidth: .infinity)
        .padding(.vertical, 12)
    }
}

/// The **+** menu.
struct AddMenu: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        Menu {
            Button("Add a Show…", systemImage: "link") { app.showingAddShow = true }
            Button("Import Subscriptions…", systemImage: "square.and.arrow.down") {
                app.showingImport = true
            }
        } label: {
            Label("Add", systemImage: "plus")
        }
        .accessibilityIdentifier("addMenu")
    }
}

/// A show in the library: initials, title, and how its last refresh went.
struct ShowRow: View {
    @Environment(AppModel.self) private var app
    let show: ShowItem

    var body: some View {
        HStack(spacing: 12) {
            InitialsTile(title: show.title, size: 36)
            VStack(alignment: .leading, spacing: 2) {
                Text(show.title)
                if app.library.refreshing.contains(show.showID) {
                    Text("Refreshing…")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                } else if case .failed = show.lastRefresh {
                    Text("Couldn't refresh")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Refresh or remove one show: the show's **…** menu on iPhone, the toolbar and
/// context menu on Mac.
struct ShowActions: View {
    @Environment(AppModel.self) private var app
    let show: ShowID

    var body: some View {
        Button("Refresh", systemImage: "arrow.clockwise") { app.library.refresh(show) }
            .disabled(app.library.refreshing.contains(show))
        Button("Remove Show…", systemImage: "trash", role: .destructive) {
            app.confirmingRemoval = show
        }
    }
}

/// Progress of a refresh of several shows, with a stop control, then the
/// count of shows that failed, which opens their list (FR-015).
struct RefreshStatus: View {
    @Environment(AppModel.self) private var app
    @State private var showingFailures = false

    var body: some View {
        let library = app.library
        if let progress = library.progress {
            HStack {
                ProgressView(value: Double(progress.done), total: Double(max(progress.total, 1))) {
                    Text("Refreshing")
                } currentValueLabel: {
                    Text(LibraryMessages.progress(progress.done, of: progress.total))
                }
                .accessibilityElement(children: .combine)
                Button("Stop") { library.stopRefreshing() }
            }
        } else if !library.failedShowItems.isEmpty {
            Button(LibraryMessages.failedCount(library.failedShowItems.count)) {
                showingFailures = true
            }
            .koraSheet(isPresented: $showingFailures) {
                NavigationStack {
                    FailedRefreshes()
                }
            }
        }
    }
}

/// The shows a refresh couldn't update, each with its reason, and a retry.
struct FailedRefreshes: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let library = app.library
        List(library.failedShowItems) { show in
            VStack(alignment: .leading, spacing: 2) {
                Text(show.title)
                if let reason = show.failureMessage {
                    Text(reason)
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }
            .accessibilityElement(children: .combine)
        }
        .overlay {
            if library.failedShowItems.isEmpty {
                Text("Every show was refreshed.")
                    .foregroundStyle(.secondary)
            }
        }
        .navigationTitle("Couldn't Refresh")
        .toolbar {
            ToolbarItem(placement: .confirmationAction) {
                Button("Done", systemImage: "checkmark") { dismiss() }
            }
            ToolbarItem(placement: .primaryAction) {
                Button("Try Again", systemImage: "arrow.clockwise") {
                    library.retryFailed()
                    dismiss()
                }
                .disabled(library.failedShowItems.isEmpty || library.isRefreshingAll)
            }
        }
        #if os(macOS)
        .frame(minWidth: 360, minHeight: 240)
        #endif
    }
}

extension ShowItem {
    /// Why the last refresh failed, in spec 002's words; nil if it didn't.
    var failureMessage: String? {
        guard case let .failed(reason) = lastRefresh else { return nil }
        return LibraryMessages.refreshFailure(reason, wasInsecure: wasInsecure)
    }
}

/// The add sheet and the removal confirmation, shared by both apps.
struct LibraryPresentations: ViewModifier {
    @Environment(AppModel.self) private var app
    @Environment(\.scenePhase) private var scenePhase

    func body(content: Content) -> some View {
        @Bindable var app = app
        content
            .modifier(ImportPresentations())
            .modifier(ExportPresentations())
            .koraSheet(isPresented: $app.showingAddShow) {
                NavigationStack {
                    AddShowView()
                }
                #if os(macOS)
                .frame(minWidth: 420, minHeight: 360)
                #endif
            }
            .alert(removalTitle, isPresented: removing, presenting: app.confirmingRemoval) { show in
                Button("Remove", role: .destructive) { remove(show) }
                Button("Cancel", role: .cancel) {}
            } message: { _ in
                Text(LibraryMessages.removeMessage)
            }
            #if os(iOS)
            // The alert names a show, and no cover can sit above an alert:
            // it goes when the scene stops being active (FR-015).
            .onChange(of: scenePhase) { _, phase in
                if phase != .active { app.confirmingRemoval = nil }
            }
            #endif
    }

    private var removing: Binding<Bool> {
        Binding(get: { app.confirmingRemoval != nil },
                set: { if !$0 { app.confirmingRemoval = nil } })
    }

    private var removalTitle: String {
        let title = app.confirmingRemoval.flatMap { app.library.show($0)?.title } ?? "this show"
        return LibraryMessages.removeTitle(title)
    }

    private func remove(_ show: ShowID) {
        if app.selection == show { app.selection = nil }
        Task { _ = await app.library.remove(show) }
    }
}

extension View {
    func libraryPresentations() -> some View {
        modifier(LibraryPresentations())
    }
}
