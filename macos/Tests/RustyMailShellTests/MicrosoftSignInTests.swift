import XCTest
@testable import RustyMailShell

private let testPaths = AppPaths(programs: URL(fileURLWithPath: "/Apps/RustyMail.app/Contents/MacOS"),
                                 dashboard: URL(fileURLWithPath: "/Apps/RustyMail.app/Contents/Resources/dashboard"),
                                 data: URL(fileURLWithPath: "/Users/someone/Library/Application Support/RustyMail"))

final class MicrosoftSignInTests: XCTestCase {
    func testTheRedirectURIUsesLocalhostAndTheServersPort() {
        XCTAssertEqual(MicrosoftSignIn.redirectURI(port: 9467),
                       "http://localhost:9467/api/dashboard/oauth/callback/microsoft")
    }

    func testTheServerGetsNothingWithoutAClientID() {
        let none = MicrosoftSignIn.registration(ownClientID: " ", ownSecret: "a-secret", builtInClientID: "")
        XCTAssertFalse(none.isSetUp)
        XCTAssertEqual(MicrosoftSignIn.environment(none, port: 9467), [:])
    }

    func testTheBuiltInRegistrationNeedsNothingEnteredAndIsNeverSentASecret() {
        let builtIn = MicrosoftSignIn.registration(ownClientID: "", ownSecret: "left-over-secret", builtInClientID: " built-in-id\n")
        XCTAssertEqual(builtIn, MicrosoftSignIn.Registration(clientID: "built-in-id", clientSecret: ""))
        XCTAssertEqual(MicrosoftSignIn.environment(builtIn, port: 9467),
                       ["MICROSOFT_CLIENT_ID": "built-in-id", "OAUTH_REDIRECT_BASE_URL": "http://localhost:9467"])

        let settings = ShellSettings(port: 9467)
        let environment = ServerEnvironment.make(settings: settings, paths: testPaths, apiKey: "key", encryptionKey: "enc",
                                                 microsoftClientSecret: "left-over-secret",
                                                 builtInMicrosoftClientID: "built-in-id", base: [:])
        XCTAssertEqual(environment["MICROSOFT_CLIENT_ID"], "built-in-id")
        XCTAssertNil(environment["MICROSOFT_CLIENT_SECRET"])
    }

    func testAnOwnRegistrationReplacesTheBuiltInOneWithOrWithoutASecret() {
        let withSecret = MicrosoftSignIn.registration(ownClientID: "own-id", ownSecret: "a-secret", builtInClientID: "built-in-id")
        XCTAssertEqual(withSecret, MicrosoftSignIn.Registration(clientID: "own-id", clientSecret: "a-secret"))
        let desktop = MicrosoftSignIn.registration(ownClientID: "own-id", ownSecret: "", builtInClientID: "built-in-id")
        XCTAssertEqual(MicrosoftSignIn.environment(desktop, port: 9467),
                       ["MICROSOFT_CLIENT_ID": "own-id", "OAUTH_REDIRECT_BASE_URL": "http://localhost:9467"])
    }

    func testTheBuiltInClientIDComesFromTheBundleAndIsEmptyWithoutOne() {
        XCTAssertEqual(MicrosoftSignIn.builtInClientID(bundle: Bundle(for: MicrosoftSignInTests.self)), "")
    }

    func testAnOwnRegistrationSwitchesItOnInTheServersEnvironment() {
        let settings = ShellSettings(port: 9467, microsoftClientID: " an-id ")
        let environment = ServerEnvironment.make(settings: settings, paths: testPaths, apiKey: "key", encryptionKey: "enc",
                                                 microsoftClientSecret: "a-secret\n", base: [:])
        XCTAssertEqual(environment["MICROSOFT_CLIENT_ID"], "an-id")
        XCTAssertEqual(environment["MICROSOFT_CLIENT_SECRET"], "a-secret")
        XCTAssertEqual(environment["OAUTH_REDIRECT_BASE_URL"], "http://localhost:9467")

        // An own registration of the desktop kind has no secret to send.
        let desktop = ServerEnvironment.make(settings: settings, paths: testPaths, apiKey: "key", encryptionKey: "enc", base: [:])
        XCTAssertEqual(desktop["MICROSOFT_CLIENT_ID"], "an-id")
        XCTAssertNil(desktop["MICROSOFT_CLIENT_SECRET"])

        let off = ServerEnvironment.make(settings: ShellSettings(port: 9467), paths: testPaths, apiKey: "key",
                                         encryptionKey: "enc", microsoftClientSecret: "a-secret", base: [:])
        XCTAssertNil(off["MICROSOFT_CLIENT_ID"])
        XCTAssertNil(off["MICROSOFT_CLIENT_SECRET"])
        XCTAssertNil(off["OAUTH_REDIRECT_BASE_URL"])
    }

    func testTheClientIDIsReadFromTheStoredSettings() {
        let name = "rustymail-tests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: name)!
        addTeardownBlock { defaults.removePersistentDomain(forName: name) }
        XCTAssertEqual(ShellSettings(defaults: defaults).microsoftClientID, "")
        defaults.set("  an-id\n", forKey: ShellSettings.Key.microsoftClientID)
        XCTAssertEqual(ShellSettings(defaults: defaults).microsoftClientID, "an-id")
    }
}

final class DashboardNavigationTests: XCTestCase {
    private let home = URL(string: "http://127.0.0.1:9467/?tab=accounts")!
    private let authorize = URL(string: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize?client_id=an-id")!

    func testDraggingTheTitleLeavesSearchContentAndSignInAlone() {
        var navigation = DashboardNavigation(home: home)
        let title = CGPoint(x: 122, y: 16)
        XCTAssertTrue(navigation.isWindowTitle(at: title, on: home))
        XCTAssertFalse(navigation.isWindowTitle(at: CGPoint(x: 176, y: 16), on: home))
        XCTAssertFalse(navigation.isWindowTitle(at: CGPoint(x: 122, y: 32), on: home))
        XCTAssertFalse(navigation.isWindowTitle(at: CGPoint(x: 350, y: 16), on: home))
        XCTAssertFalse(navigation.isWindowTitle(at: title, on: authorize))
        XCTAssertFalse(navigation.isWindowTitle(at: title, on: nil))
        _ = navigation.decide(authorize, mainFrame: true, linkClicked: false)
        XCTAssertFalse(navigation.isWindowTitle(at: title, on: home))
        navigation.abandonSignIn()
        XCTAssertTrue(navigation.isWindowTitle(at: title, on: home))
    }

    func testTheDashboardStaysAndOtherLinksGoToTheBrowser() {
        var navigation = DashboardNavigation(home: home)
        XCTAssertEqual(navigation.decide(URL(string: "http://127.0.0.1:9467/assets/app.js")!, mainFrame: true, linkClicked: false), .allow)
        XCTAssertEqual(navigation.decide(URL(string: "https://example.org/offer")!, mainFrame: true, linkClicked: true), .openInBrowser)
        XCTAssertEqual(navigation.decide(URL(string: "mailto:someone@example.org")!, mainFrame: true, linkClicked: true), .openInBrowser)
        XCTAssertEqual(navigation.decide(URL(string: "https://example.org/tracker")!, mainFrame: false, linkClicked: false), .cancel)
        XCTAssertFalse(navigation.signingIn)
    }

    func testASignInTheDashboardStartsRunsInTheWindowUntilItComesBack() {
        var navigation = DashboardNavigation(home: home)
        XCTAssertEqual(navigation.decide(authorize, mainFrame: true, linkClicked: false), .allow)
        XCTAssertTrue(navigation.signingIn)
        // Microsoft's own pages and the links on them stay in the window.
        XCTAssertEqual(navigation.decide(URL(string: "https://login.live.com/oauth20_authorize.srf")!, mainFrame: true, linkClicked: false), .allow)
        XCTAssertEqual(navigation.decide(URL(string: "https://account.live.com/password/reset")!, mainFrame: true, linkClicked: true), .allow)
        XCTAssertEqual(navigation.decide(URL(string: "https://login.live.com/frame")!, mainFrame: false, linkClicked: false), .allow)

        // Microsoft answers to "localhost"; the app loads the same page at its own address.
        let answer = URL(string: "http://localhost:9467/api/dashboard/oauth/callback/microsoft?code=abc&state=xyz")!
        let atHome = URL(string: "http://127.0.0.1:9467/api/dashboard/oauth/callback/microsoft?code=abc&state=xyz")!
        XCTAssertEqual(navigation.decide(answer, mainFrame: true, linkClicked: false), .load(atHome))
        XCTAssertTrue(navigation.signingIn)
        XCTAssertEqual(navigation.decide(atHome, mainFrame: true, linkClicked: false), .allow)
        XCTAssertFalse(navigation.signingIn)
        XCTAssertEqual(navigation.decide(URL(string: "https://login.live.com/")!, mainFrame: true, linkClicked: true), .openInBrowser)
    }

    func testALinkInAMessageNeverStartsASignIn() {
        var navigation = DashboardNavigation(home: home)
        XCTAssertEqual(navigation.decide(authorize, mainFrame: true, linkClicked: true), .openInBrowser)
        XCTAssertEqual(navigation.decide(authorize, mainFrame: false, linkClicked: false), .cancel)
        XCTAssertFalse(navigation.signingIn)
    }

    func testOnlyTheServersOwnPortCountsAsItsLocalhostName() {
        var navigation = DashboardNavigation(home: home)
        XCTAssertEqual(navigation.decide(URL(string: "http://localhost:8123/")!, mainFrame: true, linkClicked: true), .openInBrowser)
        XCTAssertEqual(navigation.decide(URL(string: "https://localhost:9467/")!, mainFrame: true, linkClicked: true), .openInBrowser)
    }

    func testASignInCanBeAbandoned() {
        var navigation = DashboardNavigation(home: home)
        _ = navigation.decide(authorize, mainFrame: true, linkClicked: false)
        navigation.abandonSignIn()
        XCTAssertFalse(navigation.signingIn)
        XCTAssertEqual(navigation.decide(URL(string: "https://login.live.com/")!, mainFrame: true, linkClicked: false), .openInBrowser)
    }
}

final class NewWindowNavigationTests: XCTestCase {
    private let navigation = DashboardNavigation(home: URL(string: "http://127.0.0.1:9467")!)

    func testANewWindowFollowsTheSameRulesAsANavigation() {
        let dashboard = URL(string: "http://127.0.0.1:9467/?entry=3")!
        XCTAssertEqual(navigation.decideNewWindow(dashboard), .load(dashboard))
        XCTAssertEqual(navigation.decideNewWindow(URL(string: "https://example.com/")!), .openInBrowser)
        XCTAssertEqual(navigation.decideNewWindow(URL(string: "MAILTO:someone@example.com")!), .openInBrowser)
        for link in ["file:///etc/passwd", "ssh://example.com", "someapp://do/something", "about:blank"] {
            XCTAssertEqual(navigation.decideNewWindow(URL(string: link)!), .cancel, link)
        }
    }

    func testANavigationToAnotherAppsSchemeGoesNowhere() {
        var navigation = navigation
        for link in ["file:///etc/passwd", "ssh://127.0.0.1:9467/", "someapp://do/something"] {
            XCTAssertEqual(navigation.decide(URL(string: link)!, mainFrame: true, linkClicked: true), .cancel, link)
        }
        XCTAssertEqual(navigation.decide(URL(string: "https://127.0.0.1:9467/")!, mainFrame: true, linkClicked: true),
                       .openInBrowser, "the dashboard's host and port under another scheme is not the dashboard")
    }
}
