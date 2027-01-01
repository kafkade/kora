import KoraKit
import SwiftUI

@main
struct KoraApp: App {
    @State private var model = AppModel()

    init() {
        // Nothing from an earlier import or export stays behind (spec 004).
        TemporaryFiles.emptyOwnFolder()
    }

    var body: some Scene {
        WindowGroup {
            StartupGate {
                // Library, then Up Next (D1).
                TabView(selection: tab) {
                    NavigationStack(path: path) {
                        LibraryView()
                            .navigationDestination(for: ShowID.self) { show in
                                ShowView(show: show)
                            }
                    }
                    .tabItem { Label("Library", systemImage: "square.stack") }
                    .tag(false)
                    NavigationStack {
                        UpNextView()
                    }
                    .tabItem { Label("Up Next", systemImage: "list.bullet") }
                    .tag(true)
                }
            }
            .libraryPresentations()
            .koraCovered()
            .environment(model)
        }
    }

    /// Whether the Up Next tab is showing.
    private var tab: Binding<Bool> {
        Binding(get: { model.showingUpNext }, set: { model.showingUpNext = $0 })
    }

    /// The open show, pushed onto Library.
    private var path: Binding<[ShowID]> {
        Binding(get: { model.selection.map { [$0] } ?? [] },
                set: { model.selection = $0.last })
    }
}
