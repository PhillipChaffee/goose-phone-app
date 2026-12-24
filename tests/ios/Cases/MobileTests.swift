import XCTest

// Each method starts with a clean install and its own mocks (docs/refactor/device.md).
final class MobileTests: XCTestCase {
    private let seed = "Seeded example chat"

    @MainActor
    func testKeyboardAndFollow() throws {
        continueAfterFailure = false
        let phone = try Phone(.goose, .code)
        phone.app.launch()
        try phone.connectMockGoose()
        phone.openVisibleChat(seed)
        // Give the largest screen enough history to scroll before the timed turn.
        phone.send("notool history")
        phone.waitForAnswerSuffix("else you'd like me to look at?")
        phone.waitForTurnEnd()
        phone.send("slow notool paragraphs")
        phone.editMultiline("first\nsecond", action: "Stop")
        phone.dismissKeyboard()
        phone.checkFollowWhileStreaming()
        phone.refocusAndStop()
        XCTAssertEqual(phone.draft.value as? String, "first\nsecond")
        XCTAssertEqual(phone.transcriptCount("slow notool paragraphs"), 1)
        phone.returnToChats()
        phone.navigate("Settings")
        try phone.connectCode(fromConnectedGoose: true)
        phone.checkCodeKeyboard(withFile: true)
    }

    @MainActor
    func testDrawerAndRefresh() throws {
        continueAfterFailure = false
        let phone = try Phone(.goose)
        phone.app.launch()
        try phone.connectMockGoose()
        phone.checkPullRecovery()
        for destination in ["Code", "Recipes", "Skills", "Scheduler", "Extensions", "Settings", "Chats"] {
            phone.navigate(destination)
        }
        let certificate = "Tailscale certificate rotation"
        phone.cancelSwipe(certificate)
        phone.swipeDelete(certificate)
        phone.cancelDelete()
        XCTAssertTrue(phone.rowExists(certificate))
        phone.openVisibleChat(seed)
        phone.waitForTranscript("What files are in my project?")
        phone.returnToChats()
        XCTAssertTrue(phone.rowExists(certificate))
    }

    @MainActor
    func testPickerCancellation() throws {
        continueAfterFailure = false
        let phone = try Phone(.goose)
        phone.app.launch()
        try phone.connectMockGoose()
        phone.openVisibleChat(seed)
        phone.editMultiline("first\nsecond", action: "Send")
        phone.dismissKeyboard()
        phone.chooseFile(cancel: true)
        XCTAssertEqual(phone.draft.value as? String, "first\nsecond")
        phone.chooseFile(cancel: false)
        phone.removeFile()
        XCTAssertEqual(phone.draft.value as? String, "first\nsecond")
        XCTAssertEqual(phone.transcriptCount("first\nsecond"), 0)
    }

    @MainActor
    func testResumeDuringApproval() throws {
        continueAfterFailure = false
        let phone = try Phone(.goose)
        phone.app.launch()
        try phone.connectMockGoose()
        phone.openVisibleChat(seed)
        let prompt = "inspect system"
        phone.send(prompt)
        phone.waitForPermission()
        XCUIDevice.shared.press(.home)
        XCTAssertTrue(phone.app.wait(for: .runningBackground, timeout: 10)
            || phone.app.state == .runningBackgroundSuspended)
        phone.app.activate()
        phone.waitForPermission()
        XCTAssertEqual(phone.transcriptCount(prompt), 1)
        phone.app.terminate()
        phone.app.launch()
        try phone.reconnectGoose()
        phone.openVisibleChat(seed)
        phone.waitForTranscript(prompt)
        phone.checkInterruptedPermission()
        XCTAssertEqual(phone.transcriptCount(prompt), 1)
    }
}

final class IndependentBackendTests: XCTestCase {
    @MainActor
    func testCodeWithoutGoose() throws {
        continueAfterFailure = false
        let phone = try Phone(.code)
        phone.app.launch()
        try phone.connectCode(fromConnectedGoose: false)
        phone.checkCodeKeyboard(withFile: false)
    }

    @MainActor
    func testCodeWithFileWithoutGoose() throws {
        continueAfterFailure = false
        let phone = try Phone(.code)
        phone.app.launch()
        try phone.connectCode(fromConnectedGoose: false)
        phone.checkCodeKeyboard(withFile: true)
    }

    @MainActor
    func testCodeWithUnreachableGoose() throws {
        continueAfterFailure = false
        let phone = try Phone(.goose, .code)
        phone.app.launch()
        try phone.connectWithUnavailablePeer(gooseAvailable: false)
        phone.checkCodeKeyboard(withFile: false, withActions: false)
    }

    @MainActor
    func testGooseWithUnreachableCode() throws {
        continueAfterFailure = false
        let phone = try Phone(.goose, .code)
        phone.app.launch()
        try phone.connectWithUnavailablePeer(gooseAvailable: true)
        phone.openVisibleChat("Seeded example chat")
        phone.send("notool")
        phone.waitForAnswerSuffix("else you'd like me to look at?")
        phone.waitForTurnEnd()
        XCTAssertEqual(phone.transcriptCount("notool"), 1)
    }
}
