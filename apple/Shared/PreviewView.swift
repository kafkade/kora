import KoraKit
import SwiftUI

/// Preview a show from its feed address (Story 4). System components only.
/// Nothing shown here is stored; the screen says so (FR-022).
struct PreviewView: View {
    @Environment(AppModel.self) private var app
    @State private var model: PreviewModel?
    @State private var address = ""
    @FocusState private var addressFocused: Bool

    var body: some View {
        Form {
            Section {
                TextField("Feed address", text: $address, prompt: Text("https://"))
                    .accessibilityIdentifier("feedAddress")
                    .textContentType(.URL)
                    .autocorrectionDisabled()
                    #if os(iOS)
                    .keyboardType(.URL)
                    .textInputAutocapitalization(.never)
                    #endif
                    .focused($addressFocused)
                    .onSubmit(submit)
                Button("Preview", action: submit)
            } footer: {
                Text("Previews aren't saved.")
            }
            if let model {
                PreviewResult(state: model.state)
            }
        }
        .formStyle(.grouped)
        .navigationTitle("Preview a show")
        .onAppear {
            if model == nil {
                model = app.makePreviewModel()
            }
            addressFocused = true
        }
        .onDisappear { model?.cancel() }
    }

    private func submit() {
        model?.submit(address: address)
    }
}

private struct PreviewResult: View {
    let state: PreviewModel.State

    var body: some View {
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
        case let .loaded(preview):
            Section {
                if preview.episodes.isEmpty {
                    Text("This feed has no audio episodes.")
                }
                ForEach(Array(preview.episodes.enumerated()), id: \.offset) { _, episode in
                    EpisodeRow(episode: episode)
                }
            } header: {
                Text(preview.title.isEmpty ? "Untitled show" : preview.title)
            }
        }
    }
}

private struct EpisodeRow: View {
    let episode: EpisodePreview

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(episode.title.isEmpty ? "Untitled episode" : episode.title)
            if !details.isEmpty {
                Text(details)
                    .font(.subheadline)
                    .foregroundStyle(.secondary)
            }
        }
        .accessibilityElement(children: .combine)
    }

    /// Date and duration in the device's locale and time zone.
    private var details: String {
        var parts: [String] = []
        if let published = episode.publishedUtcSecs {
            parts.append(Date(timeIntervalSince1970: TimeInterval(published))
                .formatted(date: .abbreviated, time: .omitted))
        }
        if let seconds = episode.durationSecs {
            parts.append(Duration.seconds(Int64(clamping: seconds))
                .formatted(.units(allowed: [.hours, .minutes, .seconds], width: .abbreviated,
                                  maximumUnitCount: 2)))
        }
        return parts.joined(separator: " · ")
    }
}
