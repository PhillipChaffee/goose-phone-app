import Foundation
import XCTest

private struct WorkloadManifest: Decodable {
    let version: Int
    let scenarios: [String: Workload]
}

private struct Workload: Codable, Equatable {
    let items, chunks, interval_ms, batch: Int
    let files, changed_lines, answer_delay_ms, load_delay_ms: Int
    let bytes: Int
    let digest: String
}

private struct ResetRequest: Codable, Equatable {
    let version: Int
    let scenario: String
    let invocation: String
}

private struct ResetReceipt: Decodable {
    let ready: Bool
}

// The controller accepts a reset only once per invocation. A redirect must
// never replay that request or forward it outside the Simulator's loopback.
private final class LoopbackOnly: NSObject, URLSessionTaskDelegate {
    func urlSession(
        _ session: URLSession, task: URLSessionTask,
        willPerformHTTPRedirection response: HTTPURLResponse,
        newRequest request: URLRequest,
        completionHandler: @escaping @Sendable (URLRequest?) -> Void
    ) {
        completionHandler(nil)
    }
}

extension CoreMeasurements {
    @MainActor
    private func post(_ path: String, body: Data) async throws -> Data {
        let url = try XCTUnwrap(URL(string: "http://127.0.0.1:4385/\(path)"))
        var request = URLRequest(url: url, timeoutInterval: 30)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = body
        let session = URLSession(configuration: .ephemeral)
        defer { session.invalidateAndCancel() }
        let (data, response) = try await session.data(for: request, delegate: LoopbackOnly())
        guard (response as? HTTPURLResponse)?.statusCode == 200,
              response.mimeType == "application/json"
        else { throw ResetError.controllerRejectedReset }

        return data
    }

    @MainActor
    func calibrationScenario(allowing control: String) throws -> String {
        let scenario = ProcessInfo.processInfo.environment["GOOSE_PERF_SCENARIO"] ?? "seeded"
        guard scenario == "seeded" || scenario == control else { throw ResetError.invalidScenario }
        return scenario
    }

    @MainActor
    func replayLoads(_ invocation: UUID) async throws -> Int {
        let counts = try await requestCounts(invocation)
        XCTAssertEqual(counts.prompts, 0)
        return counts.loads
    }

    @MainActor
    func checkStreamCounts(_ invocation: UUID, prompts: Int) async throws {
        let counts = try await requestCounts(invocation)
        XCTAssertEqual(counts.loads, 1)
        XCTAssertEqual(counts.prompts, prompts)
    }

    @MainActor
    private func requestCounts(_ invocation: UUID) async throws -> RequestCounts {
        let body = try JSONEncoder().encode(["invocation": invocation.uuidString])
        let response = try await post("counts", body: body)
        let counts = try JSONDecoder().decode(RequestCounts.self, from: response)
        XCTAssertEqual(counts.invocation, invocation.uuidString)
        return counts
    }

    @MainActor
    func reset(_ scenario: String, invocation: UUID) async throws {
        #if targetEnvironment(simulator)
        let resource = try XCTUnwrap(Bundle(for: CoreMeasurements.self)
            .url(forResource: "v1", withExtension: "json"))
        let decoder = JSONDecoder()
        let manifest = try decoder.decode(WorkloadManifest.self, from: Data(contentsOf: resource))
        let expected = try XCTUnwrap(manifest.scenarios[scenario], "Unknown workload")
        guard manifest.version == 1,
              expected.answer_delay_ms == (scenario == "answer-delay" ? 500 : 0),
              expected.load_delay_ms == (scenario == "load-delay" ? 500 : 0),
              expected.digest.utf8.count == 64,
              expected.digest.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) })
        else { throw ResetError.invalidManifest }

        let identity = ResetRequest(version: manifest.version, scenario: scenario,
                                    invocation: invocation.uuidString)
        let data = try await post("reset", body: JSONEncoder().encode(identity))
        guard try decoder.decode(ResetRequest.self, from: data) == identity,
              try decoder.decode(ResetReceipt.self, from: data).ready,
              try decoder.decode(Workload.self, from: data) == expected
        else { throw ResetError.unconfirmedWorkload }

        // Keep only known synthetic fields, even if the controller adds diagnostics.
        let evidence = ResetEvidence(request: identity, workload: expected)
        let attachment = XCTAttachment(data: try JSONEncoder().encode(evidence),
                                       uniformTypeIdentifier: "public.json")
        attachment.name = "workload-\(scenario)-\(invocation.uuidString).json"
        attachment.lifetime = .keepAlways
        add(attachment)
        #else
        throw XCTSkip("Workload reset requires the iOS Simulator loopback controller")
        #endif
    }
}

private enum ResetError: Error {
    case invalidScenario, invalidManifest, controllerRejectedReset, unconfirmedWorkload
}

private struct ResetEvidence: Encodable {
    let request: ResetRequest
    let workload: Workload
}

private struct RequestCounts: Decodable {
    let invocation: String
    let loads, prompts: Int
}
