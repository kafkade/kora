import SwiftUI

/// A show's initials in a neutral tile, in place of publisher artwork (D9).
/// Decorative: the show's title is always next to it. It grows with Dynamic
/// Type.
struct InitialsTile: View {
    let title: String
    @ScaledMetric private var size: CGFloat

    init(title: String, size: CGFloat = 44) {
        self.title = title
        _size = ScaledMetric(wrappedValue: size, relativeTo: .body)
    }

    var body: some View {
        RoundedRectangle(cornerRadius: size / 5, style: .continuous)
            .fill(.quaternary)
            .frame(width: size, height: size)
            .overlay {
                Text(initials)
                    .font(size > 48 ? .title2.weight(.semibold) : .headline)
                    .foregroundStyle(.secondary)
                    .minimumScaleFactor(0.5)
                    .accessibilityHidden(true)
            }
            .accessibilityHidden(true)
    }

    /// The first letter of the first two words, or "?" for an empty title.
    private var initials: String {
        let letters = title.split(whereSeparator: \.isWhitespace).prefix(2)
            .compactMap { $0.first(where: \.isLetter) ?? $0.first }
        return letters.isEmpty ? "?" : String(letters).uppercased()
    }
}
