import KoraKit
import SwiftUI

/// Get help (Q5): what kora has and hasn't done, and a link to kora's wiki.
/// Nothing is sent unless the listener follows the link.
struct GetHelpView: View {
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        List {
            Section {
                ForEach(LibraryMessages.getHelp, id: \.self) { line in
                    Text(line)
                }
            }
            Section {
                Link(LibraryMessages.getHelpLinkTitle, destination: LibraryMessages.getHelpURL)
            } footer: {
                Text(LibraryMessages.getHelpLinkNote)
            }
        }
        .navigationTitle(LibraryMessages.getHelpTitle)
        .toolbar {
            ToolbarItem(placement: .confirmationAction) {
                Button("Done") { dismiss() }
            }
        }
        #if os(macOS)
        .frame(minWidth: 360, minHeight: 280)
        #endif
    }
}
