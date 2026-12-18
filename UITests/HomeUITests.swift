import XCTest

final class HomeUITests: XCTestCase {
    override func setUp() {
        continueAfterFailure = false
    }

    /// At the largest accessibility text size the link field and its button must stay
    /// usable above the tab bar, and a pasted link must join the queue.
    @MainActor
    func testPastedLinkJoinsQueueAtLargestTextSize() {
        let app = XCUIApplication()
        app.launchArguments += ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        app.launch()

        let field = app.textFields["linkField"]
        XCTAssertTrue(field.waitForExistence(timeout: 10))
        let button = app.buttons["getButton"]
        XCTAssertFalse(button.isEnabled, "The button must wait for a valid link")

        field.tap()
        field.typeText("https://www.example.com/video/42")
        XCTAssertTrue(button.isEnabled)
        XCTAssertTrue(button.isHittable, "The button must not be hidden under the keyboard or the tab bar")
        button.tap()

        XCTAssertFalse((field.value as? String ?? "").contains("example.com"), "The field must empty after adding the link")

        // The new row is last in a list of tall rows, below the fold: List creates only the cells it has scrolled to.
        let row = app.staticTexts["example.com/video/42"]
        let list = app.collectionViews.firstMatch
        for _ in 0..<8 where !row.exists {
            list.swipeUp()
        }
        XCTAssertTrue(row.waitForExistence(timeout: 5))
    }
}
