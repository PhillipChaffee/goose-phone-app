import Foundation
import XCTest

private struct WorkloadManifest: Decodable {
    let version: Int
    let scenarios: [String: Workload]
    let attachments: PickerInputs
}

private struct PickerInputs: Decodable {
    struct File: Codable {
        let name, digest: String
        let bytes: Int
        let width, height: Int?
    }

    struct Tray: Codable {
        let files: [File]
        let bytes: Int
        let digest: String
    }

    let image: File
    let tray: Tray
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

protocol WorkloadFixture where Self: XCTestCase {}

extension CoreMeasurements: WorkloadFixture {}
extension WorkloadTests: WorkloadFixture {}

extension WorkloadFixture {
    func attachSeconds(_ seconds: [String: TimeInterval], name: String) throws {
        try attachJSON(seconds, name: name)
    }

    private func attachJSON<T: Encodable>(_ value: T, name: String) throws {
        let evidence = XCTAttachment(data: try JSONEncoder().encode(value),
                                     uniformTypeIdentifier: "public.json")
        evidence.name = name
        evidence.lifetime = .keepAlways
        add(evidence)
    }

    @MainActor
    private func post(_ path: String, body: Data) async throws -> Data {
        #if targetEnvironment(simulator)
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
        else { throw FixtureError.controllerRejectedRequest }

        return data
        #else
        throw XCTSkip("The loopback controller requires the iOS Simulator")
        #endif
    }

    @MainActor
    func calibrationScenario(allowing control: String, workloads: [String] = []) throws -> String {
        let scenario = ProcessInfo.processInfo.environment["GOOSE_PERF_SCENARIO"] ?? "seeded"
        guard scenario == "seeded" || scenario == control || workloads.contains(scenario)
        else { throw FixtureError.invalidScenario }
        return scenario
    }

    @MainActor
    func replayLoads(_ invocation: UUID) async throws -> Int {
        let counts = try await requestCounts(RequestCounts.self, invocation: invocation)
        XCTAssertEqual(counts.prompts, 0)
        return counts.loads
    }

    @MainActor
    func checkStreamCounts(_ invocation: UUID, prompts: Int) async throws {
        let counts = try await requestCounts(RequestCounts.self, invocation: invocation)
        XCTAssertEqual(counts.loads, 1)
        XCTAssertEqual(counts.prompts, prompts)
    }

    @MainActor
    func transport(_ action: String, invocation: UUID) async throws {
        guard ["close", "silent", "restore"].contains(action) else { throw FixtureError.invalidAction }
        let request = ["invocation": invocation.uuidString, "action": action]
        let data = try await post("transport", body: JSONEncoder().encode(request))
        guard try JSONDecoder().decode([String: String].self, from: data) == request
        else { throw FixtureError.unconfirmedTransport }
    }

    @MainActor
    func recoveryCounts(_ invocation: UUID) async throws -> RecoveryCounts {
        try await requestCounts(RecoveryCounts.self, invocation: invocation)
    }

    @MainActor
    private func requestCounts<T: CountsReceipt>(_ type: T.Type, invocation: UUID) async throws -> T {
        let body = try JSONEncoder().encode(["invocation": invocation.uuidString])
        let response = try await post("counts", body: body)
        let counts = try JSONDecoder().decode(type, from: response)
        guard counts.invocation == invocation.uuidString else { throw FixtureError.staleCounts }
        return counts
    }

    private func workloadManifest() throws -> WorkloadManifest {
        let resource = try XCTUnwrap(Bundle(for: Self.self)
            .url(forResource: "v1", withExtension: "json"))
        return try JSONDecoder().decode(WorkloadManifest.self, from: Data(contentsOf: resource))
    }

    func pickerFiles(mode: String, invocation: UUID) throws -> [String] {
        let inputs = try workloadManifest().attachments
        let name = "\(invocation)-picker-\(mode)-input.json"
        switch mode {
        case "image":
            guard inputs.image.width == 4096, inputs.image.height == 3072,
                  inputs.image.name == "large.png" else { throw FixtureError.invalidManifest }
            try attachJSON(inputs.image, name: name)
            return [inputs.image.name]
        case "tray":
            let files = inputs.tray.files
            let names = files.map(\.name)
            guard names == (1...6).map({ "tray-\($0).txt" }),
                  inputs.tray.bytes == 7_999_999,
                  files.reduce(0, { $0 + $1.bytes }) == inputs.tray.bytes
            else { throw FixtureError.invalidManifest }
            try attachJSON(inputs.tray, name: name)
            return names
        default:
            throw FixtureError.invalidScenario
        }
    }

    @MainActor
    func reset(_ scenario: String, invocation: UUID) async throws {
        #if targetEnvironment(simulator)
        let manifest = try workloadManifest()
        let decoder = JSONDecoder()
        let expected = try XCTUnwrap(manifest.scenarios[scenario], "Unknown workload")
        guard manifest.version == 1,
              expected.answer_delay_ms == (scenario == "answer-delay" ? 500 : 0),
              expected.load_delay_ms == (scenario == "load-delay" ? 500 : 0),
              expected.digest.utf8.count == 64,
              expected.digest.utf8.allSatisfy({ (48...57).contains($0) || (97...102).contains($0) })
        else { throw FixtureError.invalidManifest }

        let identity = ResetRequest(version: manifest.version, scenario: scenario,
                                    invocation: invocation.uuidString)
        let data = try await post("reset", body: JSONEncoder().encode(identity))
        guard try decoder.decode(ResetRequest.self, from: data) == identity,
              try decoder.decode(ResetReceipt.self, from: data).ready,
              try decoder.decode(Workload.self, from: data) == expected
        else { throw FixtureError.unconfirmedWorkload }

        // Keep only known synthetic fields, even if the controller adds diagnostics.
        let evidence = ResetEvidence(request: identity, workload: expected)
        try attachJSON(evidence, name: "workload-\(scenario)-\(invocation.uuidString).json")
        #else
        throw XCTSkip("Workload reset requires the iOS Simulator loopback controller")
        #endif
    }
}

private enum FixtureError: Error {
    case invalidAction, unconfirmedTransport, staleCounts, invalidCounts
    case invalidScenario, invalidManifest, controllerRejectedRequest, unconfirmedWorkload
}

private struct ResetEvidence: Encodable {
    let request: ResetRequest
    let workload: Workload
}

private protocol CountsReceipt: Decodable {
    var invocation: String { get }
}

private struct RequestCounts: CountsReceipt {
    let invocation: String
    let loads, prompts: Int
}

struct RecoveryCounts: CountsReceipt {
    let invocation: String
    let loads, prompts, proxyAttempts: Int
    let firstRetryMS: Double?
    let recoveryRequestsMatch: Bool

    private enum CodingKeys: String, CodingKey {
        case invocation, loads, prompts
        case proxyAttempts = "proxy_attempts"
        case firstRetryMS = "first_retry_ms"
        case recoveryRequestsMatch = "recovery_requests_match"
    }

    init(from decoder: Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        invocation = try fields.decode(String.self, forKey: .invocation)
        loads = try fields.decode(Int.self, forKey: .loads)
        prompts = try fields.decode(Int.self, forKey: .prompts)
        proxyAttempts = try fields.decode(Int.self, forKey: .proxyAttempts)
        // A null reading means no retry yet. An absent field is a broken receipt.
        firstRetryMS = try fields.decode(Double?.self, forKey: .firstRetryMS)
        recoveryRequestsMatch = try fields.decode(Bool.self, forKey: .recoveryRequestsMatch)
        guard loads >= 0, prompts >= 0, proxyAttempts >= 0, (firstRetryMS ?? 0) >= 0
        else { throw FixtureError.invalidCounts }
    }
}
