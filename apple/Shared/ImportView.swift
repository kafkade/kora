import KoraKit
import SwiftUI
import UniformTypeIdentifiers

extension UTType {
    /// OPML subscription lists. Not a system type; declared by extension.
    static let opml = UTType(filenameExtension: "opml", conformingTo: .xml) ?? .xml
}

/// A chosen file, read into memory, and what importing it would do.
struct PendingImport: Identifiable {
    let id = UUID()
    let data: Data
    let summary: ImportSummary
}

/// Import (spec 004 Story 3): the system file picker for OPML and XML files,
/// then a summary sheet; nothing changes until the listener confirms.
struct ImportPresentations: ViewModifier {
    @Environment(AppModel.self) private var app
    @State private var pending: PendingImport?
    @State private var failure: LibraryFailure?

    func body(content: Content) -> some View {
        @Bindable var app = app
        content
            .fileImporter(isPresented: picker, allowedContentTypes: [.opml, .xml]) { result in
                guard case let .success(file) = result else { return }
                let access = file.startAccessingSecurityScopedResource()
                let read = SubscriptionFiles.read(file)
                if access { file.stopAccessingSecurityScopedResource() }
                TemporaryFiles.emptyOwnFolder()
                summarize(read)
            }
            .onChange(of: app.showingImport) { _, showing in
                // Debug UI tests replace the picker with a synthetic file.
                guard showing, let synthetic = app.syntheticImport else { return }
                app.showingImport = false
                summarize(.success(synthetic))
            }
            .koraSheet(isPresented: Binding(get: { pending != nil },
                                            set: { if !$0 { pending = nil } })) {
                if let pending {
                    NavigationStack {
                        ImportSummaryView(summary: pending.summary) {
                            self.pending = nil
                            Task { _ = await app.library.importShows(pending.data) }
                        } cancel: {
                            self.pending = nil
                        }
                    }
                    #if os(macOS)
                    .frame(minWidth: 420, minHeight: 420)
                    #endif
                }
            }
            .alert("Couldn't import", isPresented: Binding(get: { failure != nil },
                                                          set: { if !$0 { failure = nil } }),
                   presenting: failure) { _ in
                Button("OK") { failure = nil }
            } message: { failure in
                Text(failure.message)
            }
    }

    private var picker: Binding<Bool> {
        Binding(get: { app.showingImport && app.syntheticImport == nil },
                set: { app.showingImport = $0 })
    }

    private func summarize(_ read: Result<Data, LibraryFailure>) {
        switch read {
        case let .success(data):
            Task {
                switch await app.library.importSummary(data) {
                case let .success(summary): pending = PendingImport(data: data, summary: summary)
                case let .failure(problem): failure = problem
                }
            }
        case let .failure(problem):
            failure = problem
        }
    }
}

/// What importing a file would do: counts, titles and reasons, and the notice
/// before the listener confirms.
struct ImportSummaryView: View {
    let summary: ImportSummary
    let confirm: () -> Void
    let cancel: () -> Void

    var body: some View {
        List {
            Section {
                Text(LibraryMessages.newShows(summary.new.count))
                    .font(.headline)
                if !summary.alreadyPresent.isEmpty {
                    Text(LibraryMessages.alreadyPresent(summary.alreadyPresent.count))
                }
                if !summary.skipped.isEmpty {
                    Text(LibraryMessages.skipped(summary.skipped.count))
                }
            } footer: {
                Text(LibraryMessages.importNotice)
                    .accessibilityIdentifier("importNotice")
            }
            if !summary.new.isEmpty {
                Section("New") {
                    ForEach(summary.new, id: \.position) { entry in Text(entry.title) }
                }
            }
            if !summary.alreadyPresent.isEmpty {
                Section("Already in your library") {
                    ForEach(summary.alreadyPresent, id: \.position) { entry in Text(entry.title) }
                }
            }
            if !summary.skipped.isEmpty {
                Section("Can't be imported") {
                    ForEach(summary.skipped, id: \.entry.position) { skipped in
                        // One text, so VoiceOver reads the title with its reason.
                        Text(skipped.entry.title.isEmpty ? "Untitled" : skipped.entry.title)
                            + Text("\n")
                            + Text(LibraryMessages.skipReason(skipped.reason))
                            .font(.subheadline)
                            .foregroundStyle(.secondary)
                    }
                }
            }
        }
        .accessibilityIdentifier("importSummary")
        .navigationTitle(LibraryMessages.importTitle)
        .toolbar {
            // Symbols rather than text, as on Add Show: navigation bar text
            // doesn't grow with Dynamic Type.
            ToolbarItem(placement: .cancellationAction) {
                Button("Cancel", systemImage: "xmark", action: cancel)
            }
            ToolbarItem(placement: .confirmationAction) {
                Button(LibraryMessages.importAction(summary.new.count), systemImage: "checkmark",
                       action: confirm)
                    .disabled(summary.new.isEmpty)
                    .accessibilityIdentifier("confirmImport")
            }
        }
    }
}
