import XCTest

/// Launches kora with the Debug-only UI test support: synthetic feeds at
/// https://kora-ui-test.invalid/ instead of the network (research R12), and the
/// UI test fixture's encrypted library (spec 006). The paths it serves are
/// listed in UITestSupport.swift. `reset` empties the fixture first; a relaunch
/// without it keeps the library. `offline` makes every feed report offline.
func launchWithSyntheticFeeds(reset: Bool = true, offline: Bool = false,
                              arguments: [String] = []) -> XCUIApplication {
    prepareTouchInput()
    let app = XCUIApplication()
    app.launchArguments = ["--kora-ui-test-support"]
        + (reset ? ["--kora-ui-test-reset"] : [])
        + (offline ? ["--kora-ui-test-offline"] : [])
        + arguments
    app.launch()
    return app
}

extension XCUIApplication {
    /// Opens "Add a show" from the empty state or the **+** menu.
    func openAddShow() {
        let empty = buttons["Add a Show"]
        if empty.waitForExistence(timeout: 5) && empty.isHittable {
            empty.tap()
        } else {
            buttons["addMenu"].tap()
            buttons["Add a Show…"].tap()
        }
        XCTAssertTrue(textFields["feedAddress"].waitForExistence(timeout: 5))
    }

    /// Types an address into "Add a show" and previews it.
    func preview(_ address: String) {
        let field = textFields["feedAddress"]
        XCTAssertTrue(field.waitForExistence(timeout: 5))
        field.tap()
        if let current = field.value as? String, !current.isEmpty, current != "https://" {
            field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: current.count))
        }
        field.typeText(address)
        buttons["Preview"].tap()
    }

    /// Adds a synthetic show and returns to Library.
    func addSyntheticShow(_ path: String, title: String) {
        openAddShow()
        preview("https://kora-ui-test.invalid/\(path)")
        XCTAssertTrue(staticTexts[title].waitForExistence(timeout: 10), title)
        buttons["confirmAdd"].tap()
        XCTAssertTrue(navigationBars[title].waitForExistence(timeout: 10), title)
        navigationBars[title].buttons["Library"].tap()
        XCTAssertTrue(showRow(title).waitForExistence(timeout: 5), title)
    }

    /// A show's row in Library.
    func showRow(_ title: String) -> XCUIElement {
        buttons.matching(NSPredicate(format: "label BEGINSWITH %@", title)).firstMatch
    }

    /// Text containing `fragment`.
    func text(containing fragment: String) -> XCUIElement {
        staticTexts.matching(NSPredicate(format: "label CONTAINS %@", fragment)).firstMatch
    }

    /// Every audit but contrast, less `excluding`.
    func audit(excluding: XCUIAccessibilityAuditType = [],
               file: StaticString = #filePath, line: UInt = #line) throws {
        try performAccessibilityAudit(for: auditedTypes.subtracting(excluding)) { issue in
            XCTFail(auditDescription(issue), file: file, line: line)
            return true
        }
    }
}
