import XCTest

final class GooseTests: XCTestCase {
    @MainActor
    func testConnectSendReplayAndSwipe() throws {
        continueAfterFailure = false
        let phone = try Phone(.goose)
        let seed = "Seeded example chat"
        let certificate = "Tailscale certificate rotation"
        let question = "What files are in my project?"
        // The final Markdown paragraph contains a strikethrough before this suffix.
        let finalText = "else you'd like me to look at?"

        phone.app.launch()
        try phone.connectGoose()
        XCTAssertTrue(phone.rowExists(seed))
        XCTAssertTrue(phone.rowExists(certificate))
        phone.open(seed)
        phone.waitForTranscript(question)
        phone.send("notool")
        phone.waitForAnswerSuffix(finalText)
        phone.waitForTurnEnd()
        phone.returnToChats()
        phone.open(certificate)
        phone.waitForTranscript("The phone cannot reach the server since the certificate rotated.")
        phone.returnToChats()

        let beforeSwipe = phone.refreshChats()
        phone.swipeDelete(certificate)
        phone.cancelDelete()
        let afterCancel = phone.refreshChats()
        XCTAssertNotEqual(beforeSwipe, afterCancel)
        let seedVisibleAfterCancel = phone.rowExists(seed)
        let certificateVisibleAfterCancel = phone.rowExists(certificate)
        XCTAssertTrue(seedVisibleAfterCancel && certificateVisibleAfterCancel)

        phone.swipeDelete(certificate)
        phone.confirmDelete()
        _ = phone.refreshChats()
        let deletedRowExistsAfterRefresh = phone.rowExists(certificate)
        XCTAssertFalse(deletedRowExistsAfterRefresh)
        XCTAssertTrue(phone.rowExists(seed))
        phone.open(seed)
        phone.waitForAnswerSuffix(finalText)
        let replayedPromptCount = phone.transcriptCount("notool")
        let replayedSeedQuestionCount = phone.transcriptCount(question)
        let completedAnswerAppearsOnce = phone.answerSuffixCount(finalText) == 1
        XCTAssertEqual(replayedPromptCount, 1)
        XCTAssertEqual(replayedSeedQuestionCount, 1)
        XCTAssertTrue(completedAnswerAppearsOnce)
    }
}
