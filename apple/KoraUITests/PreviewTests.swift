import XCTest

/// Spec 002 Story 4: invalid addresses are explained before any request
/// (FR-019). Spec 004 D7: a plain `http` address is tried over `https` only.
final class PreviewTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = launchWithSyntheticFeeds()
        app.openAddShow()
    }

    func testInvalidAddressShowsReason() {
        app.preview("not a url")
        XCTAssertTrue(app.staticTexts["This isn't a valid web address."].waitForExistence(timeout: 5))
        app.preview("ftp://example.com/feed")
        XCTAssertTrue(app.staticTexts[
            "kora can only read web addresses that start with https:// or http://."
        ].waitForExistence(timeout: 5))
        app.preview("https://kora-ui-test.invalid/offline.xml")
        XCTAssertTrue(app.staticTexts["You're offline. Connect to the internet and try again."]
            .waitForExistence(timeout: 10))
    }

    func testPreviewScreenAccessibilityAudit() throws {
        XCTAssertTrue(app.textFields["feedAddress"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.text(containing: "Nothing is saved yet").exists)
        try app.audit()
    }
}
