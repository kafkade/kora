import KoraKit
import SwiftUI
import UniformTypeIdentifiers

/// An export's OPML text, for the system save dialog.
struct OPMLDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.opml] }
    let text: String

    init(text: String) {
        self.text = text
    }

    init(configuration: ReadConfiguration) throws {
        throw CocoaError(.fileReadUnsupportedScheme)
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: Data(text.utf8))
    }
}

/// Export (spec 004 Story 3): if any show's address is private, the choice
/// with **Leave Them Out** as the default; then the system save dialog with the
/// name `kora subscriptions.opml`. kora keeps no copy.
struct ExportPresentations: ViewModifier {
    @Environment(AppModel.self) private var app
    @State private var choosing = false
    @State private var document: OPMLDocument?
    @State private var failure: LibraryFailure?

    func body(content: Content) -> some View {
        content
            .onChange(of: app.showingExport) { _, showing in
                guard showing else { return }
                app.showingExport = false
                Task {
                    switch await app.library.privateExportTitles() {
                    case let .success(titles) where titles.isEmpty: await export(includePrivate: false)
                    case .success: choosing = true
                    case let .failure(problem): failure = problem
                    }
                }
            }
            .alert(LibraryMessages.exportTitle, isPresented: $choosing) {
                Button(LibraryMessages.leaveThemOut) {
                    Task { await export(includePrivate: false) }
                }
                .keyboardShortcut(.defaultAction)
                Button(LibraryMessages.includeThem) {
                    Task { await export(includePrivate: true) }
                }
                Button("Cancel", role: .cancel) {}
            } message: {
                Text(LibraryMessages.privateExportMessage)
            }
            // The dialog closes through the binding after saving, cancelling
            // or failing; each empties kora's temporary folder.
            .fileExporter(isPresented: Binding(get: { document != nil },
                                               set: { if !$0 { finishExport() } }),
                          document: document, contentType: .opml,
                          defaultFilename: SubscriptionFiles.exportName) { result in
                finishExport()
                if case .failure = result { failure = .fileUnreadable }
            }
            .alert("Couldn't export", isPresented: Binding(get: { failure != nil },
                                                          set: { if !$0 { failure = nil } }),
                   presenting: failure) { _ in
                Button("OK") { failure = nil }
            } message: { failure in
                Text(failure.message)
            }
    }

    private func finishExport() {
        document = nil
        TemporaryFiles.emptyOwnFolder()
    }

    private func export(includePrivate: Bool) async {
        switch await app.library.exportSubscriptions(includePrivate: includePrivate) {
        case let .success(text):
            if app.syntheticImport != nil {
                // Debug UI tests replace the save dialog with a label.
                app.lastSyntheticExport = includePrivate ? "Included private shows"
                    : "Left out private shows"
            } else {
                document = OPMLDocument(text: text)
            }
        case let .failure(problem):
            failure = problem
        }
    }
}
