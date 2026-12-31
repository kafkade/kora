import XCTest

/// Spec 006 Story 2: kora stopped in the middle of a write keeps everything
/// saved before it, repairs the unfinished write only once its key is confirmed,
/// and says so (FR-006, FR-007; research R27, R31, R44).
///
/// An ordered sequence, one test per run, that `scripts/apple.py` drives and
/// checks between steps (the database changed on disk, the journal isn't
/// empty, kora has exited); the ordinary UI run skips it. Each test skips
/// itself unless the runner sets `KORA_INTERRUPTIONS`
/// (`TEST_RUNNER_KORA_INTERRUPTIONS=1`).
///
/// Refresh: `testBaseline`, `testRefreshPausesInWrite`, `testRecoverAfterPause`.
/// Import: `testImportBaseline`, `testImportPausesInWrite`,
/// `testRecoverAfterImportPause`.
final class InterruptionTests: XCTestCase {
    private static let pauseShow = "KORA-UITEST-PAUSE"
    private static let repaired = "kora stopped while saving last time."

    override func setUpWithError() throws {
        continueAfterFailure = false
        try XCTSkipUnless(ProcessInfo.processInfo.environment["KORA_INTERRUPTIONS"] == "1",
                          "run in order by scripts/apple.py")
    }

    // MARK: Refresh

    func testBaseline() {
        let app = launchWithSyntheticFeeds()
        app.addSyntheticShow("pause.xml", title: Self.pauseShow)
        app.terminate()
    }

    func testRefreshPausesInWrite() {
        let app = launchArmed()
        app.showRow(Self.pauseShow).tap()
        XCTAssertTrue(app.navigationBars[Self.pauseShow].waitForExistence(timeout: 10))
        app.buttons["showMore"].tap()
        app.buttons["Refresh"].tap()
        stopWhilePaused(app)
    }

    func testRecoverAfterPause() {
        let app = launchWithSyntheticFeeds(reset: false, offline: true)
        expectRepaired(app)
        XCTAssertEqual(showRows(app), [Self.pauseShow])
        app.showRow(Self.pauseShow).tap()
        XCTAssertTrue(app.text(containing: "KORA-UITEST PAUSE Before").waitForExistence(timeout: 10))
        // The refresh would have changed the description and added this
        // episode; it was never committed.
        XCTAssertFalse(app.text(containing: "KORA-UITEST PAUSE After").exists)
        XCTAssertFalse(app.text(containing: "refreshed").exists)
        XCTAssertTrue(app.text(containing: "KORA-UITEST PAUSE description.").exists)
        let before = app.text(containing: "KORA-UITEST PAUSE Before").label
        XCTAssertTrue(before.contains("Unplayed"), before)
    }

    // MARK: Import

    func testImportBaseline() {
        let app = launchWithSyntheticFeeds()
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        app.terminate()
    }

    func testImportPausesInWrite() {
        let app = launchArmed()
        XCTAssertTrue(app.showRow("KORA-UITEST Beta Show").waitForExistence(timeout: 10))
        app.buttons["addMenu"].tap()
        app.buttons["Import Subscriptions…"].tap()
        XCTAssertTrue(app.staticTexts["1 new show"].waitForExistence(timeout: 10))
        app.buttons["confirmImport"].tap()
        stopWhilePaused(app)
    }

    func testRecoverAfterImportPause() {
        let app = launchWithSyntheticFeeds(reset: false, offline: true)
        expectRepaired(app)
        XCTAssertEqual(showRows(app), ["KORA-UITEST Beta Show"])
    }

    // MARK: Helpers

    private func launchArmed() -> XCUIApplication {
        launchWithSyntheticFeeds(reset: false, arguments: ["--kora-ui-test-arm-pause"])
    }

    /// Waits for the write to pause inside its transaction, then stops kora
    /// there, as a crash or a force quit would.
    private func stopWhilePaused(_ app: XCUIApplication) {
        XCTAssertTrue(app.staticTexts["writePaused"].waitForExistence(timeout: 30))
        app.terminate()
        XCTAssertTrue(app.wait(for: .notRunning, timeout: 10))
    }

    /// The notice that an unfinished write was rolled back (FR-007).
    private func expectRepaired(_ app: XCUIApplication) {
        XCTAssertTrue(app.text(containing: Self.repaired).waitForExistence(timeout: 15),
                      "the repaired-write notice")
    }

    /// The titles of the shows in Library, in order.
    private func showRows(_ app: XCUIApplication) -> [String] {
        XCTAssertTrue(app.staticTexts["libraryLocation"].waitForExistence(timeout: 10))
        return app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "KORA-UITEST"))
            .allElementsBoundByIndex.map { element in
                let label = element.label
                return label.components(separatedBy: ",").first ?? label
            }
    }
}
