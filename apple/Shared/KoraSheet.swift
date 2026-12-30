import KoraKit
import SwiftUI

extension View {
    /// Every sheet in kora. On iPhone its content is covered while the scene
    /// isn't active, as the root is (FR-015). `scripts/apple.py` rejects a raw
    /// `.sheet` or `.fullScreenCover` anywhere else in apple/Shared.
    func koraSheet<Content: View>(isPresented: Binding<Bool>,
                                  @ViewBuilder content: @escaping () -> Content) -> some View
    {
        sheet(isPresented: isPresented) {
            content().koraCovered()
        }
    }

    /// Covers this view with `KoraCover` while the scene isn't active (iPhone).
    func koraCovered() -> some View {
        coveredWhenInactive { KoraCover() }
    }
}
