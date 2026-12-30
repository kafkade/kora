import KoraKit
import SwiftUI

/// Why kora has no library open, in its own words, with only the actions its
/// category allows: Get help always, Try again where trying again can change
/// the result, and nothing else (spec 006 contracts/refusals.md, D3 A).
struct RefusalView: View {
    let failure: StartupFailure
    let tryAgain: () -> Void
    @State private var showingHelp = false

    var body: some View {
        let message = LibraryMessages.startup(failure)
        VStack(spacing: 16) {
            Text(message.title)
                .font(.title2.bold())
                .accessibilityAddTraits(.isHeader)
            Text(message.body)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
            if message.offersTryAgain {
                Button("Try Again", action: tryAgain)
                    .buttonStyle(.borderedProminent)
            }
            Button(LibraryMessages.getHelpTitle) { showingHelp = true }
        }
        .multilineTextAlignment(.center)
        .padding()
        .frame(maxWidth: 480)
        .koraSheet(isPresented: $showingHelp) {
            NavigationStack {
                GetHelpView()
            }
        }
    }
}
