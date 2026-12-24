import XCTest
import UIKit

@MainActor
final class Phone {
    let app = XCUIApplication(bundleIdentifier: "com.goosemobile.app")
    private var web: XCUIElement { app.webViews.element }
    private var main: XCUIElement { web.otherElements["main"] }
    private let timeout: TimeInterval = 15

    private let routes: MockRoutes

    init(_ services: MockService...) throws {
        routes = try MockRoutes(services)
    }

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

    private func reachable(_ element: XCUIElement) {
        wait(element)
        XCTAssertTrue(element.wait(for: \.isHittable, toEqual: true, timeout: timeout))
    }

    // At large text sizes the keyboard can reposition Settings, and denying
    // a request collapses its card. Re-read the target after each short drag.
    private func reveal(_ element: XCUIElement) {
        wait(element)
        let viewport = main.frame.intersection(app.frame)
        let top = max(viewport.minY, web.otherElements["banner"].frame.maxY)
        for _ in 0..<12 {
            let y = element.frame.midY
            if y > top && y < viewport.maxY && element.isHittable { break }
            let upward = y > (top + viewport.maxY) / 2
            let start = main.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: upward ? 0.75 : 0.3))
            let end = main.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: upward ? 0.3 : 0.75))
            start.press(forDuration: 0.1, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0.2)
        }
        reachable(element)
        XCTAssertGreaterThan(element.frame.midY, top)
        XCTAssertLessThan(element.frame.midY, viewport.maxY)
    }

    private func enterSetting(_ value: String, in input: XCUIElement) {
        reveal(input)
        enter(value, in: input)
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
        let url = try routes.origin(.goose).absoluteString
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

    func waitForReplayReadiness() {
        XCTAssertTrue(button("Send").wait(for: \.isEnabled, toEqual: true, timeout: timeout))
    }

    func replaySample(history: HistoryReplay? = nil) -> ReplaySample? {
        guard let sample = chatSnapshot() else { return nil }
        return ReplaySample(labels: sample.labels, ready: sample.ready, history: history)
    }

    func chatSnapshot(
        placeholder: String = "Message goose…", requireSend: Bool = false
    ) -> (labels: [String], ready: Bool)? {
        guard let snapshot = try? app.webViews.firstMatch.snapshot() else { return nil }
        var pending = [snapshot]
        var composer = false
        var enabled: Bool?
        var labels: [String]?
        while let element = pending.popLast() {
            if element.placeholderValue == placeholder { composer = true }
            if element.elementType == .button && element.label == "Send" {
                if requireSend && enabled != nil { return nil }
                enabled = element.isEnabled
            }
            if element.elementType == .other && element.label == "main" {
                guard labels == nil else { return nil }
                var contents = [element]
                var transcript: [String] = []
                while let item = contents.popLast() {
                    if item.elementType == .staticText {
                        transcript.append(item.label)
                    } else {
                        contents.append(contentsOf: item.children.reversed())
                    }
                }
                labels = transcript
            }
            pending.append(contentsOf: element.children.reversed())
        }
        guard composer, let labels, !requireSend || enabled != nil else { return nil }
        return (labels: labels, ready: enabled ?? false)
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
        let back = web.otherElements["banner"].buttons.matching(
            NSPredicate(format: "label == %@", "Back to Chats")
        )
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

extension Phone {
    private var banner: XCUIElement { web.otherElements["banner"] }
    private var keyboard: XCUIElement { app.keyboards.element }
    private var jump: XCUIElement { button("Jump to the latest") }
    private var stop: XCUIElement { button("Stop") }
    private var fileName: String { "mobile-fixture.txt" }

    // The pilot's transcript query deliberately requires the Goose composer.
    // Scope both composers here without weakening that guard.
    var draft: XCUIElement {
        web.descendants(matching: .any).matching(NSPredicate(
            format: "placeholderValue IN %@", ["Message goose…", "Message the code agent…"]
        )).element
    }

    func dismissKeyboard() {
        wait(keyboard)
        app.buttons["Done"].tap()
        XCTAssertTrue(keyboard.waitForNonExistence(timeout: timeout))
    }

    private func saveSettings(_ label: String) {
        let save = button(label)
        reveal(save)
        save.tap()
    }

    func reconnectGoose() throws {
        let url = field("https://goose-box.tailnet-name.ts.net")
        wait(url)
        XCTAssertEqual(url.value as? String, try routes.origin(.goose).absoluteString)
        enterSetting("mock-secret", in: field("GOOSE_SERVER__SECRET_KEY value"))
        dismissKeyboard()
        saveSettings("Save & Connect")
        wait(field("Search messages"))
    }

    private func enterCodeSettings() throws {
        let url = field("https://brain.tailnet-name.ts.net:4300")
        wait(url)
        enterSetting(try routes.origin(.code).absoluteString, in: url)
        dismissKeyboard()
        enterSetting("mock-code-secret", in: field("OPENCODE_SERVER_PASSWORD value"))
        dismissKeyboard()
    }

    func connectCode(fromConnectedGoose: Bool) throws {
        try enterCodeSettings()
        saveSettings(fromConnectedGoose ? "Reconnect" : "Save & Connect")
        wait(text("Give the sidebar a search box"))
    }

    func waitForUsableSettings() -> Bool {
        let url = field("https://goose-box.tailnet-name.ts.net")
        return url.wait(for: \.isHittable, toEqual: true, timeout: timeout) && url.isEnabled
    }

    func checkBlankGooseSettings() {
        for placeholder in ["https://goose-box.tailnet-name.ts.net",
                            "GOOSE_SERVER__SECRET_KEY value", "/home/you/projects"] {
            let input = field(placeholder)
            wait(input)
            let value = input.value as? String
            XCTAssertTrue(value == nil || value == "" || value == placeholder,
                          "Launch calibration requires a fresh unseeded install")
        }
    }

    func prepareGooseConnection() throws -> XCUIElement {
        try enterGooseSettings()
        let save = button("Save & Connect")
        reveal(save)
        XCTAssertTrue(save.isEnabled)
        return save
    }

    private func enterGooseSettings(_ service: MockService = .goose) throws {
        wait(web)
        for (placeholder, value) in [
            ("https://goose-box.tailnet-name.ts.net", try routes.origin(service).absoluteString),
            ("GOOSE_SERVER__SECRET_KEY value", "mock-secret"),
            ("/home/you/projects", "/home/demo")
        ] {
            enterSetting(value, in: field(placeholder))
            dismissKeyboard()
        }
    }

    func connectMockGoose(_ service: MockService = .goose) throws {
        try enterGooseSettings(service)
        saveSettings("Save & Connect")
        wait(field("Search messages"))
        wait(button("Load more"))
    }

    func connectWithUnavailablePeer(gooseAvailable: Bool) throws {
        try enterGooseSettings()
        try enterCodeSettings()
        saveSettings("Save & Connect")
        if gooseAvailable {
            wait(field("Search messages"))
            navigate("Settings")
            wait(main.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'Code: '")).element)
            navigate("Chats")
        } else {
            wait(main.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'connection failed: '")).element)
            navigate("Code")
            wait(text("Give the sidebar a search box"))
        }
    }

    func navigate(_ destination: String) {
        // TopBar and the Code list each expose a single unnamed menu button.
        wait(banner)
        let menu = banner.buttons.matching(NSPredicate(format: "label == ''")).element
        reachable(menu)
        menu.tap()
        let item = button(destination)
        wait(item)
        if !item.wait(for: \.isHittable, toEqual: true, timeout: 1) {
            for _ in 0..<8 {
                if item.isHittable { break }
                let upward = item.frame.midY > app.frame.midY
                let start = app.coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: upward ? 0.75 : 0.4))
                let end = app.coordinate(withNormalizedOffset: CGVector(dx: 0.4, dy: upward ? 0.4 : 0.75))
                start.press(forDuration: 0.1, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0.2)
            }
        }
        reachable(item)
        item.tap()
        wait(banner.descendants(matching: .any).matching(
            NSPredicate(format: "label == %@", destination)
        ).firstMatch)
    }

    private func checkKeyboardBounds(_ control: XCUIElement) {
        wait(keyboard)
        reachable(control)
        reachable(draft)
        wait(app.buttons["Done"])
        let toolbar = app.buttons["Done"].frame
        let top = min(toolbar.minY, keyboard.frame.minY)
        XCTAssertGreaterThan(top, 0)
        XCTAssertLessThanOrEqual(control.frame.maxY, top)
        XCTAssertLessThan(draft.frame.midY, top)
        // WKWebView exposes nested web views. Record the outer viewport only.
        let webFrame = app.webViews.firstMatch.frame
        XCTContext.runActivity(named: "Screen and keyboard bounds in points") { activity in
            let bounds = """
                app \(app.frame), web \(webFrame), keyboard \(keyboard.frame)
                Done \(toolbar), input \(draft.frame), control \(control.frame)
                """
            let attachment = XCTAttachment(string: bounds)
            attachment.lifetime = .keepAlways
            activity.add(attachment)
        }
    }

    func editMultiline(_ value: String, action: String) {
        // A Return key submits the form. Paste inserts a real newline into
        // the focused WebKit textarea without firing a submit key event.
        UIPasteboard.general.string = value
        draft.tap()
        wait(keyboard)
        draft.press(forDuration: 1)
        let paste = app.descendants(matching: .any).matching(NSPredicate(format: "label == 'Paste'")).firstMatch
        reachable(paste)
        paste.tap()
        XCTAssertEqual(draft.value as? String, value)
        checkKeyboardBounds(button(action))
    }

    private var lines: XCUIElementQuery {
        main.staticTexts.matching(NSPredicate(format: "label MATCHES 'Line [1-9][0-9]?'"))
    }

    private func line(_ number: Int) -> XCUIElement {
        lines.matching(NSPredicate(format: "label == %@", "Line \(number)")).element
    }

    private func waitForGrowth() {
        let next = lines.count + 1
        XCTAssertTrue(line(next).waitForExistence(timeout: 3), "Missing streaming line \(next)")
    }

    private struct Transcript {
        let viewport: CGRect
        let frames: [Int: CGRect]

        var latest: Int { frames.keys.max() ?? 0 }
        var readable: Int? {
            frames.compactMap { viewport.contains($0.value) ? $0.key : nil }.max()
        }
    }

    // Reading a live WKWebView label's activation point while the paragraph
    // is being replaced can abort XCTest. Measure all lines in one snapshot
    // and reserve hit tests for the controls the reader actually taps.
    private func transcriptSnapshot(ending: String? = nil) -> Transcript? {
        guard let snapshot = try? main.snapshot(), let header = try? banner.snapshot() else { return nil }
        var viewport = snapshot.frame.intersection(app.frame)
        // In the compact keyboard layout the banner sits beside main.
        if viewport.intersects(header.frame) {
            viewport = viewport.intersection(CGRect(
                x: viewport.minX, y: header.frame.maxY, width: viewport.width, height: viewport.height
            ))
        }
        guard !viewport.isEmpty, !viewport.isInfinite else { return nil }
        var pending = snapshot.children
        var frames: [Int: CGRect] = [:]
        while let item = pending.popLast() {
            pending.append(contentsOf: item.children)
            if let ending {
                guard item.elementType == .staticText,
                      item.label.trimmingCharacters(in: .whitespacesAndNewlines).hasSuffix(ending)
                else { continue }
                guard frames[40] == nil else { return nil }
                frames[40] = item.frame
                continue
            }
            guard item.elementType == .staticText, item.label.hasPrefix("Line "),
                  let number = Int(item.label.dropFirst(5)) else { continue }
            frames[number] = item.frame
        }
        return Transcript(viewport: viewport, frames: frames)
    }

    // Empty frames with infinite origins can survive a single layout pass.
    // Compare only the requested lines so another append cannot prevent a
    // stable read of the same paragraph while follow is suspended.
    private func settledTranscript(
        _ description: String, ending: String? = nil, selecting: (Transcript) -> [Int]?
    ) -> Transcript? {
        let deadline = Date().addingTimeInterval(3)
        var previous: Transcript?
        var samples: [String] = []
        repeat {
            if let current = transcriptSnapshot(ending: ending) {
                let latest = current.latest
                samples.append("Line \(latest) \(current.frames[latest] ?? .null), exposed \(current.viewport)")
                if let numbers = selecting(current), let prior = previous,
                   current.viewport == prior.viewport, selecting(prior) == numbers,
                   numbers.allSatisfy({ number in
                       guard let frame = current.frames[number] else { return false }
                       return !frame.isEmpty && !frame.isInfinite && frame.minY.isFinite
                           && frame.minX.isFinite && frame == prior.frames[number]
                   }) {
                    return current
                }
                previous = current
            } else {
                previous = nil
            }
            RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.05))
        } while Date() < deadline
        XCTFail("Could not settle \(description).\n" + samples.joined(separator: "\n"))
        return nil
    }

    func checkCompletedStream(ending: String, phase: String) {
        // Continuous text may occupy one accessibility frame taller than
        // main. Its bottom edge must still be in view without tapping Jump.
        XCTContext.runActivity(named: "Completed stream \(phase)") { _ in
            guard let current = settledTranscript(phase, ending: ending, selecting: { sample in
                guard let frame = sample.frames[40],
                      frame.intersects(sample.viewport),
                      frame.maxY <= sample.viewport.maxY + 1,
                      frame.maxY > sample.viewport.minY else { return nil }
                return [40]
            }) else { return }
            let visible = jump.exists && jump.isHittable
            XCTContext.runActivity(named: "Tail \(current.frames[40] ?? .null) viewport \(current.viewport) Jump \(visible)") { _ in }
            XCTAssertFalse(visible, "Jump visible \(phase)")
        }
    }

    private func checkLatestLine() {
        // A new label can precede the animation frame that pins its bottom.
        guard let current = settledTranscript("latest line inside the transcript", selecting: { sample in
            guard let frame = sample.frames[sample.latest],
                  sample.viewport.insetBy(dx: 0, dy: -1).contains(frame) else { return nil }
            return [sample.latest]
        }) else { return }
        XCTAssertFalse(jump.exists && jump.isHittable, "Jump visible at Line \(current.latest)")
    }

    private func dragIntoHistory(endingAbove keyboardTop: CGFloat? = nil) {
        guard let sample = settledTranscript("drag area", selecting: { _ in [] }) else { return }
        let viewport = sample.viewport.insetBy(dx: 10, dy: 10)
        // With the banner beside the transcript, its top edge meets the
        // status bar. Start the keyboard-up pan well inside the scroll area.
        // During streaming keep the short drag that leaves an anchor in view.
        let x = keyboardTop == nil ? viewport.minX + 0.75 * viewport.width : viewport.midX
        let y = keyboardTop == nil ? viewport.minY : viewport.minY + viewport.height / 3
        let distance = keyboardTop.map { $0 - 10 - y } ?? min(130, viewport.height)
        guard viewport.height >= 80, distance >= 80 else {
            XCTFail("Too little exposed transcript for read-back in \(sample.viewport)")
            return
        }
        let screen = app.frame
        let start = app.coordinate(withNormalizedOffset: .zero).withOffset(CGVector(
            dx: x - screen.minX, dy: y - screen.minY
        ))
        let end = start.withOffset(CGVector(dx: 0, dy: distance))
        if keyboardTop != nil {
            // Reserve a full 44 pt touch target around the resolved origin.
            XCTAssertTrue(sample.viewport.insetBy(dx: 22, dy: 22).contains(start.screenPoint),
                          "Pan at \(start.screenPoint) too close to edge of \(sample.viewport)")
        }
        XCTContext.runActivity(named: "History pan \(start.screenPoint) to \(end.screenPoint) in \(sample.viewport)") { _ in
            start.press(forDuration: 0.1, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0.2)
        }
    }

    func checkFollowWhileStreaming() {
        wait(line(1))
        waitForGrowth()
        checkLatestLine()
        dragIntoHistory()
        reachable(jump)
        guard let before = settledTranscript("visible reader anchor", selecting: { sample in
            sample.readable.map { [1, $0] }
        }), let number = before.readable else { return }
        waitForGrowth()
        guard let after = settledTranscript("Line 1 and Line \(number)", selecting: { _ in [1, number] })
        else { return }
        for key in [1, number] {
            guard let old = before.frames[key], let new = after.frames[key] else {
                XCTFail("Missing Line \(key) during growth")
                return
            }
            XCTAssertEqual(new.minY, old.minY, accuracy: 2,
                           "Line \(key) moved during growth")
        }
        XCTAssertTrue(after.viewport.contains(after.frames[number] ?? .null), "Line \(number) left the visible transcript")
        XCTAssertTrue(jump.isHittable, "Follow resumed while reading history")
        jumpToLatest()
        waitForGrowth()
        checkLatestLine()
    }

    private func jumpToLatest() {
        jump.tap()
        // WebKit may drop the transparent control from its accessibility tree.
        if jump.exists && jump.isHittable {
            XCTAssertTrue(jump.wait(for: \.isHittable, toEqual: false, timeout: 3) || !jump.exists)
        }
    }

    private func readBackWithKeyboard() {
        let done = app.buttons["Done"]
        wait(done)
        guard let before = settledTranscript("stopped paragraph", selecting: { [$0.latest] }),
              let start = before.frames[before.latest] else { return }
        // Two short pans on the SE can leave only a 35 pt gap. Measure the
        // paragraph relative to the top because Jump reserves space below it.
        let initialY = start.minY - before.viewport.minY
        var movement: CGFloat = 0
        for _ in 0..<2 {
            dragIntoHistory(endingAbove: min(done.frame.minY, keyboard.frame.minY))
            guard let after = settledTranscript("keyboard-up read-back", selecting: { _ in [before.latest] }),
                  let end = after.frames[before.latest] else { return }
            movement = end.minY - after.viewport.minY - initialY
            if movement > 48 { break }
        }
        XCTAssertGreaterThan(movement, 48, "Keyboard-up drag stayed inside the follow threshold")
    }

    func preparePrompt(_ prompt: String) -> XCUIElement {
        enter(prompt, in: field("Message goose…"))
        let send = button("Send")
        reachable(send)
        XCTAssertTrue(send.isEnabled)
        return send
    }

    private func refocusForStop() -> XCUICoordinate {
        draft.tap()
        checkKeyboardBounds(stop)
        checkLatestLine()
        return stop.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
    }

    func measureStopRecovery() -> TimeInterval {
        let target = refocusForStop()
        let send = button("Send")
        XCTAssertFalse(send.exists)
        let clock = ProcessInfo.processInfo
        let start = clock.systemUptime
        target.tap()
        let recovered = send.wait(for: \.isEnabled, toEqual: true, timeout: timeout)
            && send.wait(for: \.isHittable, toEqual: true, timeout: timeout)
        let elapsed = clock.systemUptime - start
        XCTAssertTrue(recovered, "Send unavailable after Stop")
        XCTAssertFalse(stop.exists)
        XCTAssertFalse(line(40).exists, "Stop missed the end of the stream")
        return elapsed
    }

    func refocusAndStop() {
        refocusForStop().tap()
        waitForTurnEnd()
        wait(line(1))
        XCTAssertFalse(line(40).exists, "Stop missed the end of the stream")
        // Exercise Jump with the keyboard up outside the timed stream.
        if !keyboard.exists { draft.tap() }
        wait(keyboard)
        readBackWithKeyboard()
        checkKeyboardBounds(jump)
        jumpToLatest()
        checkLatestLine()
        if keyboard.exists { dismissKeyboard() }
        reachable(button("Send"))
    }

    enum CodeTurn {
        static let prompt = "slow notool"
        static let ending = "Running the suite now to see what else reads that function."
    }

    func codeHistoryRow() -> XCUIElement {
        let row = text("Give the sidebar a search box")
        reveal(row)
        return row
    }

    func returnToCodeList() {
        let composer = field("Message the code agent…")
        wait(composer)
        // The Code chat's unnamed Back button precedes New session and Overflow.
        let back = banner.buttons.firstMatch
        reachable(back)
        back.tap()
        XCTAssertTrue(composer.waitForNonExistence(timeout: timeout))
        wait(text("Give the sidebar a search box"))
    }

    func codeSnapshot() -> (labels: [String], ready: Bool)? {
        chatSnapshot(placeholder: "Message the code agent…", requireSend: true)
    }

    private enum CodeMeasurementError: Error {
        case staleTranscript, duplicateMessage, missingEcho, streamTimeout, incompleteDiff
    }

    func measureCodeStream() async throws -> [String: TimeInterval] {
        let prompt = CodeTurn.prompt
        let first = "Working through it."
        let ending = CodeTurn.ending
        let initial = try XCTUnwrap(codeSnapshot())
        guard initial.ready, initial.labels.contains("Give the sidebar a search box."),
              !initial.labels.contains(prompt),
              !initial.labels.contains(where: { $0.hasPrefix(first) || $0.hasSuffix(ending) })
        else { throw CodeMeasurementError.staleTranscript }

        enter(prompt, in: field("Message the code agent…"))
        let send = button("Send")
        reachable(send)
        XCTAssertTrue(send.isEnabled)
        let clock = ProcessInfo.processInfo
        var seconds: [String: TimeInterval] = [:]
        let start = clock.systemUptime
        send.tap()
        repeat {
            // The answer grows in place. Keep ties when one snapshot first
            // exposes multiple milestones, including the entire answer.
            if let sample = chatSnapshot(placeholder: "Message the code agent…") {
                let elapsed = clock.systemUptime - start
                let echoes = sample.labels.filter { $0 == prompt }.count
                let answers = sample.labels.filter { $0.hasPrefix(first) }.count
                let endings = sample.labels.filter { $0.hasSuffix(ending) }.count
                guard echoes <= 1, answers <= 1, endings <= 1 else {
                    throw CodeMeasurementError.duplicateMessage
                }
                if echoes == 1 && seconds["echo"] == nil { seconds["echo"] = elapsed }
                if answers == 1 && seconds["first-answer"] == nil {
                    guard echoes == 1 else { throw CodeMeasurementError.missingEcho }
                    seconds["first-answer"] = elapsed
                }
                if sample.ready && echoes == 1 && answers == 1 && endings == 1 {
                    seconds["complete"] = elapsed
                    if keyboard.exists { dismissKeyboard() }
                    return seconds
                }
            }
            try await Task.sleep(nanoseconds: 25_000_000)
        } while clock.systemUptime - start < timeout
        throw CodeMeasurementError.streamTimeout
    }

    // WKWebView can expose several nested web views. Assign each Review
    // heading to its closest web view so wrappers cannot duplicate a match.
    private func reviewWebViews(in snapshot: XCUIElementSnapshot) -> [XCUIElementSnapshot] {
        var reviews: [XCUIElementSnapshot] = []
        func visit(_ element: XCUIElementSnapshot, owner: XCUIElementSnapshot?, inTitle: Bool) {
            let webView = element.elementType == .webView ? element : owner
            let title = element.elementType != .webView && element.label == "Review"
            if title && !inTitle, let webView {
                reviews.append(webView)
            }
            for child in element.children {
                visit(child, owner: webView, inTitle: title)
            }
        }
        visit(snapshot, owner: nil, inTitle: false)
        return reviews
    }

    func measureCodeDiff() throws -> TimeInterval {
        let expected = (1...100).map { String(format: "fixture-%03d.txt", $0) }
        // The summary contains the path, status, counts and Viewed control.
        // A row has separate sign and code spans. WebKit can group these.
        let diffSummary = #"^(fixture-[0-9]{3}\.txt)(?:[,\s]*added)?(?:[,\s]*\+20[,\s]*−0)?(?:[,\s]*Viewed)?$"#
        let diffBoundary = #"^(?:\+ *)?(File 100 line (?:1|20))$"#
        let summary = try NSRegularExpression(pattern: diffSummary)
        let boundary = try NSRegularExpression(pattern: diffBoundary)
        func capture(_ pattern: NSRegularExpression, in label: String) -> String? {
            let range = NSRange(label.startIndex..., in: label)
            guard let match = pattern.firstMatch(in: label, range: range),
                  let value = Range(match.range(at: 1), in: label) else { return nil }
            return String(label[value])
        }

        let diff = web.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Diff'")).element
        reachable(diff)
        var failure = "No Review snapshot"
        var lastSnapshotError: NSError?
        let clock = ProcessInfo.processInfo
        let start = clock.systemUptime
        diff.tap()
        repeat {
            do {
                let snapshot = try app.snapshot()
                let reviews = reviewWebViews(in: snapshot)
                guard reviews.count == 1 else {
                    failure = "Review headings in web views=\(reviews.count)"
                    RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.025))
                    continue
                }
                var pending = Array(reviews[0].children.reversed())
                var totals: Set<String> = []
                var progress: Set<String> = []
                var names: [String] = []
                var lines: [String] = []
                var samples: [String] = []
                while let element = pending.popLast() {
                    if element.elementType == .webView { continue }
                    let label = element.label
                    if label.hasPrefix("fixture-"), let name = capture(summary, in: label) {
                        names.append(name)
                        if names.count == 1 || names.count == 100 {
                            samples.append("\(element.elementType) \(label)")
                        }
                        // A named summary and its child path represent one file.
                        continue
                    }
                    if label.contains("files ·") || label.contains("files reviewed")
                        || label.contains("File 100 line") || label.hasPrefix("fixture-") {
                        if samples.count < 30 {
                            samples.append("\(element.elementType) \(label.prefix(100))")
                        }
                        // An unrecognized filename must not disappear from the count.
                        if label.hasPrefix("fixture-") && element.children.isEmpty {
                            names.append(String(label.prefix(100)))
                        }
                        for row in label.split(whereSeparator: { $0.isNewline }) {
                            let text = String(row)
                            if text.contains("files ·") { totals.insert(text) }
                            if text.contains("files reviewed") { progress.insert(text) }
                            if names.last == "fixture-100.txt", let line = capture(boundary, in: text) {
                                lines.append(line)
                            }
                        }
                    }
                    pending.append(contentsOf: element.children.reversed())
                }
                if totals == ["100 files · +2000 −0"],
                   progress == ["0 of 100 files reviewed"],
                   names == expected,
                   lines == ["File 100 line 1", "File 100 line 20"] {
                    return clock.systemUptime - start
                }
                failure = "totals=\(totals) progress=\(progress) boundaries=\(lines) "
                    + "samples=\(samples) names(\(names.count))=\(names)"
            } catch {
                lastSnapshotError = error as NSError
            }
            RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.025))
        } while clock.systemUptime - start < timeout
        if let error = lastSnapshotError {
            // XCTest descriptions can include the entire accessibility hierarchy.
            let snapshotReason = #"(?i)\b(timed out|timeout|no matches found|ambiguous match|multiple matches found|multiple matching elements|stale element|invalid element|not running|connection interrupted|connection invalidated|not hittable)\b"#
            let message = error.localizedFailureReason ?? error.localizedDescription
            let reason = message.range(of: snapshotReason, options: .regularExpression)
                .map { String(message[$0]) } ?? "unclassified"
            failure += " lastSnapshotError domain=\(error.domain) code=\(error.code) reason=\(reason)"
        }
        XCTFail("incompleteDiff \(failure)")
        throw CodeMeasurementError.incompleteDiff
    }

    func checkCodeKeyboard(withFile: Bool, withActions: Bool = true) {
        if withActions {
            let sidebar = text("Give the sidebar a search box")
            reveal(sidebar)
            sidebar.tap()
        } else {
            let deny = button("Deny")
            reveal(deny)
            deny.tap()
            XCTAssertTrue(deny.waitForNonExistence(timeout: timeout))
            let chipRow = text("Tighten the composer's chip row")
            reveal(chipRow)
            chipRow.tap()
        }
        wait(field("Message the code agent…"))
        for prefix in ["Diff", "Pull requests"] {
            let action = web.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", prefix)).element
            if withActions {
                wait(action)
            } else {
                XCTAssertTrue(action.waitForNonExistence(timeout: timeout))
            }
        }
        let ending = "was cut from the same one."
        if withFile { chooseFile(cancel: false) }
        let caption = withFile ? "file notool\nsecond" : "text notool\nsecond"
        let replies = main.staticTexts.matching(NSPredicate(format: "label ENDSWITH %@", ending))
        XCTAssertEqual(replies.count, 0, "Use a fresh Code mock for each caption")
        editMultiline(caption, action: "Send")
        dismissKeyboard()
        XCTAssertEqual(draft.value as? String, caption)
        reachable(button("Send"))
        draft.tap()
        let send = button("Send")
        checkKeyboardBounds(send)
        XCTAssertTrue(send.isEnabled)
        send.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5)).tap()
        wait(replies.element)
        waitForTurnEnd()
        XCTAssertEqual(replies.count, 1)
        XCTAssertEqual(main.staticTexts.matching(NSPredicate(format: "label == %@", caption)).count, 1)
        XCTAssertFalse(button("Remove \(fileName)").exists)
        if keyboard.exists { dismissKeyboard() }
    }

    private func openFilesPicker() -> XCUIElement? {
        button("Attach an image or a file").tap()
        // The native menu and offscreen HTML input share a label. Live
        // indices can disappear between counting matches and reading frames.
        let deadline = Date().addingTimeInterval(timeout)
        var visible: [CGVector] = []
        repeat {
            visible.removeAll()
            if let snapshot = try? app.snapshot() {
                let screen = snapshot.frame
                var pending = snapshot.children
                while let item = pending.popLast() {
                    pending.append(contentsOf: item.children)
                    guard item.elementType == .button, item.isEnabled,
                          ["Choose File", "Choose Files"].contains(item.label) else { continue }
                    let frame = item.frame
                    let center = CGPoint(x: frame.midX, y: frame.midY)
                    if !frame.isEmpty && screen.contains(center) {
                        visible.append(CGVector(dx: center.x - screen.minX, dy: center.y - screen.minY))
                    }
                }
            }
            if visible.count == 1 { break }
            RunLoop.current.run(until: Date().addingTimeInterval(0.1))
        } while Date() < deadline
        XCTAssertEqual(visible.count, 1, "Expected one visible Files menu item")
        guard visible.count == 1, let offset = visible.first else { return nil }
        app.coordinate(withNormalizedOffset: .zero).withOffset(offset).tap()
        let cancelButton = app.buttons["Cancel"]
        wait(cancelButton)
        return cancelButton
    }

    func chooseFile(cancel: Bool) {
        guard let cancelButton = openFilesPicker() else { return }
        if cancel {
            cancelButton.tap()
        } else {
            let file = app.descendants(matching: .any).matching(
                NSPredicate(format: "label BEGINSWITH %@", "mobile-fixture")
            ).firstMatch
            reachable(file)
            file.tap()
            let open = app.buttons["Open"]
            if open.waitForExistence(timeout: 1) { open.tap() }
        }
        XCTAssertTrue(cancelButton.waitForNonExistence(timeout: timeout))
        let remove = button("Remove \(fileName)")
        if cancel { XCTAssertFalse(remove.exists) } else { wait(remove) }
        XCTAssertFalse(stop.exists)
    }

    func removeFile() {
        let remove = button("Remove \(fileName)")
        remove.tap()
        XCTAssertTrue(remove.waitForNonExistence(timeout: timeout))
    }

    private func pickedImages(_ name: String) -> XCUIElementQuery {
        web.images.matching(NSPredicate(format: "label == %@", name))
    }

    private func removeButtons(_ name: String) -> XCUIElementQuery {
        web.buttons.matching(NSPredicate(format: "label == %@", "Remove \(name)"))
    }

    func assertTray(_ names: [String]) {
        let chips = web.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Remove '"))
        XCTAssertEqual(chips.allElementsBoundByIndex.map(\.label), names.map { "Remove \($0)" })
    }

    func measurePickerReturn(name: String, thumbnail: Bool) throws -> TimeInterval {
        let images = pickedImages(name)
        let remove = removeButtons(name)
        XCTAssertEqual(images.count, 0)
        XCTAssertEqual(remove.count, 0)
        let target = thumbnail ? images.firstMatch : remove.firstMatch
        let cancel = try XCTUnwrap(openFilesPicker())
        // Files repeats the cell label on child elements in grid and list
        // views. Count rows only, allowing hidden extensions and metadata.
        let stem = (name as NSString).deletingPathExtension
        let matches = app.cells.matching(NSPredicate(
            format: "label IN %@ OR label BEGINSWITH %@ OR label BEGINSWITH %@",
            [name, stem] as NSArray, name + ",", stem + ","
        ))
        wait(matches.firstMatch)
        guard matches.count == 1 else { throw PickerError.ambiguousFile(name) }
        reachable(matches.element)
        matches.element.tap()

        // Files can replace Cancel with Open or dismiss immediately. A
        // fixed wait for confirmation would swallow the thumbnail interval.
        let clock = ProcessInfo.processInfo
        let open = app.buttons["Open"]
        let deadline = clock.systemUptime + timeout
        var confirmed = false
        while cancel.exists || open.exists {
            if clock.systemUptime >= deadline { throw PickerError.dismissalTimeout }
            if !confirmed && open.exists && open.isEnabled && open.isHittable {
                open.tap()
                confirmed = true
            } else {
                RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.01))
            }
        }
        let start = clock.systemUptime
        let onFirstQuery = target.exists
        var observed = onFirstQuery
        while !observed {
            if clock.systemUptime - start >= timeout {
                throw PickerError.missingAttachment(name, thumbnail: thumbnail)
            }
            RunLoop.current.run(until: Date(timeIntervalSinceNow: 0.01))
            observed = target.exists
        }
        let elapsed = clock.systemUptime - start
        XCTContext.runActivity(named: "\(name) present on first return query: \(onFirstQuery)") { _ in
            XCTAssertEqual(remove.count, 1)
            XCTAssertEqual(images.count, thumbnail ? 1 : 0)
        }
        XCTAssertFalse(stop.exists)
        return elapsed
    }

    private enum PickerError: Error {
        case ambiguousFile(String)
        case dismissalTimeout
        case missingAttachment(String, thumbnail: Bool)
    }

    func removePickedFile(_ name: String) {
        let remove = removeButtons(name)
        XCTAssertEqual(remove.count, 1)
        remove.element.tap()
        XCTAssertTrue(remove.firstMatch.waitForNonExistence(timeout: timeout))
        XCTAssertTrue(pickedImages(name).firstMatch.waitForNonExistence(timeout: timeout))
    }

    func openVisibleChat(_ title: String) {
        reveal(text(title))
        open(title)
    }

    func cancelSwipe(_ title: String) {
        let row = text(title)
        reveal(row)
        let start = row.coordinate(withNormalizedOffset: CGVector(dx: 0.6, dy: 0.5))
        start.press(forDuration: 0.1, thenDragTo: start.withOffset(CGVector(dx: -14, dy: 0)),
                    withVelocity: .slow, thenHoldForDuration: 0.3)
        XCTAssertTrue(rowExists(title))
        XCTAssertFalse(button("Cancel").exists)
        // WebKit reports Rename hittable even when the row clips it.
        // The full-width search field and rows share a trailing edge.
        // The tray starts just inside the row's one-point border.
        let edge = field("Search messages").frame.maxX - 1
        XCTAssertGreaterThan(edge, 0)
        let titleY = row.frame.midY
        guard let snapshot = try? main.snapshot() else {
            XCTFail("Could not inspect the swipe trays")
            return
        }
        var pending = snapshot.children
        var actions: [String] = []
        while let item = pending.popLast() {
            pending.append(contentsOf: item.children)
            guard item.elementType == .button, ["Rename", "Delete"].contains(item.label) else { continue }
            let frame = item.frame
            XCTAssertGreaterThanOrEqual(frame.minX, edge - 1, "Exposed \(item.label) at \(frame)")
            if !frame.isEmpty && frame.minY <= titleY && titleY < frame.maxY {
                actions.append(item.label)
            }
        }
        XCTAssertEqual(actions.sorted(), ["Delete", "Rename"], "Missing swipe actions for \(title)")
    }

    private func pull() {
        let start = main.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.2))
        start.press(forDuration: 0.1, thenDragTo: start.withOffset(CGVector(dx: 0, dy: 180)))
    }

    func checkPullRecovery() {
        let search = field("Search messages")
        reachable(search)
        let top = search.frame.minY
        let more = button("Load more")
        let pageTwo = text("Nightly dependency audit")
        func paginate() {
            XCTAssertFalse(pageTwo.exists)
            reveal(more)
            XCTAssertTrue(more.wait(for: \.isEnabled, toEqual: true, timeout: timeout))
            more.tap()
            wait(pageTwo)
            // Pull requires scrollTop == 0. A partially exposed search
            // field can already be hittable while the list is still scrolled.
            for _ in 0..<8 {
                if search.isHittable && search.frame.minY >= top { break }
                main.swipeDown()
            }
            reachable(search)
            XCTAssertEqual(search.frame.minY, top, accuracy: 1)
        }
        paginate()
        // The drawer trial injects a single page-one failure after pagination.
        pull()
        let failure = web.staticTexts.matching(NSPredicate(
            format: "label BEGINSWITH 'Failed to list sessions:' AND label CONTAINS 'database is locked'"
        )).element
        wait(failure)
        XCTAssertTrue(pageTwo.exists)
        XCTAssertTrue(more.isEnabled)
        // A running spinner suppresses the next pull. A second reload after
        // success checks that the success path releases the same gate.
        for attempt in 1...2 {
            pull()
            XCTAssertTrue(pageTwo.waitForNonExistence(timeout: 5))
            XCTAssertTrue(rowExists("Seeded example chat"))
            if attempt == 1 {
                // The fixed error toast can cover Load more even after
                // the list has returned to page one on a small phone.
                XCTAssertTrue(failure.waitForNonExistence(timeout: timeout))
                paginate()
            }
        }
    }

    func waitForPermission() {
        wait(button("Allow once"))
        XCTAssertEqual(web.buttons.matching(NSPredicate(format: "label == 'Allow once'")).count, 1)
    }

    func checkInterruptedPermission() {
        wait(main.staticTexts.matching(NSPredicate(
            format: "label CONTAINS 'when the app closed. Review the chat before trying again.'"
        )).element)
        let dismiss = button("Dismiss")
        wait(dismiss)
        XCTAssertFalse(button("Allow once").exists)
        dismiss.tap()
        XCTAssertTrue(dismiss.waitForNonExistence(timeout: timeout))
        XCTAssertFalse(button("Allow once").exists)
        XCTAssertFalse(stop.exists)
    }
}
