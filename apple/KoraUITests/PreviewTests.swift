import XCTest

/// Story 4: invalid addresses are explained before any request (FR-019).
final class PreviewTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        prepareTouchInput()
        app = XCUIApplication()
        app.launch()
        let open = app.buttons["Preview a show"]
        XCTAssertTrue(open.waitForExistence(timeout: 10))
        open.tap()
    }

    private func preview(_ address: String) {
        let field = app.textFields["feedAddress"]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        if let current = field.value as? String, !current.isEmpty, current != "Feed address" {
            field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: current.count))
        }
        field.typeText(address)
        app.buttons["Preview"].tap()
    }

    func testInvalidAddressShowsReason() {
        preview("not a url")
        XCTAssertTrue(app.staticTexts["This isn't a valid web address."].waitForExistence(timeout: 5))
        preview("http://example.com/feed")
        XCTAssertTrue(app.staticTexts[
            "Enter a feed address that starts with https://. kora only previews secure addresses."
        ].waitForExistence(timeout: 5))
    }

    func testPreviewScreenAccessibilityAudit() throws {
        XCTAssertTrue(app.textFields["feedAddress"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["Previews aren't saved."].exists)
        try app.performAccessibilityAudit(for: auditedTypes) { issue in
            XCTFail(auditDescription(issue))
            return true
        }
    }
}
