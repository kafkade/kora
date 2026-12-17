import KoraKit
import SwiftUI

@main
struct KoraApp: App {
    @State private var model = AppModel()

    var body: some Scene {
        WindowGroup {
            NavigationStack {
                LibraryView()
            }
            .environment(model)
        }
    }
}
