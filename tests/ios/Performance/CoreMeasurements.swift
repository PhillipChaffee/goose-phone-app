import XCTest

final class CoreMeasurements: XCTestCase {
    @MainActor
    func testReplayAndWarmOpen() async throws {
        continueAfterFailure = false
        let invocation = UUID()
        let phone = Phone()
        phone.app.terminate()
        try await reset("seeded", invocation: invocation)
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
