import Foundation
import Observation

/// State shared by the iPhone and Mac apps. It holds nothing persistent: the
/// library is empty until the encrypted vault exists (#78, #82).
@MainActor
@Observable
public final class AppModel {
    @ObservationIgnored private let makeTransport: @MainActor () -> any FeedTransport

    /// `makeTransport` is called only when a preview starts, so launching the
    /// app makes no network request (FR-004).
    /// Whether the preview screen is showing (the Mac menu command sets it).
    public var showingPreview = false

    public init(makeTransport: @escaping @MainActor () -> any FeedTransport) {
        self.makeTransport = makeTransport
    }

    /// A preview model with a new transport; called when the preview screen opens.
    public func makePreviewModel() -> PreviewModel {
        PreviewModel(transport: makeTransport())
    }
}

extension AppModel {
    /// The apps' model with the real transport.
    public convenience init() {
        self.init(makeTransport: { FeedPreviewService() })
    }
}
