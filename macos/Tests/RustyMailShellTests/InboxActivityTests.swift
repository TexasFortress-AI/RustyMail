import XCTest
@testable import RustyMailShell

final class InboxActivityTests: XCTestCase {
    let now = 1_800_000_000
    func row(_ n: Int = 0, age: Int? = 90, progress: Int? = nil, failed: Bool = false) -> InboxActivity {
        InboxActivity(account: "test", hour: n, day: n + 3, checked: age.map { now - $0 },
                      progress: progress.map { now - $0 }, failed: failed)
    }
    func report(_ rows: [InboxActivity]?, paused: Bool = false, uptime: Int = 700) -> MailActivity {
        MailActivity(rows, paused: paused, interval: 300,
                     waitingSince: Date(timeIntervalSince1970: Double(now - uptime)),
                     at: Date(timeIntervalSince1970: Double(now)))
    }
    func testFlatFooter() {
        XCTAssertEqual(report([row()], paused: true).detail, "Last inbox check 1 min ago")
        XCTAssertEqual(report([row(), row(), row()]).detail, "All 3 inboxes checked within 2 min")
    }
    func testQuietInboxVersusMissingData() {
        let quiet = report([row()])
        XCTAssertEqual(quiet.health, .current)
        XCTAssertTrue(quiet.title.contains("0 emails in the past hour"))
        XCTAssertEqual(quiet.detail, "Inbox checked 1 min ago")
        XCTAssertEqual(report(nil).health, .unavailable)
        XCTAssertEqual(report([]).health, .empty)
        XCTAssertEqual(report([row(age: nil)], uptime: 30).health, .waiting)
        XCTAssertEqual(report([row(age: nil)]).health, .late(1))
    }
    func testOldestCheckAndCombinedTimeWindows() {
        let active = report([row(1, age: 5), row(3, age: 150)])
        XCTAssertEqual(active.hour, 4)
        XCTAssertEqual(active.day, 10)
        XCTAssertEqual(active.detail, "Both inboxes checked within 3 min")
        XCTAssertEqual(report([row(6), row(age: 601)]).health, .late(1))
        XCTAssertEqual(report([row(age: 600)]).health, .current)
        XCTAssertEqual(report([row(age: 3600)], uptime: 15).health, .resuming)
        XCTAssertEqual(report([row(1)]).title, "1 email in the past hour")
        XCTAssertTrue(report([row(age: 601)]).needsAttention(row(age: 601)))
        XCTAssertEqual(report([row(age: -180)]).health, .late(1))
    }
    func testPausingTakesPriorityAndOneFailureIsVisible() {
        let rows = [row(3), row(1, failed: true)]
        XCTAssertEqual(report(rows).health, .failed(1))
        XCTAssertEqual(report(rows, paused: true).health, .paused)
        XCTAssertEqual(report(nil, paused: true).health, .paused)
        XCTAssertEqual(report([row(age: nil, progress: 4)]).health, .syncing)
        XCTAssertEqual(report([row(age: 1500, progress: 700)]).health, .late(1))
    }
    func testActivityUsesReadOnlyLocalRequestAndRejectsFailure() async throws {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [ActivityStub.self]
        let session = URLSession(configuration: config)
        defer { session.invalidateAndCancel() }
        let server = ServerClient(baseURL: URL(string: "http://127.0.0.1:9467")!, apiKey: "fixture")
        let rows = try await server.inboxActivity(session: session)
        XCTAssertEqual(rows.first?.hour, 3)
        let missing = ServerClient(baseURL: URL(string: "http://127.0.0.1:9468")!, apiKey: "fixture")
        do {
            _ = try await missing.inboxActivity(session: session)
            XCTFail("A failed report must not be displayed as an empty inbox")
        } catch is ServerClient.Failure {}
    }
}

private final class ActivityStub: URLProtocol {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func startLoading() {
        let url = request.url!
        XCTAssertEqual(url.path, "/api/dashboard/inbox/activity")
        XCTAssertEqual(request.httpMethod, "GET")
        XCTAssertEqual(request.value(forHTTPHeaderField: ServerClient.apiKeyHeader), "fixture")
        XCTAssertNil(request.httpBody)
        XCTAssertNil(url.query)
        let response = HTTPURLResponse(url: url, statusCode: url.port == 9467 ? 200 : 503,
                                       httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        let data = #"[{"account":"sample","hour":3,"day":5,"checked":null,"failed":false,"progress":null}]"#
        client?.urlProtocol(self, didLoad: Data(data.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
    override func stopLoading() {}
}
