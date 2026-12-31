import KoraKit
import SwiftUI

/// The permanent notice that nothing is saved yet (D2, FR-008). It sits at the
/// top of Library on iPhone and at the bottom of the sidebar on Mac, and is
/// read by VoiceOver like any other text. On Library it links to an export,
/// the one way to keep a copy (spec 004 PR 3).
struct SavedNotice: View {
    @Environment(AppModel.self) private var app
    var showsExportLink = false

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            Text(LibraryMessages.nothingIsSaved)
                .font(.footnote)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)
                .accessibilityIdentifier("savedNotice")
            if showsExportLink, !app.library.shows.isEmpty {
                Button(LibraryMessages.exportLink) { app.showingExport = true }
                    .font(.footnote)
                    .buttonStyle(.borderless)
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
