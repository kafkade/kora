import KoraKit
import SwiftUI

extension View {
    /// Every sheet in kora. On iPhone, the scene's one cover sits above it
    /// (`koraCovered`), so a sheet needs no cover of its own (spec 008 FR-011).
    func koraSheet<Content: View>(isPresented: Binding<Bool>,
                                  @ViewBuilder content: @escaping () -> Content) -> some View
    {
        sheet(isPresented: isPresented, content: content)
    }

    /// Covers this scene with `KoraCover` while it isn't active (iPhone),
    /// above every sheet and alert. Apply once, to the scene's root.
    func koraCovered() -> some View {
        coversSceneWhenInactive { KoraCover() }
    }
}
