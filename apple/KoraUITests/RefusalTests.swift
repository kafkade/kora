import XCTest

/// Spec 006 Story 3: a library kora can't open safely is refused, with only the
/// actions its category allows, and nothing is replaced (FR-008 to FR-010;
/// contracts/launch.md row A12). The fixture's own key item is removed; the
/// apps' items are never touched. Byte-for-byte checks of the folder, pointer
/// and Keychain for every refusal are KoraKit's `LibraryVaultTests`.
final class RefusalTests: XCTestCase {
    func testRefusalShowsItsActions() throws {
        continueAfterFailure = false
        var app = launchWithSyntheticFeeds()
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        app.terminate()

        app = XCUIApplication()
        app.launchArguments = ["--kora-ui-test-support", "--kora-ui-test-remove-key"]
        app.launch()
        try expectKeyMissing(app)
        try app.audit()

        // Kora made no new library in its place: the next launch still refuses.
        app.terminate()
        app = launchWithSyntheticFeeds(reset: false)
        try expectKeyMissing(app)
        app.buttons["Get help"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["Open kora's wiki"].waitForExistence(timeout: 5))
    }

    private func expectKeyMissing(_ app: XCUIApplication) throws {
        XCTAssertTrue(app.staticTexts["kora didn't open your library"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.text(containing:
            "kora's library is here, but its key isn't on this device.").exists)
        XCTAssertTrue(app.buttons["Get help"].exists)
        XCTAssertFalse(app.buttons["Try Again"].exists)
        XCTAssertFalse(app.showRow("KORA-UITEST Beta Show").exists)
        for word in ["Erase", "Reset", "New Library", "Start Again", "Delete"] {
            XCTAssertFalse(app.buttons[word].exists, word)
        }
    }
}
