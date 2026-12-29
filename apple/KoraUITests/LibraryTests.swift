import XCTest

/// Spec 004 Story 1: add a show from its preview, browse it, remove it, and see
/// that nothing is saved (FR-001, FR-002, FR-005, FR-006, FR-008, FR-034).
final class LibraryTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = launchWithSyntheticFeeds()
    }

    func testAddShowFromPreview() throws {
        XCTAssertTrue(app.staticTexts["Your library is empty"].waitForExistence(timeout: 10))
        try app.audit()

        app.openAddShow()
        app.preview("https://kora-ui-test.invalid/alpha.xml")
        XCTAssertTrue(app.staticTexts["KORA-UITEST Alpha Show"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.text(containing: "KORA-UITEST Alpha Halfway").exists)
        try app.audit()
        app.buttons["confirmAdd"].tap()

        // The show opens, with its episodes newest first and their state in words.
        let show = app.navigationBars["KORA-UITEST Alpha Show"]
        XCTAssertTrue(show.waitForExistence(timeout: 10))
        XCTAssertTrue(app.text(containing: "KORA-UITEST Alpha description").exists)
        let halfway = app.text(containing: "KORA-UITEST Alpha Halfway")
        let first = app.text(containing: "KORA-UITEST Alpha First")
        XCTAssertTrue(halfway.waitForExistence(timeout: 5))
        XCTAssertLessThan(halfway.frame.minY, first.frame.minY)
        XCTAssertTrue(app.text(containing: "In progress").exists)
        XCTAssertTrue(app.text(containing: "Unplayed").exists)
        try app.audit()

        show.buttons["Library"].tap()
        XCTAssertTrue(app.showRow("KORA-UITEST Alpha Show").waitForExistence(timeout: 5))
        try app.audit()

        // An equivalent address is already there; nothing is retrieved or added.
        app.openAddShow()
        app.preview("http://kora-ui-test.invalid/alpha.xml/")
        XCTAssertTrue(app.staticTexts["This show is already in your library."]
            .waitForExistence(timeout: 10))
        try app.audit()
        app.buttons["openExisting"].tap()
        XCTAssertTrue(show.waitForExistence(timeout: 10))
        show.buttons["Library"].tap()
        XCTAssertEqual(app.buttons.matching(
            NSPredicate(format: "label BEGINSWITH %@", "KORA-UITEST")).count, 1)
    }

    func testRemoveShowAsksFirst() throws {
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        app.showRow("KORA-UITEST Beta Show").tap()
        let show = app.navigationBars["KORA-UITEST Beta Show"]
        XCTAssertTrue(show.waitForExistence(timeout: 5))

        app.buttons["showMore"].tap()
        app.buttons["Remove Show…"].tap()
        let alert = app.alerts["Remove KORA-UITEST Beta Show?"]
        XCTAssertTrue(alert.waitForExistence(timeout: 5))
        XCTAssertTrue(alert.staticTexts[
            "This removes the show and its episodes, their Up Next entries, and their played state and positions."
        ].exists)
        alert.buttons["Cancel"].tap()
        XCTAssertTrue(show.waitForExistence(timeout: 5))

        app.buttons["showMore"].tap()
        app.buttons["Remove Show…"].tap()
        XCTAssertTrue(alert.waitForExistence(timeout: 5))
        alert.buttons["Remove"].tap()
        XCTAssertTrue(app.staticTexts["Your library is empty"].waitForExistence(timeout: 10))
        XCTAssertFalse(app.showRow("KORA-UITEST Beta Show").exists)
        try app.audit()
    }

    func testNoticeIsShown() throws {
        let notice = "Nothing is saved yet. This build forgets your library when it closes."
        // On Library, empty and with a show.
        XCTAssertTrue(app.staticTexts[notice].waitForExistence(timeout: 10))
        // Where shows are added, before confirming.
        app.openAddShow()
        XCTAssertTrue(app.staticTexts[notice].waitForExistence(timeout: 5))
        app.buttons["Cancel"].tap()
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        XCTAssertTrue(app.staticTexts[notice].exists)
    }

    func testInsecureAddressIsTriedSecurely() throws {
        app.openAddShow()
        app.preview("http://kora-ui-test.invalid/unreachable.xml")
        XCTAssertTrue(app.staticTexts["This show's server may not offer a secure connection."]
            .waitForExistence(timeout: 10))
        try app.audit()
    }
}
