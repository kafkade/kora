import XCTest

/// spec 006 FR-015: while kora isn't active, the iPhone's app switcher shows
/// kora's cover over the root and every sheet, and the removal alert, which
/// names a show, is gone.
final class CoverTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = launchWithSyntheticFeeds()
    }

    func testAppSwitcherShowsCover() throws {
        app.addSyntheticShow("flaky.xml", title: "KORA-UITEST Flaky Show")

        // The root.
        whileInactive { covers in
            XCTAssertEqual(covers, 1, "the root is covered")
        }

        // The "Add a show" sheet.
        app.openAddShow()
        whileInactive { covers in
            XCTAssertEqual(covers, 2, "the root and the add sheet are each covered")
        }
        app.buttons["Cancel"].tap()

        // The refresh failures sheet.
        app.buttons["libraryMore"].tap()
        app.buttons["Refresh All"].tap()
        let failures = app.buttons["1 show couldn't be refreshed"]
        XCTAssertTrue(failures.waitForExistence(timeout: 15))
        failures.tap()
        XCTAssertTrue(app.navigationBars["Couldn't Refresh"].waitForExistence(timeout: 5))
        whileInactive { covers in
            XCTAssertEqual(covers, 2, "the root and the failures sheet are each covered")
        }
        app.buttons["Done"].tap()

        // The removal alert names the show: it goes.
        app.showRow("KORA-UITEST Flaky Show").tap()
        XCTAssertTrue(app.navigationBars["KORA-UITEST Flaky Show"].waitForExistence(timeout: 5))
        app.buttons["showMore"].tap()
        app.buttons["Remove Show…"].tap()
        let alert = app.alerts["Remove KORA-UITEST Flaky Show?"]
        XCTAssertTrue(alert.waitForExistence(timeout: 5))
        whileInactive { covers in
            XCTAssertFalse(alert.exists, "the alert is dismissed")
            XCTAssertEqual(covers, 1)
        }
        XCTAssertFalse(alert.exists)
        XCTAssertTrue(app.navigationBars["KORA-UITEST Flaky Show"].exists, "nothing was removed")
    }

    /// Pulls down Notification Center, which makes kora's scene inactive while
    /// it can still be queried, as when iOS takes the app switcher's picture;
    /// runs `check` with the number of covers showing, then returns to kora.
    private func whileInactive(_ check: (Int) -> Void) {
        let top = app.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.001))
        top.press(forDuration: 0.1,
                  thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.7)))
        let cover = app.staticTexts["koraCover"]
        XCTAssertTrue(cover.waitForExistence(timeout: 5), "the cover is shown")
        check(app.staticTexts.matching(identifier: "koraCover").count)
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        springboard.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.999))
            .press(forDuration: 0.1,
                   thenDragTo: springboard.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.3)))
        XCTAssertTrue(cover.waitForNonExistence(timeout: 5), "the cover leaves")
    }
}
