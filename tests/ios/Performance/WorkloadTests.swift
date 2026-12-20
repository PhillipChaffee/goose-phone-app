import XCTest

final class WorkloadTests: XCTestCase {
    #if targetEnvironment(simulator)
    @MainActor
    func testAttachments() async throws {
        continueAfterFailure = false
        let mode = ProcessInfo.processInfo.environment["GOOSE_PERF_PICKER"] ?? "image"
        let invocation = UUID()
        let phone = Phone()
        phone.app.terminate()
        try await reset("seeded", invocation: invocation)
        let files = try pickerFiles(mode: mode, invocation: invocation)
        phone.app.launch()
        phone.checkBlankGooseSettings()
        phone.connectSimulatorGoose()
        phone.open("Seeded example chat")
        phone.waitForReplayReadiness()
        try await checkStreamCounts(invocation, prompts: 0)
        phone.assertTray([])

        var seconds: [String: TimeInterval] = [:]
        if mode == "image" {
            let name = try XCTUnwrap(files.first)
            for cycle in 1...10 {
                seconds["cycle-\(cycle)"] = try phone.measurePickerReturn(name: name, thumbnail: true)
                phone.assertTray([name])
                phone.removePickedFile(name)
                phone.assertTray([])
            }
        } else {
            for (index, name) in files.enumerated() {
                seconds["file-\(index + 1)"] = try phone.measurePickerReturn(name: name, thumbnail: false)
                phone.assertTray(Array(files.prefix(index + 1)))
            }
            for (index, name) in files.enumerated() {
                phone.removePickedFile(name)
                phone.assertTray(Array(files.dropFirst(index + 1)))
            }
        }
        try await checkStreamCounts(invocation, prompts: 0)
        try attachSeconds(seconds, name: "\(invocation)-picker-\(mode)-seconds.json")
    }

    private enum Mode: String {
        case resume, close, silent
    }

    @MainActor
    func testRecovery() async throws {
        continueAfterFailure = false
        let requested = ProcessInfo.processInfo.environment["GOOSE_PERF_RECOVERY"] ?? "close"
        let mode = try XCTUnwrap(Mode(rawValue: requested))
        let invocation = UUID()
        let phone = Phone()
        phone.app.terminate()
        try await reset("recovery", invocation: invocation)
        phone.app.launch()
        phone.checkBlankGooseSettings()
        phone.connectSimulatorGoose(port: 4386)
        phone.open("Seeded example chat")
        phone.waitForReplayReadiness()
        let expected = ["question", "completed-tool", "answer"]
        XCTAssertEqual(phone.replaySample()?.events, expected)
        let initial = try await recoveryCounts(invocation)
        XCTAssertEqual(initial.proxyAttempts, 1)
        XCTAssertEqual(initial.loads, 1)
        XCTAssertEqual(initial.prompts, 0)
        XCTAssertNil(initial.firstRetryMS)

        let clock = ProcessInfo.processInfo
        var seconds: [String: TimeInterval] = [:]
        let start: TimeInterval
        if mode == .resume {
            XCUIDevice.shared.press(.home)
            XCTAssertTrue(phone.app.wait(for: .runningBackground, timeout: 10)
                          || phone.app.state == .runningBackgroundSuspended)
            start = clock.systemUptime
            phone.app.activate()
            XCTAssertEqual(phone.app.state, .runningForeground)
        } else {
            try await transport(mode.rawValue, invocation: invocation)
            let detectionStart = clock.systemUptime
            let timeout: TimeInterval = mode == .silent ? 120 : 30
            var observed = try await recoveryCounts(invocation)
            while observed.firstRetryMS == nil && clock.systemUptime - detectionStart < timeout {
                try await Task.sleep(nanoseconds: 250_000_000)
                observed = try await recoveryCounts(invocation)
            }
            start = clock.systemUptime
            try await transport("restore", invocation: invocation)
            seconds["first-retry"] = try XCTUnwrap(observed.firstRetryMS, "No retry during loss") / 1000
            XCTAssertGreaterThan(observed.proxyAttempts, initial.proxyAttempts)
            XCTAssertEqual(observed.loads, initial.loads)
            XCTAssertEqual(observed.prompts, 0)
        }

        repeat {
            let counts = try await recoveryCounts(invocation)
            XCTAssertEqual(counts.prompts, 0)
            XCTAssertTrue((1...2).contains(counts.loads))
            if mode == .resume || counts.loads == 2,
               let sample = phone.replaySample(), sample.ready, sample.events == expected {
                seconds["ready"] = clock.systemUptime - start
                break
            }
            try await Task.sleep(nanoseconds: 100_000_000)
        } while clock.systemUptime - start < 45
        _ = try XCTUnwrap(seconds["ready"], "Incomplete replay or unusable composer")

        let prompt = "notool probe \(invocation.uuidString.prefix(8))"
        let ending = "else you'd like me to look at?"
        XCTAssertEqual(phone.transcriptCount(prompt), 0)
        XCTAssertEqual(phone.answerSuffixCount(ending), 0)
        let send = phone.preparePrompt(prompt)
        let probeStart = clock.systemUptime
        send.tap()
        phone.waitForAnswerSuffix(ending)
        phone.waitForReplayReadiness()
        seconds["probe"] = clock.systemUptime - probeStart
        XCTAssertEqual(phone.transcriptCount(prompt), 1)
        XCTAssertEqual(phone.answerSuffixCount(ending), 1)
        let completed = try await recoveryCounts(invocation)
        XCTAssertEqual(completed.prompts, 1)
        XCTAssertTrue((1...2).contains(completed.loads))
        let retries = completed.proxyAttempts - initial.proxyAttempts
        let attempts = "Proxy attempts \(initial.proxyAttempts) to \(completed.proxyAttempts)"
        XCTContext.runActivity(named: "\(attempts), loads \(completed.loads), prompts \(completed.prompts)") { _ in
            XCTAssertGreaterThanOrEqual(retries, mode == .resume ? 0 : 1)
            XCTAssertTrue(completed.recoveryRequestsMatch, "Unexpected reload or probe in the original chat")
        }
        try attachSeconds(seconds, name: "\(invocation)-recovery-\(mode.rawValue)-seconds.json")
    }
    #endif
}
