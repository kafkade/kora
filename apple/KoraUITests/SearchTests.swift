import XCTest

/// Spec 004 Story 6: search shows and episodes by title, ignoring capitals and
/// accents, with no network, and act on a result (FR-032, FR-034). The term
/// that finds nothing is in sentinels.txt, so the storage scan proves it
/// wasn't kept.
final class SearchTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = launchWithSyntheticFeeds()
    }

    func testSearchFoldsCaseAndAccents() throws {
        app.addSyntheticShow("alpha.xml", title: "KORA-UITEST Alpha Show")
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")

        let field = app.searchFields["Search"]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        // "Bêta" in other capitals and with an accent: the show and its episodes.
        // Return closes the keyboard, so the audits see only kora.
        field.typeText("bÊTA\n")
        XCTAssertTrue(app.showRow("KORA-UITEST Beta Show").waitForExistence(timeout: 5))
        let second = app.text(containing: "KORA-UITEST Beta Second")
        XCTAssertTrue(second.waitForExistence(timeout: 5))
        XCTAssertTrue(second.label.contains("KORA-UITEST Beta Show"), second.label)
        XCTAssertTrue(app.text(containing: "KORA-UITEST Beta Opening").exists)
        XCTAssertFalse(app.showRow("KORA-UITEST Alpha Show").exists)
        try auditResults()

        // A result has the library's actions.
        app.episodeMenu("KORA-UITEST Beta Second", choose: "Mark as Played")
        XCTAssertTrue(NSPredicate(format: "label CONTAINS 'Played'").evaluate(with: second))

        field.buttons["Clear text"].tap()
        field.tap()
        field.typeText("KORAUITESTSEARCH01\n")
        XCTAssertTrue(app.staticTexts["No matches in your library"].waitForExistence(timeout: 5))
        try auditResults()

        // A show opens from the results.
        field.buttons["Clear text"].tap()
        field.tap()
        field.typeText("alpha\n")
        app.showRow("KORA-UITEST Alpha Show").tap()
        XCTAssertTrue(app.navigationBars["KORA-UITEST Alpha Show"].waitForExistence(timeout: 5))
    }

    /// Every audit but contrast, as `audit()`, except the search field's own
    /// Clear text button, which the system draws smaller than its touch
    /// target: kora can't change it. Every other issue still fails.
    private func auditResults(file: StaticString = #filePath, line: UInt = #line) throws {
        try app.performAccessibilityAudit(for: auditedTypes) { issue in
            if issue.auditType == .hitRegion, let element = issue.element,
               element.elementType == .button, element.label == "Clear text"
            {
                return true
            }
            XCTFail(auditDescription(issue), file: file, line: line)
            return true
        }
    }
}
