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
                NavigationStack(path: path) {
                    LibraryView()
                        .navigationDestination(for: ShowID.self) { show in
                            ShowView(show: show)
                        }
                }
            }
            .libraryPresentations()
            .koraCovered()
            .environment(model)
        }
    }

    /// The open show, pushed onto Library.
    private var path: Binding<[ShowID]> {
        Binding(get: { model.selection.map { [$0] } ?? [] },
                set: { model.selection = $0.last })
    }
}
