import XCTest
@testable import RustyMailShell

final class ReaderDocumentTests: XCTestCase {
    let message: [String: Any] = ["mode":"print", "subject":"Proofs & plans", "from":"Sam <sam@example.test>",
        "to":"Lee", "date":"Friday", "content":"<strong>Two lines</strong>\nSecond", "formatted":false]

    func testPlainPrintIncludesEscapedEnvelopeAndText() throws {
        let doc = try XCTUnwrap(ReaderDocument(message))
        XCTAssertEqual(doc.mode, .print)
        XCTAssertTrue(doc.html.contains("Proofs &amp; plans"))
        XCTAssertTrue(doc.html.contains("Sam &lt;sam@example.test&gt;"))
        XCTAssertTrue(doc.html.contains("To: Lee"))
        XCTAssertTrue(doc.html.contains("Date: Friday"))
        XCTAssertTrue(doc.html.contains("&lt;strong&gt;Two lines&lt;/strong&gt;\nSecond"))
        XCTAssertTrue(doc.html.contains("@media print"))
    }

    func testFormattedSnapshotDoesNotOptIntoExternalResources() throws {
        var fields = message
        fields["formatted"] = true
        fields["printText"] = "Two lines\nSecond"
        for mode in ["window","fullscreen"] {
            fields["mode"] = mode
            let doc = try XCTUnwrap(ReaderDocument(fields))
            XCTAssertEqual(doc.printBody, "Two lines\nSecond")
            XCTAssertTrue(doc.html.contains("<strong>Two lines</strong>"))
            XCTAssertTrue(doc.html.contains("default-src 'none'"))
            XCTAssertTrue(doc.html.contains("img-src data:"))
        }
    }

    func testInvalidActionOrMissingContentIsRejected() {
        var fields = message
        fields["mode"] = "other"
        XCTAssertNil(ReaderDocument(fields))
        fields["mode"] = "print"
        fields["formatted"] = true
        XCTAssertNil(ReaderDocument(fields))
        fields["printText"] = " "
        XCTAssertNil(ReaderDocument(fields))
        fields.removeValue(forKey: "content")
        XCTAssertNil(ReaderDocument(fields))
    }
}
