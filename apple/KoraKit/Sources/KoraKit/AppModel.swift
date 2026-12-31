import Foundation
import Observation

/// State shared by the iPhone and Mac apps. The library lives in memory only:
/// it is forgotten when kora closes, until the encrypted vault exists (#78,
/// #82).
@MainActor
@Observable
public final class AppModel {
    @ObservationIgnored private let makeTransport: @MainActor () -> any FeedTransport

    /// The listener's library.
    public let library: LibraryModel
    /// Whether the "Add a show" sheet is showing (menus and buttons set it).
    public var showingAddShow = false
    /// The open show: pushed on iPhone, the main area on Mac.
    public var selection: ShowID?
    /// The show whose removal is being confirmed.
    public var confirmingRemoval: ShowID?
    /// Whether the file picker for an import is showing (menus set it).
    public var showingImport = false
    /// Set by menus and the notice's link to start an export.
    public var showingExport = false
    /// Debug UI tests only: an OPML file that replaces the system file picker,
    /// and the last export, which replaces the save dialog (research R12).
    public internal(set) var syntheticImport: Data?
    public var lastSyntheticExport: String?

    /// `makeTransport` is called only when a preview or refresh starts, so
    /// launching the app makes no network request (FR-033).
    public init(makeTransport: @escaping @MainActor () -> any FeedTransport) {
        self.makeTransport = makeTransport
        library = LibraryModel(makeTransport: makeTransport)
    }

    init(makeTransport: @escaping @MainActor () -> any FeedTransport, library: LibraryModel) {
        self.makeTransport = makeTransport
        self.library = library
    }

    /// A preview model with a new transport; called when "Add a show" opens.
    public func makePreviewModel() -> PreviewModel {
        PreviewModel(transport: makeTransport(), library: library)
    }
}

extension AppModel {
    /// The apps' model with the real transport. A Debug build launched by the
    /// UI tests uses synthetic feeds instead (research R12).
    public convenience init() {
        #if DEBUG
        if let support = UITestSupport.fromLaunchArguments() {
            self.init(makeTransport: support.makeTransport,
                      library: LibraryModel(service: try? LibraryService(),
                                            makeTransport: support.makeTransport,
                                            adjustEpisodes: support.adjust))
            syntheticImport = UITestSupport.subscriptions
            return
        }
        #endif
        self.init(makeTransport: { FeedPreviewService() })
    }
}
