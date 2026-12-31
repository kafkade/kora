import Foundation
import KafkadeKeychain
import Observation

/// State shared by the iPhone and Mac apps. The library is kept encrypted on
/// this device: `start()` opens it through `LibraryVault` (spec 006).
@MainActor
@Observable
public final class AppModel {
    @ObservationIgnored private let makeTransport: @MainActor () -> any FeedTransport
    @ObservationIgnored private let vault: any LibraryOpening
    @ObservationIgnored private var started = false

    /// The listener's library.
    public let library: LibraryModel
    /// Whether the "Add a show" sheet is showing (menus and buttons set it).
    public var showingAddShow = false
    /// The open show: pushed on iPhone, the main area on Mac. Opening one
    /// leaves Up Next.
    public var selection: ShowID? {
        didSet {
            if selection != nil { showingUpNext = false }
            if selection != oldValue { selectedEpisode = nil }
        }
    }
    /// Up Next is showing: the second tab on iPhone, the first sidebar item on Mac.
    public var showingUpNext = false {
        didSet { if showingUpNext != oldValue { selectedEpisode = nil } }
    }
    /// The Mac's selected episode, which the Episode menu acts on. Cleared
    /// when the main area changes, so the menu never acts on one out of view.
    public var selectedEpisode: EpisodeID?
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
    /// Debug UI tests only: a write paused at the rendezvous (spec 006 T059).
    public internal(set) var writePaused = false

    /// `makeTransport` is called only when a preview or refresh starts, so
    /// launching the app makes no network request (FR-033). `vault` opens the
    /// library when `start()` is called.
    init(makeTransport: @escaping @MainActor () -> any FeedTransport,
         library: LibraryModel, vault: any LibraryOpening) {
        self.makeTransport = makeTransport
        self.library = library
        self.vault = vault
    }

    /// Opens the library, once; Try again opens it again through the same
    /// vault (spec 006 contracts/launch.md).
    public func start() async {
        guard !started else { return }
        started = true
        await library.open(with: vault)
    }

    /// A preview model with a new transport; called when "Add a show" opens.
    public func makePreviewModel() -> PreviewModel {
        PreviewModel(transport: makeTransport(), library: library)
    }
}

extension AppModel {
    /// The apps' model: the real transport and the device's library in
    /// `Application Support/kora/`. A Debug build launched by the UI tests uses
    /// synthetic feeds and the UI test fixture's library instead, emptied first
    /// only when the test asks (research R12; spec 006 data-model.md
    /// `UI test fixture`).
    public convenience init() {
        let accessGroup = LibraryItems.accessGroup()
        #if DEBUG
        if let support = UITestSupport.fromLaunchArguments() {
            let arguments = ProcessInfo.processInfo.arguments
            if arguments.contains(UITestFixture.resetArgument) {
                UITestFixture.reset(accessGroup: accessGroup)
            }
            if arguments.contains(UITestFixture.removeKeyArgument) {
                UITestFixture.removeKeyItem(accessGroup: accessGroup)
            }
            let vault: any LibraryOpening = UITestFixture.vault(accessGroup: accessGroup)
                ?? NoLibraryFolder()
            self.init(makeTransport: support.makeTransport,
                      library: LibraryModel(opening: support.makeTransport,
                                            adjustEpisodes: support.adjust),
                      vault: vault)
            if arguments.contains(UITestSupport.armPauseArgument) {
                syntheticImport = UITestSupport.pauseSubscriptions
                watchForPausedWrite()
            } else if arguments.contains(UITestSupport.largeLibraryArgument) {
                syntheticImport = UITestSupport.largeSubscriptions
            } else {
                syntheticImport = UITestSupport.subscriptions
            }
            return
        }
        #endif
        let makeTransport: @MainActor () -> any FeedTransport = { FeedPreviewService() }
        let vault: any LibraryOpening = LibraryLocation.applicationSupport().map {
            LibraryVault(location: $0, keychain: SystemKeychain(), accessGroup: accessGroup)
        } ?? NoLibraryFolder()
        self.init(makeTransport: makeTransport, library: LibraryModel(opening: makeTransport),
                  vault: vault)
    }
}

/// The system gave no `Application Support` folder: nothing can be opened or
/// made, so every launch fails without touching anything.
struct NoLibraryFolder: LibraryOpening {
    func open() async -> VaultOutcome { .failed(.refused(.failed)) }
    func dismissStartedAgain() async -> Bool { false }
}

#if DEBUG
extension AppModel {
    /// Shows the Debug label once a write pauses at the rendezvous. An error
    /// counts as not paused (contracts/library-boundary.md).
    func watchForPausedWrite() {
        Task { [weak self] in
            while let self, !self.writePaused {
                if (try? uiTestWritePaused()) == true {
                    self.writePaused = true
                    return
                }
                try? await Task.sleep(for: .milliseconds(200))
            }
        }
    }
}
#endif
