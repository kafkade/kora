import KafkadeProtection
import SwiftUI

extension View {
    /// On iPhone, shows `cover` instead of this view whenever its scene isn't
    /// active, so the app switcher shows no library content (spec 006 FR-015),
    /// through kafkade-core's `coverWhenInactive`. The Mac restores no window
    /// and needs none.
    @ViewBuilder
    public func coveredWhenInactive<Cover: View>(@ViewBuilder _ cover: @escaping () -> Cover)
        -> some View
    {
        #if os(iOS)
        coverWhenInactive(cover)
        #else
        self
        #endif
    }
}
