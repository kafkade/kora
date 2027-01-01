import KafkadeProtection
import SwiftUI

extension View {
    /// On iPhone, keeps one window above everything in this view's scene,
    /// sheets and alerts included, that shows `cover` whenever the scene isn't
    /// active, so the app switcher shows no library content (spec 006 FR-015,
    /// spec 008 FR-011), through kafkade-core's `coverScenesWhenInactive`.
    /// Apply it once, to the scene's root. The Mac restores no window and needs
    /// none.
    @ViewBuilder
    public func coversSceneWhenInactive<Cover: View>(@ViewBuilder _ cover: @escaping () -> Cover)
        -> some View
    {
        #if os(iOS)
        coverScenesWhenInactive(cover)
        #else
        self
        #endif
    }
}
