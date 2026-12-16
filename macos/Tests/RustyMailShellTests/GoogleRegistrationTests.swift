import XCTest
@testable import RustyMailShell

final class GoogleRegistrationTests: XCTestCase {
    func testRegistrationSurvivesUpdateAndRejectsUnrelatedClient() throws {
        let store = InMemorySecrets()
        let file = #"{"installed":{"client_id":"one.apps.googleusercontent.com","client_secret":"sample"}}"#
        let first = try GoogleRegistration.parse(Data(file.utf8))
        try first.save(in: store)
        let replacement = try GoogleRegistration.parse(Data(file.replacingOccurrences(of: "one.", with: "two.").utf8))
        XCTAssertThrowsError(try replacement.save(in: store))
        XCTAssertEqual(try GoogleRegistration.stored(in: store)?.client_id, first.client_id)
        XCTAssertThrowsError(try GoogleRegistration.parse(Data(file.replacingOccurrences(of:"installed", with:"web").utf8)))
    }
}
