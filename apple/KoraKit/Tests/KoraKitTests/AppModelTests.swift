import Foundation
import Testing
@testable import KoraKit

/// FR-004 (spec 002) and FR-033 (spec 004): launching, which creates and opens
/// the encrypted library (spec 006), makes no network request. The only
/// networking is the preview and refresh transport, created on first use
/// (research R12).
@MainActor
@Test func launchMakesNoRequests() async {
    let factory = RecordingFactory()
    let device = VaultDevice()
    let model = AppModel(makeTransport: factory.make,
                         library: LibraryModel(opening: factory.make),
                         vault: device.vault())
    #expect(model.library.startup.phase == .opening)
    await model.start()
    #expect(model.library.startup.phase == .open)
    #expect(model.library.shows.isEmpty)
    #expect(model.library.failure == nil)
    #expect(model.library.progress == nil)
    #expect(factory.count == 0)
    // Starting again doesn't open a second time.
    await model.start()
    #expect(model.library.startup.phase == .open)
}

/// The Mac's Episode menu acts on the selected episode only while it is in
/// view: opening Up Next or another show clears it.
@MainActor
@Test func leavingAPlaceClearsTheSelectedEpisode() {
    let factory = RecordingFactory()
    let model = AppModel(makeTransport: factory.make,
                         library: LibraryModel(opening: factory.make),
                         vault: VaultDevice().vault())
    let show = ShowID(Data(repeating: 1, count: 16))
    let episode = EpisodeID(Data(repeating: 2, count: 16))

    model.selection = show
    model.selectedEpisode = episode
    model.selection = show
    #expect(model.selectedEpisode == episode)
    model.showingUpNext = true
    #expect(model.selection == show)
    #expect(model.selectedEpisode == nil)

    model.selectedEpisode = episode
    model.selection = ShowID(Data(repeating: 3, count: 16))
    #expect(!model.showingUpNext)
    #expect(model.selectedEpisode == nil)
}

@MainActor
final class RecordingFactory {
    private(set) var count = 0

    func make() -> any FeedTransport {
        count += 1
        return UnusedTransport()
    }
}

struct UnusedTransport: FeedTransport {
    func fetch(_ request: FeedRequest) async -> Result<Data, PreviewFailure> {
        Issue.record("the transport must not be used")
        return .failure(.internalFault)
    }
}
