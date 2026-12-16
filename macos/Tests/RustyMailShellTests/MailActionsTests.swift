import XCTest
@testable import RustyMailShell

final class MailActionsTests: XCTestCase {
    let base = URL(string: "http://127.0.0.1:9467")!
    func testOrigin() {
        XCTAssertTrue(MailActions.accepts(base.appendingPathComponent("/"), home: base))
        for url in ["https://example.org/", "http://127.0.0.1:9467/api/dashboard/attachments/a/b", "http://127.0.0.1:9468/"] {
            XCTAssertFalse(MailActions.accepts(URL(string: url), home: base))
        }
    }
    func testWindows() {
        let start = Date(timeIntervalSince1970: 1000)
        let hour = DateInterval(start: start, duration: 3600)
        let first = DateInterval(start: start, duration: 1800)
        let overlap = DateInterval(start: start.addingTimeInterval(1200), duration: 900)
        func slot(_ busy: [DateInterval]) -> Date? {
            MailActions.firstFree(in: hour, duration: 1800, busy: busy, now: start)
        }
        XCTAssertEqual(slot([]), start)
        XCTAssertEqual(slot([first]), first.end)
        XCTAssertNil(slot([overlap, first]))
        XCTAssertEqual(slot([DateInterval(start: first.end, duration: 1800)]), start)
    }
    func testFolderNames() {
        XCTAssertEqual(MailActions.folderParts("Projects / Cabin"), ["Projects","Cabin"])
        XCTAssertEqual(MailActions.folderParts(""), [])
        for path in ["..", "Plans/../Other", "/tmp", "A//B", ".secret", "A:B"] {
            XCTAssertNil(MailActions.folderParts(path))
        }
    }
    func testNames() {
        XCTAssertEqual(MailActions.fileName(original: "scan.PDF", proposed: "Cabin.pdf"), "Cabin.pdf")
        XCTAssertEqual(MailActions.fileName(original: "a.txt", proposed: "../../x.app"), "-..-x.app.txt")
        XCTAssertNil(MailActions.fileName(original: "a.app", proposed: "x"))
    }
    func testPrivateLink() throws {
        let id = UUID(), defaults = UserDefaults(suiteName: id.uuidString)!
        defer { defaults.removePersistentDomain(forName: id.uuidString) }
        let ref = MailReference(account: "a&b", folder: "A/B", uid: 5)
        let link = URL(string:"localmail://message/\(id.uuidString)")!
        XCTAssertNil(MailReference.lookup(link, defaults: defaults))
        try ref.store(id, defaults: defaults)
        XCTAssertEqual(MailReference.lookup(link, defaults: defaults), ref)
        XCTAssertTrue(ref.dashboard(base: base).absoluteString.contains("account=a%26b"))
    }
}
