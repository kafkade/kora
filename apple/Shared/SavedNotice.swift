import KoraKit
import SwiftUI

/// The permanent notice that nothing is saved yet (D2, FR-008). It sits at the
/// top of Library on iPhone and at the bottom of the sidebar on Mac, and is
/// read by VoiceOver like any other text.
struct SavedNotice: View {
    var body: some View {
        Text(LibraryMessages.nothingIsSaved)
            .font(.footnote)
            .foregroundStyle(.secondary)
            .fixedSize(horizontal: false, vertical: true)
            .accessibilityIdentifier("savedNotice")
    }
}
