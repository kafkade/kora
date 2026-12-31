import XCTest

/// Spec 006 Story 1: the library is kept, encrypted, on this device. Each test
/// empties the UI test fixture once, in setUp; every relaunch keeps it
/// (FR-003 to FR-005).
final class PersistenceTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = launchWithSyntheticFeeds()
    }

    /// Ends this run of kora and starts it again with the same library, with
    /// every feed offline, so what appears comes from the saved library.
    private func relaunchOffline() {
        app.terminate()
        app = launchWithSyntheticFeeds(reset: false, offline: true)
    }

    func testLibrarySurvivesRelaunch() throws {
        app.addSyntheticShow("alpha.xml", title: "KORA-UITEST Alpha Show")
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        // A refresh adds an episode and marks one the feed dropped.
        app.showRow("KORA-UITEST Alpha Show").tap()
        let alpha = app.navigationBars["KORA-UITEST Alpha Show"]
        XCTAssertTrue(alpha.waitForExistence(timeout: 5))
        app.buttons["showMore"].tap()
        app.buttons["Refresh"].tap()
        XCTAssertTrue(app.text(containing: "KORA-UITEST Alpha New").waitForExistence(timeout: 10))
        let before = episodeLabels("KORA-UITEST Alpha")
        XCTAssertTrue(before.contains { $0.contains("KORA-UITEST Alpha Dropped") }, "\(before)")

        relaunchOffline()
        XCTAssertTrue(app.showRow("KORA-UITEST Alpha Show").waitForExistence(timeout: 10))
        XCTAssertTrue(app.showRow("KORA-UITEST Beta Show").exists)
        XCTAssertEqual(app.buttons.matching(
            NSPredicate(format: "label BEGINSWITH %@", "KORA-UITEST")).count, 2)
        app.showRow("KORA-UITEST Alpha Show").tap()
        XCTAssertTrue(alpha.waitForExistence(timeout: 5))
        XCTAssertTrue(app.text(containing: "KORA-UITEST Alpha New").waitForExistence(timeout: 5))
        XCTAssertEqual(episodeLabels("KORA-UITEST Alpha"), before)
        XCTAssertTrue(app.text(containing: "KORA-UITEST Alpha Dropped").label
            .contains("No longer in the feed"))
        try app.audit()
    }

    func testRemovedShowStaysRemoved() throws {
        app.addSyntheticShow("alpha.xml", title: "KORA-UITEST Alpha Show")
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        app.showRow("KORA-UITEST Beta Show").tap()
        XCTAssertTrue(app.navigationBars["KORA-UITEST Beta Show"].waitForExistence(timeout: 5))
        app.buttons["showMore"].tap()
        app.buttons["Remove Show…"].tap()
        let alert = app.alerts["Remove KORA-UITEST Beta Show?"]
        XCTAssertTrue(alert.waitForExistence(timeout: 5))
        alert.buttons["Remove"].tap()
        XCTAssertTrue(app.showRow("KORA-UITEST Alpha Show").waitForExistence(timeout: 10))
        XCTAssertFalse(app.showRow("KORA-UITEST Beta Show").exists)

        relaunchOffline()
        XCTAssertTrue(app.showRow("KORA-UITEST Alpha Show").waitForExistence(timeout: 10))
        XCTAssertFalse(app.showRow("KORA-UITEST Beta Show").exists)
    }

    func testLibraryLivesOnThisDevice() throws {
        let location = app.staticTexts["libraryLocation"]
        XCTAssertTrue(location.waitForExistence(timeout: 10))
        XCTAssertEqual(location.label,
                       "Your library is kept only on this iPhone. Backups come later.")
        // The export sentence, which becomes the link once there is something
        // to export.
        let keepACopy = "Until then, export your subscriptions to keep a copy."
        XCTAssertEqual(app.staticTexts["keepACopy"].label, keepACopy)
        XCTAssertFalse(app.buttons["exportLink"].exists)
        XCTAssertFalse(app.text(containing: "Nothing is saved").exists)

        app.openAddShow()
        XCTAssertFalse(app.text(containing: "Nothing is saved").exists)
        app.buttons["Cancel"].tap()
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        XCTAssertTrue(location.exists)
        XCTAssertEqual(app.buttons["exportLink"].label, keepACopy)
        try app.audit()
    }

    /// The labels of the open show's texts that start with `prefix`: its title,
    /// description and episodes, each episode with its state in words.
    private func episodeLabels(_ prefix: String) -> [String] {
        app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH %@", prefix))
            .allElementsBoundByIndex.map { $0.label }
    }
}
