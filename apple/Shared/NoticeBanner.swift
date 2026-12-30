import KoraKit
import SwiftUI

/// The notices opening the library left, each shown once until dismissed
/// (spec 006 contracts/refusals.md § Notices). They never block use.
struct NoticeBanner: View {
    @Environment(AppModel.self) private var app

    var body: some View {
        ForEach(app.library.startup.notices, id: \.self) { notice in
            HStack(alignment: .top, spacing: 8) {
                Text(LibraryMessages.notice(notice))
                    .font(.footnote)
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: .infinity, alignment: .leading)
                Button("Dismiss", systemImage: "xmark") {
                    Task { await app.library.dismiss(notice) }
                }
                .labelStyle(.iconOnly)
                .buttonStyle(.borderless)
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("startupNotice")
        }
    }
}
