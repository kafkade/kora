import SwiftUI

/// What the iPhone's app switcher shows instead of kora's content (FR-015):
/// the name, in system type, and nothing from the library.
struct KoraCover: View {
    var body: some View {
        Text("kora")
            .font(.largeTitle.weight(.semibold))
            .foregroundStyle(.secondary)
            .accessibilityIdentifier("koraCover")
    }
}
