import XCTest

final class CoreMeasurements: XCTestCase {
    @MainActor
    func testLaunchAndConnect() throws {
        continueAfterFailure = false
        let phone = try Phone(.goose, .controller)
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

        let save = try phone.prepareGooseConnection()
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
        let phone = try Phone(.goose, .controller)
        phone.app.terminate()
        let cadences = ["even", "burst", "slow"]
        let scenario = try calibrationScenario(allowing: "answer-delay", workloads: cadences)
        try await reset(scenario, invocation: invocation)
        phone.app.launch()
        try phone.connectGoose()
        phone.open("Seeded example chat")
        phone.waitForReplayReadiness()
        XCTAssertEqual(phone.replaySample()?.answerCopies, 1)
        try await checkStreamCounts(invocation, prompts: 0)

        if cadences.contains(scenario) {
            try await measureCompletedStream(phone, invocation: invocation, slow: scenario == "slow")
            return
        }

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

    // These profiles run to completion. The seeded second turn above still
    // measures Stop while the response is in progress.
    @MainActor
    private func measureCompletedStream(_ phone: Phone, invocation: UUID, slow: Bool) async throws {
        let prompt = "notool"
        let lineMarker = #"\bLine [0-9]+\b"#
        let slowMarker = #"\bchunk [0-9]+ of a very long streaming answer…"#
        let pattern = try NSRegularExpression(pattern: slow ? slowMarker : lineMarker)
        let expected = (1...40).map { slow ? "chunk \($0) of a very long streaming answer…" : "Line \($0)" }
        XCTAssertEqual(phone.transcriptCount(prompt), 0)
        let send = phone.preparePrompt(prompt)
        let clock = ProcessInfo.processInfo
        var observed: [String: TimeInterval] = [:]
        let start = clock.systemUptime
        send.tap()
        // The slow profile alone spends 16 seconds emitting the answer.
        repeat {
            if let sample = phone.chatSnapshot() {
                let elapsed = clock.systemUptime - start
                let echoes = sample.labels.filter { $0 == prompt }.count
                XCTAssertLessThanOrEqual(echoes, 1)
                if echoes == 1 && observed["local-echo"] == nil {
                    observed["local-echo"] = elapsed
                }
                let text = sample.labels.joined(separator: "\n") as NSString
                let markers = pattern.matches(in: text as String, range: NSRange(location: 0, length: text.length))
                    .map { text.substring(with: $0.range) }
                if markers.first == expected.first && observed["first-answer"] == nil {
                    observed["first-answer"] = elapsed
                }
                if sample.ready && echoes == 1 && markers == expected {
                    observed["completion"] = elapsed
                    break
                }
            }
            try await Task.sleep(nanoseconds: 25_000_000)
        } while clock.systemUptime - start < 30

        let echo = try XCTUnwrap(observed["local-echo"])
        let answer = try XCTUnwrap(observed["first-answer"])
        let completion = try XCTUnwrap(observed["completion"], "Expected 40 ordered chunks and enabled Send")
        XCTAssertLessThanOrEqual(echo, answer)
        XCTAssertLessThanOrEqual(answer, completion)
        let ending = try XCTUnwrap(expected.last)
        phone.checkCompletedStream(ending: ending, phase: "before echo count")
        XCTAssertEqual(phone.transcriptCount(prompt), 1)
        try await checkStreamCounts(invocation, prompts: 1)
        phone.checkCompletedStream(ending: ending, phase: "after echo count")
        try attachSeconds(observed, name: "\(invocation.uuidString)-stream-seconds.json")
    }

    @MainActor
    func testReplayAndWarmOpen() async throws {
        continueAfterFailure = false
        let invocation = UUID()
        let phone = try Phone(.goose, .controller)
        phone.app.terminate()
        let histories = ["history-50": 50, "history-200": 200, "history-600": 600]
        let scenario = try calibrationScenario(allowing: "load-delay", workloads: Array(histories.keys))
        let history = try histories[scenario].map { try HistoryReplay(items: $0) }
        let expected = ["question", "completed-tool", "answer"] + (history == nil ? [] : ["complete"])
        try await reset(scenario, invocation: invocation)
        phone.app.launch()
        try phone.connectGoose()
        phone.open("Tailscale certificate rotation")
        phone.waitForTranscript("The phone cannot reach the server since the certificate rotated.")
        phone.waitForReplayReadiness()
        phone.returnToChats()

        for phase in ["server-load", "retained-reopen"] {
            let row = phone.text("Seeded example chat")
            XCTAssertTrue(row.wait(for: \.isHittable, toEqual: true, timeout: 10))
            // Bound the first observation from before the independent request count.
            let countStart = ProcessInfo.processInfo.systemUptime
            let priorLoads = try await replayLoads(invocation)
            let start = ProcessInfo.processInfo.systemUptime
            row.tap()
            var observed: [String: Double] = [:]
            var last = ReplaySample()
            var order: [String] = []
            repeat {
                if let sample = phone.replaySample(history: history) {
                    let elapsed = ProcessInfo.processInfo.systemUptime - start
                    last = sample
                    for event in sample.events where observed[event] == nil {
                        order.append(event)
                        observed[event] = elapsed
                    }
                    if sample.ready && observed["ready"] == nil {
                        observed["ready"] = elapsed
                    }
                    if sample.ready && sample.events == expected { break }
                }
                try await Task.sleep(nanoseconds: 25_000_000)
            } while ProcessInfo.processInfo.systemUptime - start < 15

            try attachSeconds(observed, name: "\(invocation.uuidString)-\(phase)-seconds.json")
            let loads = try await replayLoads(invocation)
            XCTAssertEqual(priorLoads, phase == "server-load" ? 1 : 2, phase)
            if phase == "server-load" {
                let anchor = "Replay \(invocation.uuidString) count-to-tap seconds \(start - countStart)"
                XCTContext.runActivity(named: anchor) { _ in }
            }
            XCTAssertEqual(loads - priorLoads, phase == "server-load" ? 1 : 0, phase)
            XCTAssertEqual(order, expected, phase)
            XCTAssertEqual(last.events, expected, phase)
            XCTAssertEqual(last.answerCopies, 1, phase)
            XCTAssertTrue(last.ready, phase)
            XCTAssertEqual(observed.count, expected.count + 1, phase)
            phone.returnToChats()
        }
    }
}

struct ReplaySample {
    var events: [String] = []
    var answerCopies = 0
    var ready = false

    init(labels: [String] = [], ready: Bool = false, history: HistoryReplay? = nil) {
        self.ready = ready
        if let history {
            (events, answerCopies) = history.observations(labels)
            return
        }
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

struct HistoryReplay {
    private let pattern: NSRegularExpression
    private let expected: [String]
    private let lastAnswer: String

    init(items: Int) throws {
        // WebKit can expose the status separately or alongside the title.
        // Keep incomplete titles in the sequence so an extra pending card fails.
        let historyMarker = #"\b(?:Question|Tool|Answer)\s+[0-9]+(?:\s*Done)?\b|\bDone\b"#
        pattern = try NSRegularExpression(pattern: historyMarker)
        expected = (1...items).map { index in
            switch index % 3 {
            case 1: return "Question\(index)"
            case 2: return "Tool\(index)Done"
            default: return "Answer\(index)"
            }
        }
        // The 50- and 200-item histories end with a tool after the final answer.
        lastAnswer = "Answer\(items - items % 3)"
    }

    func observations(_ labels: [String]) -> ([String], Int) {
        let text = labels.joined(separator: "\n") as NSString
        let markers = pattern.matches(in: text as String, range: NSRange(location: 0, length: text.length))
            .map { text.substring(with: $0.range).filter { !$0.isWhitespace } }
        var events: [String] = []
        var copies = 0
        for marker in markers {
            if marker == "Question1" { events.append("question") }
            if marker == "Tool2Done" { events.append("completed-tool") }
            if marker == lastAnswer {
                events.append("answer")
                copies += 1
            }
        }
        if markers == expected { events.append("complete") }
        return (events, copies)
    }
}
