import XCTest
@testable import RustyMailShell

final class EntryLinkTests: XCTestCase {
    private let dashboard = URL(string: "http://127.0.0.1:9555")!

    func testALinkNamesItsEntry() {
        XCTAssertEqual(EntryLink.prefix(scheme: "localmail"), "localmail://entry/")
        XCTAssertEqual(EntryLink.entry(in: URL(string: "localmail://entry/12")!, scheme: "localmail"), 12)
        XCTAssertEqual(EntryLink.entry(in: URL(string: "LocalMail://entry/7/")!, scheme: "localmail"), 7)
    }

    func testAnythingElseOpensNothing() {
        for other in ["localmail://entry/", "localmail://entry/0", "localmail://entry/-3", "localmail://entry/12abc",
                      "localmail://entry/1/2", "localmail://mail/12", "localmail://entry/99999999999999999999999",
                      "othermail://entry/12", "https://entry/12", "localmail:entry/12"] {
            XCTAssertNil(EntryLink.entry(in: URL(string: other)!, scheme: "localmail"), other)
        }
    }

    func testTheDashboardIsAskedForThatEntry() {
        XCTAssertEqual(EntryLink.dashboardURL(base: dashboard, entry: 12).absoluteString,
                       "http://127.0.0.1:9555/?entry=12")
        let withTab = URL(string: "http://127.0.0.1:9555/?tab=accounts")!
        XCTAssertEqual(EntryLink.dashboardURL(base: withTab, entry: 3).absoluteString, "http://127.0.0.1:9555/?entry=3")
    }

    func testTheSchemeComesFromTheBundleAndFallsBackOutsideOne() throws {
        // The test bundle registers no link of its own.
        XCTAssertEqual(EntryLink.scheme(bundle: Bundle(for: EntryLinkTests.self)), "localmail")
        let app = try XCTUnwrap(Bundle(url: Self.bundle(registering: "crestmail")))
        XCTAssertEqual(EntryLink.scheme(bundle: app), "crestmail")
    }

    func testTheAppsInfoPlistRegistersTheLinkTheCodeFallsBackTo() throws {
        let plist = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
            .deletingLastPathComponent().appendingPathComponent("Resources/Info.plist")
        let info = try XCTUnwrap(NSDictionary(contentsOf: plist) as? [String: Any])
        let types = try XCTUnwrap(info[EntryLink.urlTypesKey] as? [[String: Any]])
        XCTAssertEqual(types.compactMap { $0[EntryLink.urlSchemesKey] as? [String] }, [[EntryLink.fallbackScheme]])
    }

    /// A bundle on disk whose Info.plist registers `scheme`.
    private static func bundle(registering scheme: String) throws -> URL {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("rustymail-\(UUID().uuidString).app")
        let contents = folder.appendingPathComponent("Contents")
        try FileManager.default.createDirectory(at: contents, withIntermediateDirectories: true)
        let info: [String: Any] = ["CFBundleIdentifier": "local.test.links",
                                   EntryLink.urlTypesKey: [[EntryLink.urlSchemesKey: [scheme]]]]
        try PropertyListSerialization.data(fromPropertyList: info, format: .xml, options: 0)
            .write(to: contents.appendingPathComponent("Info.plist"))
        return folder
    }
}
