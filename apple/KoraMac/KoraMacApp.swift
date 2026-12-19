import KoraKit
import SwiftUI

@main
struct KoraMacApp: App {
    @State private var model = AppModel()

    var body: some Scene {
        // One main window with the standard app, Edit, Window and Help menus.
        Window("kora", id: "library") {
            NavigationStack {
                LibraryView()
            }
            .frame(minWidth: 480, minHeight: 360)
            .environment(model)
            .toolbar {
                ToolbarItem {
                    Button("Preview a Show") {
                        model.showingPreview = true
                    }
                    .help("Preview a show from its feed address")
                }
            }
        }
        .commands {
            CommandGroup(after: .newItem) {
                Button("Preview a Show…") { model.showingPreview = true }
                    .keyboardShortcut("p", modifiers: [.command, .shift])
            }
        }
    }
}
