import KoraKit
import SwiftUI

/// "Add a show" (Story 1): preview a show from its feed address, then add it
/// from the bytes already retrieved (FR-001). An address already in the library
/// is recognized before anything is retrieved (FR-002). The notice says nothing
/// is saved before the listener confirms (FR-008). System components only.
struct AddShowView: View {
    @Environment(AppModel.self) private var app
    @Environment(\.dismiss) private var dismiss
    @State private var model: PreviewModel?
    @State private var address = ""
    @State private var adding = false
    @State private var failure: LibraryFailure?
    @FocusState private var addressFocused: Bool

    var body: some View {
        Form {
            Section {
                // Vertical, so a long address wraps instead of being clipped
                // at large text sizes; Return still previews.
                TextField("Feed address", text: $address, prompt: Text("https://"),
                          axis: .vertical)
                    .accessibilityIdentifier("feedAddress")
                    .textContentType(.URL)
                    .autocorrectionDisabled()
                    #if os(iOS)
                    .keyboardType(.URL)
                    .textInputAutocapitalization(.never)
                    #endif
                    .focused($addressFocused)
                    .onSubmit(submit)
                    .onChange(of: address) { _, typed in
                        guard typed.contains(where: \.isNewline) else { return }
                        address = typed.filter { !$0.isNewline }
                        submit()
                    }
                Button("Preview", action: submit)
            } footer: {
                SavedNotice()
            }
            if let model {
                result(model.state)
            }
        }
        .formStyle(.grouped)
        .navigationTitle("Add a Show")
        #if os(iOS)
        .navigationBarTitleDisplayMode(.inline)
        #endif
        .toolbar {
            // Symbols rather than text: navigation bar text doesn't grow with
            // Dynamic Type, and the accessibility audit says so.
            ToolbarItem(placement: .cancellationAction) {
                Button("Cancel", systemImage: "xmark") { dismiss() }
            }
            ToolbarItem(placement: .confirmationAction) {
                if case let .alreadyInLibrary(show) = model?.state {
                    Button("Open", systemImage: "arrow.forward") { open(show) }
                        .accessibilityIdentifier("openExisting")
                } else {
                    Button("Add", systemImage: "checkmark", action: add)
                        .disabled(!canAdd)
                        .accessibilityIdentifier("confirmAdd")
                }
            }
        }
        .alert("Couldn't add the show", isPresented: .constant(failure != nil),
               presenting: failure) { _ in
            Button("OK") { failure = nil }
        } message: { failure in
            Text(failure.message)
        }
        .onAppear {
            if model == nil {
                model = app.makePreviewModel()
            }
            addressFocused = true
        }
        .onDisappear { model?.cancel() }
    }

    private var canAdd: Bool {
        guard !adding, case .loaded = model?.state else { return false }
        return true
    }

    @ViewBuilder
    private func result(_ state: PreviewModel.State) -> some View {
        switch state {
        case .idle:
            EmptyView()
        case .checking, .loading:
            Section {
                ProgressView("Loading the feed…")
            }
        case let .failed(failure):
            Section {
                Text(failure.message)
            }
        case let .alreadyInLibrary(show):
            Section {
                // Open, in the toolbar, goes to it.
                Text("This show is already in your library.")
            }
        case let .loaded(preview):
            Section {
                if preview.episodes.isEmpty {
                    Text("This feed has no audio episodes.")
                }
                ForEach(Array(preview.episodes.enumerated()), id: \.offset) { _, episode in
                    PreviewEpisodeRow(episode: episode)
                }
            } header: {
                Text(preview.title.isEmpty ? "Untitled show" : preview.title)
            }
        }
    }

    private func submit() {
        model?.submit(address: address)
    }

    private func add() {
        guard let model, canAdd else { return }
        adding = true
        Task {
            let result = await model.add()
            adding = false
            switch result {
            case let .success(show): open(show)
            case let .failure(error): failure = error
            }
        }
    }

    private func open(_ show: ShowID) {
        app.selection = show
        dismiss()
    }
}

private struct PreviewEpisodeRow: View {
    let episode: EpisodePreview

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(episode.title.isEmpty ? "Untitled episode" : episode.title)
            let details = EpisodeRow.details(published: episode.publishedUtcSecs,
                                             duration: episode.durationSecs)
            if !details.isEmpty {
                Text(details)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
        }
        .accessibilityElement(children: .combine)
    }
}
