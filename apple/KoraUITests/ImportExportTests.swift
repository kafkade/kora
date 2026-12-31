import XCTest

/// spec 004 Story 3: import shows its summary and the notice before anything
/// changes; export asks about private feeds first, with Leave Them Out as the
/// default. Debug builds replace the file picker and the save dialog
/// (UITestSupport.subscriptions; the `syntheticExport` label).
final class ImportExportTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = launchWithSyntheticFeeds()
    }

    /// Audits once `element` has stopped moving: an audit taken while a sheet is
    /// still animating reports issues that aren't there.
    private func auditWhenSettled(_ element: XCUIElement,
                                  excluding: XCUIAccessibilityAuditType = [],
                                  file: StaticString = #filePath, line: UInt = #line) throws {
        var last = element.frame
        for _ in 0..<20 {
            Thread.sleep(forTimeInterval: 0.25)
            let now = element.frame
            if now == last { break }
            last = now
        }
        try app.performAccessibilityAudit(for: auditedTypes.subtracting(excluding)) { issue in
            XCTFail(auditDescription(issue), file: file, line: line)
            return true
        }
    }

    private func importSubscriptions() {
        app.buttons["addMenu"].tap()
        app.buttons["Import Subscriptions…"].tap()
    }

    func testImportShowsSummaryFirst() throws {
        importSubscriptions()
        XCTAssertTrue(app.staticTexts["3 new shows"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.staticTexts["1 can't be imported"].exists)
        XCTAssertTrue(app.text(containing: "KORA-UITEST Private").exists)
        XCTAssertTrue(app.text(containing: "It has no feed address.").exists)
        // The notice, before confirming (spec 004 contracts/screens.md § Wording;
        // spec 006 FR-005 drops its "nothing is saved" sentence).
        let notice = app.staticTexts["importNotice"]
        XCTAssertTrue(notice.exists)
        XCTAssertTrue(notice.label.contains("contacts each show's server"), notice.label)
        // Nothing changed yet.
        XCTAssertFalse(app.showRow("KORA-UITEST Alpha").exists)
        // The summary is longer than the sheet once the audit enlarges its
        // text, and the audit then flags whichever text the sheet's edge cuts
        // (a different one each run). Every other audit runs here; quickstart
        // check 8 covers the largest text on this sheet.
        try auditWhenSettled(app.buttons["confirmImport"], excluding: .dynamicType)

        app.buttons["confirmImport"].tap()
        XCTAssertTrue(app.showRow("KORA-UITEST Alpha Show").waitForExistence(timeout: 15))
        XCTAssertTrue(app.showRow("KORA-UITEST Beta Show").waitForExistence(timeout: 15))
        // The private show can't be reached; it stays, with its reason.
        let failures = app.buttons["1 show couldn't be refreshed"]
        XCTAssertTrue(failures.waitForExistence(timeout: 15))
        XCTAssertTrue(app.showRow("KORA-UITEST Private").exists)
        // A full Library: the location notice, a refresh failure and the
        // shows. Once the audit enlarges the text, the "Shows" header lands on
        // the screen's edge and is flagged as partly unsupported (spec 006 plan
        // Revision 6). Every other audit runs; Library's other audits keep
        // Dynamic Type, and quickstart check 8 covers the largest text.
        try auditWhenSettled(failures, excluding: .dynamicType)

        // Importing the same file again adds nothing.
        importSubscriptions()
        XCTAssertTrue(app.staticTexts["0 new shows"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.staticTexts["3 already in your library"].exists)
        XCTAssertFalse(app.buttons["confirmImport"].isEnabled)
        app.buttons["Cancel"].tap()
    }

    func testPrivateExportChoice() throws {
        importSubscriptions()
        app.buttons["confirmImport"].tap()
        XCTAssertTrue(app.showRow("KORA-UITEST Alpha Show").waitForExistence(timeout: 15))
        // The library before the Debug-only export label appears.
        // A full Library: the location notice, a refresh failure and the
        // shows. Once the audit enlarges the text, the "Shows" header lands on
        // the screen's edge and is flagged as partly unsupported (spec 006 plan
        // Revision 6). Every other audit runs; Library's other audits keep
        // Dynamic Type, and quickstart check 8 covers the largest text.
        try auditWhenSettled(app.buttons["exportLink"], excluding: .dynamicType)

        let message = "These shows have private addresses. Anyone who has the file could use them."
        let label = app.staticTexts["syntheticExport"]
        for (choice, result) in [("Leave Them Out", "Left out private shows"),
                                 ("Include Them", "Included private shows")] {
            app.buttons["libraryMore"].tap()
            app.buttons["Export Subscriptions…"].tap()
            let alert = app.alerts["Export Subscriptions"]
            XCTAssertTrue(alert.waitForExistence(timeout: 5))
            XCTAssertTrue(alert.staticTexts[message].exists)
            XCTAssertTrue(alert.buttons["Cancel"].exists)
            alert.buttons[choice].tap()
            XCTAssertTrue(label.waitForExistence(timeout: 5))
            XCTAssertEqual(label.label, result)
        }

        // The notice's link starts the same choice.
        app.buttons["exportLink"].tap()
        let alert = app.alerts["Export Subscriptions"]
        XCTAssertTrue(alert.waitForExistence(timeout: 5))
        alert.buttons["Cancel"].tap()
        XCTAssertTrue(alert.waitForNonExistence(timeout: 5))
    }
}
