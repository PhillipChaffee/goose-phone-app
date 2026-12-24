import Foundation

enum MockService: String {
    case goose = "PILOT_MOCK_URL"
    case code = "PILOT_CODE_URL"
    case controller = "PILOT_CONTROLLER_URL"
    case recovery = "PILOT_RECOVERY_URL"

    var port: Int {
        switch self {
        case .goose: return 3285
        case .code: return 4399
        case .controller: return 4385
        case .recovery: return 4386
        }
    }
}

// Keep private origins out of configuration errors and shared schemes.
enum MockRouteError: Error {
    case missing(MockService), invalid(MockService), reused(MockService)
}

struct MockRoutes {
    private var origins: [MockService: URL] = [:]

    init(_ services: [MockService]) throws {
        #if targetEnvironment(simulator)
        try self.init(services, simulator: true, environment: [:])
        #else
        try self.init(services, simulator: false, environment: ProcessInfo.processInfo.environment)
        #endif
    }

    init(_ services: [MockService], simulator: Bool, environment: [String: String]) throws {
        for service in services {
            let origin: URL
            if simulator {
                guard let local = URL(string: "http://127.0.0.1:\(service.port)")
                else { throw MockRouteError.invalid(service) }
                origin = local
            } else {
                guard let raw = environment[service.rawValue] else { throw MockRouteError.missing(service) }
                origin = try Self.deviceOrigin(raw, service: service)
            }
            guard !origins.values.contains(origin) else { throw MockRouteError.reused(service) }
            origins[service] = origin
        }
    }

    func origin(_ service: MockService) throws -> URL {
        guard let url = origins[service] else { throw MockRouteError.missing(service) }
        return url
    }

    // The operator supplies authenticated private HTTPS routes to isolated
    // mocks. URL parsing cannot establish the network's access controls.
    private static func deviceOrigin(_ raw: String, service: MockService) throws -> URL {
        guard let parts = URLComponents(string: raw),
              parts.scheme == "https", let host = parts.host?.lowercased(),
              host != "localhost", !host.hasSuffix(".localhost"),
              !host.hasPrefix("127."),
              host.range(of: #"^(?:[a-z0-9](?:[a-z0-9-]*[a-z0-9])?\.)+[a-z][a-z0-9-]*[a-z0-9]$"#,
                         options: .regularExpression) != nil,
              (1...65535).contains(parts.port ?? 443)
        else { throw MockRouteError.invalid(service) }
        let address = "https://" + host + (parts.port.map { ":\($0)" } ?? "")
        guard raw.lowercased() == address || raw.lowercased() == address + "/",
              let url = URL(string: parts.port == 443 ? "https://" + host : address)
        else { throw MockRouteError.invalid(service) }
        return url
    }
}
