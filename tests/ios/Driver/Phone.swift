import XCTest

@MainActor
final class Phone {
    let app = XCUIApplication(bundleIdentifier: "com.goosemobile.app")
    private var web: XCUIElement { app.webViews.element }
    private let timeout: TimeInterval = 15

    private func wait(_ element: XCUIElement) {
        XCTAssertTrue(element.exists || element.waitForExistence(timeout: timeout), "Missing \(element)")
    }

    func text(_ label: String) -> XCUIElement {
        web.staticTexts.matching(NSPredicate(format: "label == %@", label)).element
    }

    private func button(_ label: String) -> XCUIElement {
        web.buttons.matching(NSPredicate(format: "label == %@", label)).element
    }

    private func field(_ placeholder: String) -> XCUIElement {
        web.descendants(matching: .any).matching(
            NSPredicate(format: "placeholderValue == %@", placeholder)
        ).element
    }

    private func enter(_ value: String, in input: XCUIElement) {
        input.tap()
        // WebKit can redraw a controlled field between queued keystrokes.
        for character in value {
            input.typeText(String(character))
        }
        if input.elementType == .secureTextField {
            XCTAssertEqual((input.value as? String)?.count, value.count)
        } else {
            XCTAssertEqual(input.value as? String, value)
        }
    }

    func connectGoose() throws {
        #if targetEnvironment(simulator)
        let url = "http://127.0.0.1:3285"
        #else
        let url = try XCTUnwrap(ProcessInfo.processInfo.environment["PILOT_MOCK_URL"])
        #endif
        wait(web)
        for (placeholder, value) in [
            ("https://goose-box.tailnet-name.ts.net", url),
            ("GOOSE_SERVER__SECRET_KEY value", "mock-secret"),
            ("/home/you/projects", "/home/demo")
        ] {
            let input = field(placeholder)
            wait(input)
            enter(value, in: input)
            if app.keyboards.element.exists {
                app.buttons["Done"].tap()
                XCTAssertTrue(app.keyboards.element.waitForNonExistence(timeout: timeout))
            }
        }
        let save = button("Save & Connect")
        if !save.isHittable {
            web.otherElements["main"].swipeUp()
        }
        XCTAssertTrue(save.isHittable)
        save.tap()
        wait(field("Search messages"))
        wait(button("Load more"))
    }

    func rowExists(_ title: String) -> Bool {
        wait(field("Search messages"))
        let rows = web.staticTexts.matching(NSPredicate(format: "label == %@", title))
        XCTAssertLessThanOrEqual(rows.count, 1)
        return rows.count == 1
    }

    func open(_ title: String) {
        XCTAssertTrue(rowExists(title))
        text(title).tap()
        wait(field("Message goose…"))
    }

    func send(_ text: String) {
        enter(text, in: field("Message goose…"))
        button("Send").tap()
    }

    func waitForTurnEnd() {
        wait(button("Send"))
    }

    private var transcriptLabels: XCUIElementQuery {
        // WKWebView exposes the main landmark without the DOM id. Require
        // the chat composer and exactly one main before counting messages.
        wait(field("Message goose…"))
        let mains = web.otherElements.matching(NSPredicate(format: "label == 'main'"))
        XCTAssertEqual(mains.count, 1)
        return mains.element.staticTexts
    }

    private func transcript(_ text: String) -> XCUIElementQuery {
        transcriptLabels.matching(NSPredicate(format: "label == %@", text))
    }

    private func answerSuffix(_ suffix: String) -> XCUIElementQuery {
        transcriptLabels.matching(NSPredicate(format: "label ENDSWITH %@", suffix))
    }

    func waitForAnswerSuffix(_ suffix: String) {
        wait(answerSuffix(suffix).element)
    }

    func answerSuffixCount(_ suffix: String) -> Int {
        answerSuffix(suffix).count
    }

    func waitForTranscript(_ text: String) {
        wait(transcript(text).element)
    }

    func transcriptCount(_ text: String) -> Int {
        transcript(text).count
    }

    func returnToChats() {
        // ChatView's back chevron is aria-hidden. Refuse to pick a button
        // if WebKit exposes more than one unnamed control.
        let back = web.otherElements["banner"].buttons.matching(NSPredicate(format: "label == ''"))
        XCTAssertEqual(back.count, 1, "Inspect ChatView back button accessibility")
        back.element.tap()
        wait(field("Search messages"))
    }

    private var nextSearch = "9"

    func refreshChats() -> String {
        // Clearing a completed empty search calls refresh_sessions(false).
        // Load more vanishes while filtered and returns with page one.
        let search = field("Search messages")
        // Single keystrokes cannot produce intermediate debounced queries.
        let token = nextSearch
        nextSearch = token == "9" ? "7" : "9"
        let empty = text("No chats match “\(token)”.")
        search.tap()
        search.typeText(token)
        wait(empty)
        let completedSearch = empty.label
        XCTAssertFalse(button("Load more").exists)
        search.typeText(XCUIKeyboardKey.delete.rawValue)
        wait(button("Load more"))
        XCTAssertFalse(empty.exists)
        return completedSearch
    }

    private func tapDelete(in buttons: XCUIElementQuery) {
        let controls = buttons.matching(NSPredicate(format: "label == 'Delete'"))
        let visible = controls.allElementsBoundByIndex.filter { $0.isHittable }
        XCTAssertEqual(visible.count, 1, "Expected one exposed Delete control")
        guard visible.count == 1, let control = visible.first else { return }
        control.tap()
    }

    func swipeDelete(_ title: String) {
        XCTAssertTrue(rowExists(title))
        text(title).swipeLeft()
        tapDelete(in: web.otherElements["main"].buttons)
        wait(text("Delete this chat?"))
        wait(button("Cancel"))
    }

    func cancelDelete() {
        button("Cancel").tap()
        XCTAssertTrue(button("Cancel").waitForNonExistence(timeout: timeout))
    }

    func confirmDelete() {
        // WebKit still reports the tray behind the sheet as hittable.
        // Cancel and the confirmation are siblings outside the list landmark.
        let actions = web.otherElements["Dioxus app"].children(matching: .button)
        XCTAssertTrue(actions["Cancel"].isHittable)
        tapDelete(in: actions)
        XCTAssertTrue(button("Cancel").waitForNonExistence(timeout: timeout))
    }
}
