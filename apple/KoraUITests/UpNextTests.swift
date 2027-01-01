import XCTest

/// Spec 004 Stories 4 and 5: build Up Next from two shows, reorder it by touch
/// and with the Move Up and Move Down actions, mark episodes played and
/// unplayed, and see an episode's progress without any control that plays
/// (FR-024 to FR-026, FR-030, FR-034, FR-035).
final class UpNextTests: XCTestCase {
    private var app: XCUIApplication!

    override func setUp() {
        continueAfterFailure = false
        app = launchWithSyntheticFeeds()
    }

    func testBuildAndReorderUpNext() throws {
        app.addSyntheticShow("alpha.xml", title: "KORA-UITEST Alpha Show")
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")

        // From the context menu and a swipe.
        app.openShow("KORA-UITEST Alpha Show")
        app.episodeMenu("KORA-UITEST Alpha First", choose: "Add to End")
        app.episodeMenu("KORA-UITEST Alpha Halfway", choose: "Add to End")
        app.backToLibrary("KORA-UITEST Alpha Show")
        app.openShow("KORA-UITEST Beta Show")
        let second = app.text(containing: "KORA-UITEST Beta Second")
        XCTAssertTrue(second.waitForExistence(timeout: 5))
        second.swipeRight()
        app.buttons["Play Next"].tap()
        XCTAssertTrue(app.text(containing: "In Up Next").waitForExistence(timeout: 5))
        try app.audit()
        // So only Up Next lists these episodes.
        app.backToLibrary("KORA-UITEST Beta Show")

        app.openUpNext()
        app.expectUpNext(["Beta Second", "Alpha First", "Alpha Halfway"])
        try app.audit()

        // The Move Up and Move Down actions, also offered to VoiceOver.
        app.episodeMenu("KORA-UITEST Alpha Halfway", choose: "Move Up")
        app.expectUpNext(["Beta Second", "Alpha Halfway", "Alpha First"])
        app.episodeMenu("KORA-UITEST Beta Second", choose: "Move Down")
        app.expectUpNext(["Alpha Halfway", "Beta Second", "Alpha First"])

        // Drag by touch: the last entry to the top.
        app.buttons["Edit"].tap()
        let handles = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Reorder'"))
        XCTAssertTrue(handles.element(boundBy: 2).waitForExistence(timeout: 5))
        handles.element(boundBy: 2).press(forDuration: 0.5, thenDragTo: handles.element(boundBy: 0))
        app.buttons["Done"].tap()
        app.expectUpNext(["Alpha First", "Alpha Halfway", "Beta Second"])

        // Removing from Up Next.
        app.text(containing: "KORA-UITEST Beta Second").swipeLeft()
        app.buttons["Remove"].tap()
        app.expectUpNext(["Alpha First", "Alpha Halfway"])
        try app.audit()
    }

    func testMarkPlayedAndUnplayed() throws {
        app.addSyntheticShow("beta.xml", title: "KORA-UITEST Beta Show")
        app.openShow("KORA-UITEST Beta Show")
        app.episodeMenu("KORA-UITEST Beta Second", choose: "Add to End")
        let second = app.text(containing: "KORA-UITEST Beta Second")
        XCTAssertTrue(second.label.contains("Unplayed, In Up Next"), second.label)

        // Played by a swipe: it leaves Up Next.
        second.swipeLeft()
        app.buttons["Played"].tap()
        XCTAssertTrue(app.text(containing: "Played").waitForExistence(timeout: 5))
        XCTAssertFalse(second.label.contains("In Up Next"), second.label)
        XCTAssertTrue(second.label.contains("Played"), second.label)
        try app.audit()
        app.openUpNext()
        XCTAssertTrue(app.staticTexts["Up Next is empty"].waitForExistence(timeout: 5))
        try app.audit()

        // Unplayed from the context menu; it doesn't go back into Up Next.
        app.tabBars.buttons["Library"].tap()
        app.episodeMenu("KORA-UITEST Beta Second", choose: "Mark as Unplayed")
        let unplayed = app.text(containing: "KORA-UITEST Beta Second")
        XCTAssertTrue(NSPredicate(format: "label CONTAINS 'Unplayed'")
            .evaluate(with: unplayed))
        XCTAssertFalse(unplayed.label.contains("In Up Next"), unplayed.label)
    }

    func testProgressShowsWithoutPlayback() throws {
        app.addSyntheticShow("alpha.xml", title: "KORA-UITEST Alpha Show")
        app.openShow("KORA-UITEST Alpha Show")
        app.episodeMenu("KORA-UITEST Alpha Halfway", choose: "Play Next")
        app.backToLibrary("KORA-UITEST Alpha Show")

        // The named episode from the UI test support stopped halfway through
        // its hour: in progress, with its time left.
        app.openUpNext()
        let halfway = app.text(containing: "KORA-UITEST Alpha Halfway")
        XCTAssertTrue(halfway.waitForExistence(timeout: 5))
        XCTAssertTrue(halfway.label.contains("In progress"), halfway.label)
        XCTAssertTrue(halfway.label.contains("left"), halfway.label)
        XCTAssertTrue(halfway.label.contains("At "), halfway.label)
        try app.audit()

        // No control suggests that playback works (FR-030).
        halfway.press(forDuration: 1)
        XCTAssertTrue(app.buttons["Play Next"].waitForExistence(timeout: 5))
        func playback() -> NSPredicate {
            NSPredicate(format: "label ==[c] 'Play' OR label ==[c] 'Pause' OR label ==[c] 'Resume'")
        }
        XCTAssertEqual(app.buttons.matching(playback()).count, 0)
        XCTAssertEqual(app.staticTexts.matching(playback()).count, 0)
    }
}

extension XCUIApplication {
    /// Opens a show from Library.
    func openShow(_ title: String) {
        let row = showRow(title)
        XCTAssertTrue(row.waitForExistence(timeout: 5), title)
        row.tap()
        XCTAssertTrue(navigationBars[title].waitForExistence(timeout: 5), title)
    }

    /// From an open show, back to Library.
    func backToLibrary(_ title: String) {
        navigationBars[title].buttons["Library"].tap()
        XCTAssertTrue(showRow(title).waitForExistence(timeout: 5), title)
    }

    func openUpNext() {
        tabBars.buttons["Up Next"].tap()
        XCTAssertTrue(navigationBars["Up Next"].waitForExistence(timeout: 5))
    }

    /// Opens an episode's context menu and chooses `action`.
    func episodeMenu(_ episode: String, choose action: String) {
        let row = text(containing: episode)
        XCTAssertTrue(row.waitForExistence(timeout: 5), episode)
        row.press(forDuration: 1)
        let button = buttons[action]
        XCTAssertTrue(button.waitForExistence(timeout: 5), action)
        button.tap()
        XCTAssertTrue(button.waitForNonExistence(timeout: 5), action)
    }

    /// Up Next lists these episodes, `KORA-UITEST ` left off, in this order.
    /// No other list on screen may hold them.
    func expectUpNext(_ titles: [String], file: StaticString = #filePath, line: UInt = #line) {
        let rows = titles.map { text(containing: "KORA-UITEST \($0)") }
        for (row, title) in zip(rows, titles) {
            XCTAssertTrue(row.waitForExistence(timeout: 5), title, file: file, line: line)
        }
        let deadline = Date.now.addingTimeInterval(5)
        func ordered() -> Bool {
            zip(rows, rows.dropFirst()).allSatisfy { $0.frame.minY < $1.frame.minY }
        }
        while !ordered() && Date.now < deadline {
            RunLoop.current.run(until: .now.addingTimeInterval(0.2))
        }
        XCTAssertTrue(ordered(), "Up Next isn't \(titles)", file: file, line: line)
    }
}
