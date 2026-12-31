import XCTest

/// Spec 004 Story 2: refresh one show or all of them, see failures with their
/// reasons, and retry (FR-011, FR-013 to FR-015, FR-034).
final class RefreshTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = launchWithSyntheticFeeds()
    }

    func testRefreshOneShow() throws {
        app.addSyntheticShow("alpha.xml", title: "KORA-UITEST Alpha Show")
        app.showRow("KORA-UITEST Alpha Show").tap()
        XCTAssertTrue(app.navigationBars["KORA-UITEST Alpha Show"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.text(containing: "KORA-UITEST Alpha New").exists)

        app.buttons["showMore"].tap()
        app.buttons["Refresh"].tap()
        // A new episode arrives; one the feed dropped stays, labelled.
        XCTAssertTrue(app.text(containing: "KORA-UITEST Alpha New").waitForExistence(timeout: 10))
        let dropped = app.text(containing: "KORA-UITEST Alpha Dropped")
        XCTAssertTrue(dropped.exists)
        XCTAssertTrue(dropped.label.contains("No longer in the feed"), dropped.label)
        // The episode with a position keeps it.
        XCTAssertTrue(app.text(containing: "KORA-UITEST Alpha Halfway").label
            .contains("In progress"))
        try app.audit()
    }

    func testRefreshAllWithFailuresAndRetry() throws {
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        app.addSyntheticShow("flaky.xml", title: "KORA-UITEST Flaky Show")

        app.buttons["libraryMore"].tap()
        app.buttons["Refresh All"].tap()
        let failures = app.buttons["1 show couldn't be refreshed"]
        XCTAssertTrue(failures.waitForExistence(timeout: 15))
        // A full Library: the location notice, a refresh failure and the
        // shows. Once the audit enlarges the text, the "Shows" header lands on
        // the screen's edge and is flagged as partly unsupported (spec 006 plan
        // Revision 6). Every other audit runs; Library's other audits keep
        // Dynamic Type, and quickstart check 8 covers the largest text.
        try app.audit(excluding: .dynamicType)

        failures.tap()
        let list = app.navigationBars["Couldn't Refresh"]
        XCTAssertTrue(list.waitForExistence(timeout: 5))
        let reason = app.text(containing: "The server returned an error (status 503).")
        XCTAssertTrue(reason.exists)
        XCTAssertTrue(reason.label.contains("KORA-UITEST Flaky Show"), reason.label)
        try app.audit()

        // The retry works; the failure count goes away.
        app.buttons["Try Again"].tap()
        XCTAssertTrue(app.showRow("KORA-UITEST Flaky Show").waitForExistence(timeout: 5))
        XCTAssertTrue(failures.waitForNonExistence(timeout: 15))
        XCTAssertFalse(app.text(containing: "Couldn't refresh").exists)
    }
}
