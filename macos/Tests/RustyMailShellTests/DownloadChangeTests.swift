import XCTest
@testable import RustyMailShell

final class DownloadChangeTests: XCTestCase {
    private func freshDefaults() throws -> UserDefaults {
        let name = "downloads-test-\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: name))
        addTeardownBlock { defaults.removePersistentDomain(forName: name) }
        return defaults
    }

    func testPresentingOrCancelingDoesNotWriteAndStaleActionsAreIgnored() throws {
        let defaults = try freshDefaults()
        let current = ShellSettings(defaults: defaults)
        XCTAssertEqual(DownloadChange(settings: current), .resume)
        XCTAssertNil(DownloadChange.pause.prepare(current: current, defaults: defaults))
        XCTAssertNil(defaults.object(forKey: ShellSettings.Key.downloadsPaused))
    }

    func testRestartOnlyChangesDownloadsAndKeepsPendingSettingsSeparate() throws {
        let defaults = try freshDefaults()
        let running = ShellSettings(port: 12000, syncIntervalSeconds: 900, triageEveryHours: 6)
        defaults.set(13000, forKey: ShellSettings.Key.port)
        defaults.set(3600, forKey: ShellSettings.Key.syncIntervalSeconds)
        let resumed = try XCTUnwrap(DownloadChange.resume.prepare(current: running, defaults: defaults))
        var expected = running
        expected.downloadsPaused = false
        XCTAssertEqual(resumed, expected)
        XCTAssertTrue(ShellSettings(defaults: defaults).downloadsPaused, "Interrupted resume stays paused")
        DownloadChange.resume.didStart(defaults: defaults)
        let restored = ShellSettings(defaults: defaults)
        XCTAssertFalse(restored.downloadsPaused)
        XCTAssertEqual(restored.port, 13000)
        XCTAssertEqual(restored.syncIntervalSeconds, 3600)
        XCTAssertNil(DownloadChange.resume.prepare(current: resumed, defaults: defaults))
        XCTAssertFalse(ShellSettings(defaults: defaults).downloadsPaused)
        let paused = try XCTUnwrap(DownloadChange.pause.prepare(current: resumed, defaults: defaults))
        XCTAssertTrue(ShellSettings(defaults: defaults).downloadsPaused, "Even if the restart fails")
        DownloadChange.pause.didStart(defaults: defaults)
        XCTAssertTrue(ShellSettings(defaults: defaults).downloadsPaused)
        XCTAssertEqual(paused, running)
        for state in [paused, resumed] {
            let environment = ServerEnvironment.make(settings: state, paths: AppPaths(), apiKey: "test",
                                                     encryptionKey: "test", base: [:])
            XCTAssertEqual(environment["LOCAL_MAIL_PAUSE_DOWNLOADS"], state.downloadsPaused ? "1" : "0")
            XCTAssertEqual(environment["SYNC_INTERVAL_SECONDS"], "900")
        }
    }

    func testNonForcedCheckAndFailureResponses() async {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [SyncStub.self]
        let session = URLSession(configuration: config)
        defer { session.invalidateAndCancel() }
        for status in ["syncing", "in_progress", "completed", "unknown", "rejected"] {
            let client = ServerClient(baseURL: URL(string: "https://\(status).invalid")!, apiKey: "test")
            let accepted = await client.requestSync(session: session)
            XCTAssertEqual(accepted, ["syncing", "in_progress", "completed"].contains(status))
        }
    }
}

private final class SyncStub: URLProtocol {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let url = request.url!
        XCTAssertEqual(url.path, "/api/dashboard/sync/trigger")
        XCTAssertNil(url.query)
        XCTAssertEqual(request.httpMethod, "POST")
        XCTAssertEqual(request.value(forHTTPHeaderField: ServerClient.apiKeyHeader), "test")
        let status = String(url.host!.split(separator: ".")[0])
        let response = HTTPURLResponse(url: url, statusCode: status == "rejected" ? 409 : 200,
                                       httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        let body = "{\"status\":\"\(status == "rejected" ? "syncing" : status)\"}"
        client?.urlProtocol(self, didLoad: Data(body.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}
}
