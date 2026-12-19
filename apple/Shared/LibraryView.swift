import KoraKit
import SwiftUI

/// The library screen. It is always empty until kora can store shows in its
/// encrypted vault (#78, #82); it says so rather than implying otherwise
/// (FR-005). System components only: no app visual system is chosen yet.
struct LibraryView: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        @Bindable var app = app
        // A scroll view rather than ContentUnavailableView, so every line can
        // grow with Dynamic Type at accessibility sizes (FR-006).
        ScrollView {
            VStack(spacing: 16) {
                Text("Your library is empty")
                    .font(.title2.bold())
                    .accessibilityAddTraits(.isHeader)
                Text("Preview a show from its feed address. kora can't save shows yet, so nothing you do here is stored.")
                    .foregroundStyle(.secondary)
                // The system prominent style gives a full-size tap target.
                Button("Preview a show") { app.showingPreview = true }
                    .buttonStyle(.borderedProminent)
            }
            .multilineTextAlignment(.center)
            .padding(24)
            .frame(maxWidth: 520)
            .frame(maxWidth: .infinity)
        }
        .defaultScrollAnchor(.center)
        .navigationTitle("Library")
        .navigationDestination(isPresented: $app.showingPreview) {
            PreviewView()
        }
    }
}
