import KoraKit
import SwiftUI

/// Where the library lives, on the Library screen until backups (#84) exist,
/// with the way to keep a copy meanwhile (spec 006 FR-005, contracts/refusals.md
/// § Notices). It sits at the top of Library on iPhone and at the bottom of the
/// sidebar on Mac, and is read by VoiceOver like any other text.
struct LibraryLocationNotice: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(LibraryMessages.libraryLocation)
                .font(.footnote)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityIdentifier("libraryLocation")
            // The export sentence is the link, once there is something to export.
            if app.library.shows.isEmpty {
                Text(LibraryMessages.keepACopy)
                    .font(.footnote)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                    .accessibilityIdentifier("keepACopy")
            } else {
                Button(LibraryMessages.keepACopy) { app.showingExport = true }
                    .font(.footnote)
                    .buttonStyle(.borderless)
                    .multilineTextAlignment(.leading)
                    #if os(iOS)
                    // A touch target of at least 44 points.
                    .frame(minHeight: 44, alignment: .leading)
                    .contentShape(Rectangle())
                    #endif
                    .accessibilityIdentifier("exportLink")
            }
        }
    }
}
