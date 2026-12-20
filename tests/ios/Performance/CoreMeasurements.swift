import XCTest

final class CoreMeasurements: XCTestCase {
    #if targetEnvironment(simulator)
    @MainActor
    func testLaunchAndConnect() throws {
        continueAfterFailure = false
        let phone = Phone()
        let options = XCTMeasureOptions()
        options.iterationCount = 1
        options.invocationOptions = [.manuallyStart, .manuallyStop]
        var launches: [(UUID, TimeInterval)] = []
        let clock = ProcessInfo.processInfo

        // XCTest can discard an initial pass. Keep Settings untouched across
        // passes so only the retained launch saves configuration.
        measure(metrics: [XCTApplicationLaunchMetric(), XCTClockMetric()], options: options) {
            phone.app.terminate()
            XCTAssertTrue(phone.app.wait(for: .notRunning, timeout: 10))
            let invocation = UUID()
            guard self.resetForLaunch(invocation) else { return }
            self.startMeasuring()
            let start = clock.systemUptime
            phone.app.launch()
            let ready = phone.waitForUsableSettings()
            let elapsed = clock.systemUptime - start
            self.stopMeasuring()
            XCTAssertTrue(ready, "Goose server field unavailable after launch")
            phone.checkBlankGooseSettings()
            launches.append((invocation, elapsed))
        }

        let (invocation, settings) = try XCTUnwrap(launches.popLast())
        let launchKind = launches.isEmpty ? "first-install" : "process-relaunch"
        for (index, launch) in launches.enumerated() {
            let (id, elapsed) = launch
            let kind = index == 0 ? "first-install" : "process-relaunch"
            try attachSeconds(["settings": elapsed], name: "\(id)-launch-\(kind)-warmup-seconds.json")
        }

        let save = phone.prepareGooseConnection()
        let seed = "Seeded example chat"
        let row = phone.text(seed)
        XCTAssertFalse(row.exists)
        let connectStart = clock.systemUptime
        save.tap()
        let populated = row.wait(for: \.isHittable, toEqual: true, timeout: 15)
        let connect = clock.systemUptime - connectStart
        XCTAssertTrue(populated, "Seeded chat unavailable after Save & Connect")
        XCTAssertTrue(phone.rowExists(seed))
        XCTAssertTrue(phone.rowExists("Tailscale certificate rotation"))

        XCUIDevice.shared.press(.home)
        XCTAssertTrue(phone.app.wait(for: .runningBackground, timeout: 10)
                      || phone.app.state == .runningBackgroundSuspended)
        let resumeStart = clock.systemUptime
        phone.app.activate()
        let resumed = row.wait(for: \.isHittable, toEqual: true, timeout: 15)
        let resume = clock.systemUptime - resumeStart
        XCTAssertTrue(resumed, "Seeded chat unavailable on resume")
        XCTAssertEqual(phone.app.state, .runningForeground)
        XCTAssertTrue(phone.rowExists(seed))
        XCTAssertTrue(phone.rowExists("Tailscale certificate rotation"))
        try attachSeconds(["settings": settings, "connect": connect, "resume": resume],
                         name: "\(invocation)-launch-\(launchKind)-seconds.json")
    }

    // measure is synchronous. XCTest's waiter services the run loop while
    // the shared driver validates the receipt for this pass.
    @MainActor
    private func resetForLaunch(_ invocation: UUID) -> Bool {
        let finished = XCTestExpectation(description: "Seeded launch reset")
        var ready = false
        let task = Task { @MainActor in
            defer { finished.fulfill() }
            do {
                try await self.reset("seeded", invocation: invocation)
                ready = true
            } catch {
                XCTFail("Seeded launch reset failed: \(error)")
            }
        }
        guard XCTWaiter.wait(for: [finished], timeout: 35) == .completed else {
            task.cancel()
            XCTFail("Timed out waiting for seeded launch reset")
            return false
        }
        return ready
    }

    @MainActor
    func testStreamAndStop() async throws {
        continueAfterFailure = false
        let invocation = UUID()
        let phone = Phone()
        phone.app.terminate()
        try await reset(try calibrationScenario(allowing: "answer-delay"), invocation: invocation)
        phone.app.launch()
        try phone.connectGoose()
        phone.open("Seeded example chat")
        phone.waitForReplayReadiness()
        XCTAssertEqual(phone.replaySample()?.answerCopies, 1)
        try await checkStreamCounts(invocation, prompts: 0)

        let prompt = "notool"
        let first = "Here's what I found:"
        let ending = "else you'd like me to look at?"
        XCTAssertEqual(phone.transcriptCount(prompt), 0)
        XCTAssertEqual(phone.transcriptCount(first), 0)
        XCTAssertEqual(phone.answerSuffixCount(ending), 0)
        let send = phone.preparePrompt(prompt)
        let clock = ProcessInfo.processInfo
        var observed: [String: TimeInterval] = [:]
        let start = clock.systemUptime
        send.tap()
        repeat {
            // One accessibility snapshot can expose several events together.
            if let sample = phone.chatSnapshot() {
                let elapsed = clock.systemUptime - start
                if observed["local-echo"] == nil && sample.labels.contains(prompt) {
                    observed["local-echo"] = elapsed
                }
                if observed["first-answer"] == nil && sample.labels.contains(first) {
                    observed["first-answer"] = elapsed
                }
                if sample.ready && sample.labels.contains(where: { $0.hasSuffix(ending) }) {
                    observed["completion"] = elapsed
                    break
                }
            }
            try await Task.sleep(nanoseconds: 25_000_000)
        } while clock.systemUptime - start < 15

        try attachSeconds(observed, name: "\(invocation.uuidString)-stream-seconds.json")
        let echo = try XCTUnwrap(observed["local-echo"])
        let answer = try XCTUnwrap(observed["first-answer"])
        let completion = try XCTUnwrap(observed["completion"])
        XCTAssertLessThanOrEqual(echo, answer)
        XCTAssertLessThanOrEqual(answer, completion)
        XCTAssertEqual(phone.transcriptCount(prompt), 1)
        XCTAssertEqual(phone.transcriptCount(first), 1)
        XCTAssertEqual(phone.answerSuffixCount(ending), 1)
        try await checkStreamCounts(invocation, prompts: 1)

        let slow = "slow notool paragraphs"
        let draft = "first\nsecond"
        phone.send(slow)
        phone.editMultiline(draft, action: "Stop")
        phone.dismissKeyboard()
        phone.checkFollowWhileStreaming()
        let recovery = phone.measureStopRecovery()
        try attachSeconds(["recovery": recovery], name: "\(invocation.uuidString)-stop-seconds.json")
        XCTAssertEqual(phone.draft.value as? String, draft)
        XCTAssertEqual(phone.transcriptCount(slow), 1)
        XCTAssertEqual(phone.transcriptCount("Line 1"), 1)
        XCTAssertEqual(phone.answerSuffixCount(ending), 1)
        try await checkStreamCounts(invocation, prompts: 2)
    }

    private func attachSeconds(_ seconds: [String: TimeInterval], name: String) throws {
        let evidence = XCTAttachment(data: try JSONEncoder().encode(seconds),
                                     uniformTypeIdentifier: "public.json")
        evidence.name = name
        evidence.lifetime = .keepAlways
        add(evidence)
    }
    #endif

    @MainActor
    func testReplayAndWarmOpen() async throws {
        continueAfterFailure = false
        let invocation = UUID()
        let phone = Phone()
        phone.app.terminate()
        try await reset(try calibrationScenario(allowing: "load-delay"), invocation: invocation)
        phone.app.launch()
        try phone.connectGoose()
        phone.open("Tailscale certificate rotation")
        phone.waitForTranscript("The phone cannot reach the server since the certificate rotated.")
        phone.waitForReplayReadiness()
        phone.returnToChats()

        for phase in ["server-load", "retained-reopen"] {
            let row = phone.text("Seeded example chat")
            XCTAssertTrue(row.wait(for: \.isHittable, toEqual: true, timeout: 10))
            let priorLoads = try await replayLoads(invocation)
            let start = ProcessInfo.processInfo.systemUptime
            row.tap()
            var observed: [String: Double] = [:]
            var last = ReplaySample()
            var order: [String] = []
            repeat {
                if let sample = phone.replaySample() {
                    let elapsed = ProcessInfo.processInfo.systemUptime - start
                    last = sample
                    for event in sample.events where observed[event] == nil {
                        order.append(event)
                        observed[event] = elapsed
                    }
                    if sample.ready && observed["ready"] == nil {
                        observed["ready"] = elapsed
                    }
                    if sample.ready && sample.events.contains("answer") { break }
                }
                try await Task.sleep(nanoseconds: 25_000_000)
            } while ProcessInfo.processInfo.systemUptime - start < 15

            let evidence = XCTAttachment(data: try JSONEncoder().encode(observed),
                                         uniformTypeIdentifier: "public.json")
            evidence.name = "\(invocation.uuidString)-\(phase)-seconds.json"
            evidence.lifetime = .keepAlways
            add(evidence)
            let loads = try await replayLoads(invocation)
            XCTAssertEqual(loads - priorLoads, phase == "server-load" ? 1 : 0, phase)
            XCTAssertEqual(order, ["question", "completed-tool", "answer"], phase)
            XCTAssertEqual(last.events, ["question", "completed-tool", "answer"], phase)
            XCTAssertEqual(last.answerCopies, 1, phase)
            XCTAssertTrue(last.ready, phase)
            XCTAssertEqual(observed.count, 4, phase)
            phone.returnToChats()
        }
    }
}

struct ReplaySample {
    var events: [String] = []
    var answerCopies = 0
    var ready = false

    init(labels: [String] = [], ready: Bool = false) {
        self.ready = ready
        let text = labels.joined().filter { !$0.isWhitespace }
        let markers = [
            ("question", "Whatfilesareinmyproject?"),
            ("completed-tool", "shell:lsDone"),
            ("answer", "YourprojectcontainsCargo.toml,asrc/directory,andaREADME.")
        ]
        var matches: [(String.Index, String)] = []
        for (event, marker) in markers {
            var remainder = text[...]
            while let range = remainder.range(of: marker) {
                matches.append((range.lowerBound, event))
                remainder = remainder[range.upperBound...]
                if event == "answer" { answerCopies += 1 }
            }
        }
        events = matches.sorted { $0.0 < $1.0 }.map { $0.1 }
    }
}
