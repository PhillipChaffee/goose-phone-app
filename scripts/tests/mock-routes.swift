import Foundation

// Standalone controls. No request leaves the process.
@main
struct MockRouteTests {
    static func main() throws {
        let services: [MockService] = [.goose, .code, .controller, .recovery]
        let device = [
            "PILOT_MOCK_URL": "https://mocks.example.test",
            "PILOT_CODE_URL": "https://mocks.example.test:8443/",
            "PILOT_CONTROLLER_URL": "https://control.example.test",
            "PILOT_RECOVERY_URL": "https://recovery.example.test"
        ]
        let simulator = try MockRoutes(services, simulator: true, environment: device)
        let routes = try MockRoutes(services, simulator: false, environment: device)
        for (service, port, expected) in [
            (MockService.goose, 3285, "https://mocks.example.test"),
            (.code, 4399, "https://mocks.example.test:8443"),
            (.controller, 4385, "https://control.example.test"),
            (.recovery, 4386, "https://recovery.example.test")
        ] {
            let local = try simulator.origin(service)
            precondition(local.absoluteString == "http://127.0.0.1:\(port)")
            let remote = try routes.origin(service)
            precondition(remote.absoluteString == expected)
        }
        let code = try MockRoutes([.code], simulator: false,
                                  environment: ["PILOT_CODE_URL": "https://code.example.test"])
        try reject { _ = try code.origin(.goose) }
        for service in services {
            var missing = device
            missing.removeValue(forKey: service.rawValue)
            try reject { _ = try MockRoutes(services, simulator: false, environment: missing) }
        }
        for bad in ["", "https://-bad.example.test", "https://bad.localhost", "http://mocks.example.test", "https://user:pass@mocks.example.test",
                    "https://127.0.0.1", "https://localhost", "https://[::1]", "https://mocks.example.test/api",
                    "https://mocks.example.test?token=test", "https://mocks.example.test#fragment",
                    "https://mocks.example.test:0", "https://mocks.example.test:70000",
                    "https://MOCKS.example.test:443/", "https://mocks.example.test:8443"] {
            var changed = device
            changed["PILOT_CONTROLLER_URL"] = bad
            try reject { _ = try MockRoutes(services, simulator: false, environment: changed) }
        }
    }

    static func reject(_ operation: () throws -> Void) throws {
        do {
            try operation()
            fatalError("invalid mock route accepted")
        } catch is MockRouteError {}
    }
}
