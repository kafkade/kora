import KoraKit
import SwiftUI

/// The library's screens once it is open; until then, where opening it has got
/// to (spec 006 data-model.md `StartupState`): opening, waiting for the device
/// to unlock, or why kora has no library open, with only the actions its
/// category allows (contracts/refusals.md, D3 A).
struct StartupGate<Content: View>: View {
    @Environment(AppModel.self) private var app
    @ViewBuilder let content: () -> Content

    var body: some View {
        Group {
            switch app.library.startup.phase {
            case .open:
                content()
            case .opening:
                ProgressView(LibraryMessages.opening)
                    .accessibilityIdentifier("opening")
            case .waitingForUnlock:
                VStack(spacing: 16) {
                    Text(LibraryMessages.waitingForUnlock)
                        .multilineTextAlignment(.center)
                        .fixedSize(horizontal: false, vertical: true)
                    Button("Try Again") { Task { await app.library.tryAgain() } }
                }
                .padding()
                .accessibilityIdentifier("waitingForUnlock")
            case let .failed(failure):
                RefusalView(failure: failure) {
                    Task { await app.library.tryAgain() }
                }
                .accessibilityIdentifier("refusal")
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        #if DEBUG
        .overlay(alignment: .bottom) {
            // The UI tests' stopped write (spec 006 T059).
            if app.writePaused {
                Text("Write paused").accessibilityIdentifier("writePaused")
            }
        }
        #endif
        .task { await app.start() }
    }
}
