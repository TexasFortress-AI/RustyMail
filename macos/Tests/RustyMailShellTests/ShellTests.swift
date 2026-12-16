import XCTest
@testable import RustyMailShell

final class InMemorySecrets: SecretStore {
    var values: [Secret: String] = [:]
    func read(_ secret: Secret) throws -> String? { values[secret] }
    func write(_ value: String, for secret: Secret) throws { values[secret] = value }
}

private let paths = AppPaths(programs: URL(fileURLWithPath: "/Apps/RustyMail.app/Contents/MacOS"),
                             dashboard: URL(fileURLWithPath: "/Apps/RustyMail.app/Contents/Resources/dashboard"),
                             data: URL(fileURLWithPath: "/Users/someone/Library/Application Support/RustyMail"))

final class SecretTests: XCTestCase {
    func testExistingDataRequiresPriorKey() throws {
        let store = InMemorySecrets()
        XCTAssertThrowsError(try store.ensure(.encryptionKey, allowCreation: false))
        XCTAssertTrue(store.values.isEmpty)
        let key = try store.ensure(.encryptionKey)
        XCTAssertEqual(try store.ensure(.encryptionKey, allowCreation: false), key)
    }

    func testPauseSurvivesRelaunch() throws {
        let name = UUID().uuidString
        let defaults = try XCTUnwrap(UserDefaults(suiteName: name))
        defer { defaults.removePersistentDomain(forName: name) }
        XCTAssertTrue(ShellSettings(defaults: defaults).downloadsPaused)
        defaults.set(false, forKey: ShellSettings.Key.downloadsPaused)
        XCTAssertFalse(ShellSettings(defaults: defaults).downloadsPaused)
    }

    func testASecretIsMadeOnceAndThenKept() throws {
        let store = InMemorySecrets()
        let first = try store.ensure(.apiKey)
        XCTAssertEqual(first.count, 64, "32 bytes in hex, the shape the server's encryption key must have")
        XCTAssertTrue(first.allSatisfy(\.isHexDigit))
        XCTAssertEqual(try store.ensure(.apiKey), first)
        XCTAssertNotEqual(try store.ensure(.encryptionKey), first)
    }
}

final class SettingsTests: XCTestCase {
    private func defaults() -> UserDefaults {
        let name = "rustymail-tests-\(UUID().uuidString)"
        let defaults = UserDefaults(suiteName: name)!
        addTeardownBlock { defaults.removePersistentDomain(forName: name) }
        return defaults
    }

    func testAFreshInstallUsesTheDefaults() {
        XCTAssertEqual(ShellSettings(defaults: defaults()), ShellSettings())
        XCTAssertEqual(ShellSettings().baseURL.absoluteString, "http://127.0.0.1:\(ShellSettings.defaultPort)")
    }

    func testStoredValuesAreUsedAndNonsenseIsNot() {
        let stored = defaults()
        stored.set(80, forKey: ShellSettings.Key.port)
        stored.set(5, forKey: ShellSettings.Key.syncIntervalSeconds)
        stored.set("  gemma  ", forKey: ShellSettings.Key.chatModel)
        let settings = ShellSettings(defaults: stored)
        XCTAssertEqual(settings.port, ShellSettings.defaultPort, "a privileged port is refused")
        XCTAssertEqual(settings.syncIntervalSeconds, ShellSettings.defaultSyncIntervalSeconds)
        XCTAssertEqual(settings.chatModel, "gemma")
        stored.set(9555, forKey: ShellSettings.Key.port)
        XCTAssertEqual(ShellSettings(defaults: stored).port, 9555)
    }

    func testTheBackendIsStoredAndBringsItsOwnAddress() {
        let defaults = defaults()
        XCTAssertEqual(ShellSettings(defaults: defaults).modelBackend, .ollama)
        defaults.set(ModelBackend.modelServe.rawValue, forKey: ShellSettings.Key.modelBackend)
        XCTAssertEqual(ShellSettings(defaults: defaults).modelBackend, .modelServe)
        XCTAssertEqual(ShellSettings(defaults: defaults).modelServerURL, "http://127.0.0.1:5846", "no address stored: the backend's own")
        defaults.set("http://localhost:7000", forKey: ShellSettings.Key.modelServerURL)
        XCTAssertEqual(ShellSettings(defaults: defaults).modelServerURL, "http://localhost:7000", "a stored address wins")
        defaults.set("nonsense", forKey: ShellSettings.Key.modelBackend)
        XCTAssertEqual(ShellSettings(defaults: defaults).modelBackend, .ollama)
    }

    func testOnlyAModelServerOnThisMacCounts() {
        XCTAssertNotNil(ShellSettings(modelServerURL: "http://localhost:11434").localModelServer)
        XCTAssertNil(ShellSettings(modelServerURL: "https://api.example.com").localModelServer)
        XCTAssertNil(ShellSettings(modelServerURL: "").localModelServer)
    }
}

final class ServerEnvironmentTests: XCTestCase {
    private func environment(_ settings: ShellSettings = ShellSettings()) -> [String: String] {
        ServerEnvironment.make(settings: settings, paths: paths, apiKey: "KEY", encryptionKey: "ENC",
                               base: ["HOME": "/Users/someone", "IMAP_HOST": "stray", "RUSTYMAIL_API_KEY": "stale"])
    }

    func testTheServerGetsEverythingItRefusesToStartWithout() {
        let made = environment()
        for required in ["REST_HOST", "REST_PORT", "SSE_HOST", "SSE_PORT", "DASHBOARD_PORT", "RUSTYMAIL_API_KEY"] {
            XCTAssertNotNil(made[required], required)
        }
        XCTAssertEqual(made["REST_PORT"], String(ShellSettings.defaultPort))
        XCTAssertEqual(made["RUSTYMAIL_API_KEY"], "KEY", "the app's key, not one left in its own environment")
        XCTAssertEqual(made["ENCRYPTION_MASTER_KEY"], "ENC")
        XCTAssertEqual(made["DASHBOARD_PATH"], paths.dashboard.path)
        XCTAssertEqual(made["FOLLOW_UP_LINK_PREFIX"], "localmail://entry/", "cards link back to the app")
        XCTAssertEqual(made["HOME"], "/Users/someone")
        XCTAssertNil(made["IMAP_HOST"], "nothing else leaks in from the app's environment")
    }

    func testNoModelSettingsWithoutAModel() {
        let made = environment()
        XCTAssertNil(made["OLLAMA_BASE_URL"], "a model server without a model stops the server starting")
        XCTAssertNil(made["TRIAGE_MODEL_URL"])
        XCTAssertFalse(ServerEnvironment.canClassify(ShellSettings()))
    }

    func testTheAssistantModelAlsoSortsMail() {
        let settings = ShellSettings(chatModel: "gemma")
        let made = environment(settings)
        XCTAssertEqual(made["OLLAMA_BASE_URL"], "http://127.0.0.1:11434")
        XCTAssertEqual(made["OLLAMA_MODEL"], "gemma")
        XCTAssertEqual(made["TRIAGE_MODEL_URL"], "http://127.0.0.1:11434/v1")
        XCTAssertEqual(made["TRIAGE_MODEL"], "gemma")
        XCTAssertNil(made["TRIAGE_DECISION_MODEL"])
        XCTAssertTrue(ServerEnvironment.canClassify(settings))
    }

    func testADecisionModelTakesOverSortingAndTheAssistantGivesTheSecondOpinion() {
        let made = environment(ShellSettings(chatModel: "gemma", triageModel: "judge"))
        XCTAssertEqual(made["TRIAGE_DECISION_URL"], "http://127.0.0.1:11434")
        XCTAssertEqual(made["TRIAGE_DECISION_MODEL"], "judge")
        XCTAssertEqual(made["TRIAGE_MODEL_LARGE"], "gemma")
        XCTAssertNil(made["TRIAGE_MODEL"])
    }

    func testARemoteModelServerIsLeftOut() {
        let made = environment(ShellSettings(modelServerURL: "https://api.example.com", chatModel: "gemma"))
        XCTAssertNil(made["OLLAMA_BASE_URL"])
        let served = environment(ShellSettings(modelBackend: .modelServe, modelServerURL: "https://api.example.com", chatModel: "gemma"))
        XCTAssertNil(served["MODEL_SERVE_BASE_URL"])
    }

    func testModelServeGetsItsOwnSettingsAndNoneOfOllamas() {
        let settings = ShellSettings(modelBackend: .modelServe, chatModel: "ms/gemma", triageModel: "ms/judge")
        let made = environment(settings)
        XCTAssertEqual(made["MODEL_SERVE_BASE_URL"], "http://127.0.0.1:5846")
        XCTAssertEqual(made["MODEL_SERVE_MODEL"], "ms/gemma")
        XCTAssertNil(made["OLLAMA_BASE_URL"])
        XCTAssertNil(made["OLLAMA_MODEL"])
        XCTAssertEqual(made["TRIAGE_MODEL_URL"], "http://127.0.0.1:5846/v1")
        XCTAssertEqual(made["TRIAGE_MODEL_LARGE"], "ms/gemma")
        XCTAssertEqual(made["TRIAGE_DECISION_URL"], "http://127.0.0.1:5846")
        XCTAssertEqual(made["TRIAGE_DECISION_MODEL"], "ms/judge")
        XCTAssertTrue(ServerEnvironment.canClassify(settings))
    }

    func testOllamaGetsItsOwnSettingsAndNoneOfModelServes() {
        let made = environment(ShellSettings(modelBackend: .ollama, chatModel: "gemma"))
        XCTAssertEqual(made["OLLAMA_BASE_URL"], "http://127.0.0.1:11434")
        XCTAssertNil(made["MODEL_SERVE_BASE_URL"])
        XCTAssertNil(made["MODEL_SERVE_MODEL"])
    }

    func testModelServeWithoutAModelSetsNothing() {
        let made = environment(ShellSettings(modelBackend: .modelServe))
        XCTAssertNil(made["MODEL_SERVE_BASE_URL"], "a model server without a model stops the server starting")
        XCTAssertNil(made["TRIAGE_MODEL_URL"])
    }
}

final class AppInfoTests: XCTestCase {
    func testTheNameComesFromTheBundle() throws {
        // A bundle made here, since what the test runner's own bundle is called depends on the toolchain.
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("rustymail-\(UUID().uuidString).bundle")
        let contents = folder.appendingPathComponent("Contents")
        try FileManager.default.createDirectory(at: contents, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        let plist = try PropertyListSerialization.data(fromPropertyList: [AppInfo.nameKey: "Some Other Name"], format: .xml, options: 0)
        try plist.write(to: contents.appendingPathComponent("Info.plist"))
        let named = try XCTUnwrap(Bundle(url: folder))
        XCTAssertEqual(AppInfo.name(bundle: named), "Some Other Name")
    }

    func testOutsideABundleTheNameFallsBack() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("rustymail-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        let bare = try XCTUnwrap(Bundle(url: folder))
        XCTAssertEqual(AppInfo.name(bundle: bare), "Local Mail")
    }
}

final class ClaudeSetupTests: XCTestCase {
    private let mcp = ShellSettings(port: 9555).mcpURL

    func testTheCommandRegistersTheServerOverHTTPWithTheKey() {
        XCTAssertEqual(ClaudeSetup.command(mcpURL: mcp, apiKey: "KEY"),
                       "claude mcp add --transport http --scope user local-mail 'http://127.0.0.1:9555/mcp'"
                        + " --header \"Authorization: Bearer KEY\"")
    }

    func testTheAssistantToolsAreASeparateServer() {
        let command = ClaudeSetup.command(mcpURL: mcp, apiKey: "KEY", highLevel: true)
        XCTAssertTrue(command.contains(" local-mail-assistant 'http://127.0.0.1:9555/mcp?variant=high-level' "))
    }
}

final class TriageTests: XCTestCase {
    func testArguments() {
        XCTAssertEqual(TriageAction.report.arguments(accounts: []), ["--report"])
        XCTAssertEqual(TriageAction.propose.arguments(accounts: ["a@x.com", "b@x.com"]),
                       ["--account", "a@x.com", "--account", "b@x.com"])
        XCTAssertEqual(TriageAction.apply.arguments(accounts: ["a@x.com"]), ["--apply", "--account", "a@x.com"])
    }

    func testAFailureShowsTheReasonNotJustACode() {
        let result = ProgramRunner.Result(status: 1, output: "", errors: "INFO starting\nError: set TRIAGE_MODEL_URL")
        XCTAssertTrue(Triage.text(for: result).contains("set TRIAGE_MODEL_URL"))
        XCTAssertEqual(Triage.text(for: .init(status: 0, output: "  \n", errors: "")), "Done. Nothing to report.")
    }

    func testAProgramsOutputAndExitStatusAreCollected() async throws {
        let result = try await ProgramRunner.run(URL(fileURLWithPath: "/bin/sh"),
                                                 arguments: ["-c", "echo \"$GREETING\"; echo oops >&2; exit 3"],
                                                 environment: ["GREETING": "hello"],
                                                 directory: URL(fileURLWithPath: "/tmp"))
        XCTAssertEqual(result, .init(status: 3, output: "hello\n", errors: "oops\n"))
    }
}

final class ParsingTests: XCTestCase {
    func testAccountAddressesComeFromTheServersList() throws {
        let body = Data(#"{"success":true,"accounts":[{"email_address":"a@x.com","display_name":"A"},{"email_address":"b@x.com"}]}"#.utf8)
        XCTAssertEqual(try ServerClient.addresses(inAccountList: body), ["a@x.com", "b@x.com"])
        XCTAssertEqual(try ServerClient.addresses(inAccountList: Data(#"{"success":true,"accounts":[]}"#.utf8)), [])
    }

    func testModelNamesComeFromOllamasList() {
        let body = Data(#"{"models":[{"name":"llava:latest","size":1},{"name":"gemma:2b"}]}"#.utf8)
        XCTAssertEqual(ModelBackend.ollama.modelNames(in: body), ["gemma:2b", "llava:latest"])
        XCTAssertEqual(ModelBackend.ollama.modelNames(in: Data("not json".utf8)), [])
        XCTAssertEqual(ModelBackend.ollama.modelListPath, "api/tags")
    }

    func testModelNamesComeFromModelServesListWithItsAliases() {
        let body = Data(#"""
        {"object":"list","data":[
          {"id":"ms/gemma4","object":"model","meta":{"llamaswap":{"aliases":["gemma","ms/gemma4"," "]}}},
          {"id":"ms/autotrust-jev-9b","meta":{"model_serve":{"capabilities":["decision"]}}},
          {"id":"plain"}
        ]}
        """#.utf8)
        XCTAssertEqual(ModelBackend.modelServe.modelNames(in: body), ["gemma", "ms/autotrust-jev-9b", "ms/gemma4", "plain"],
                       "ids and aliases, each once; the decision model stays, since triage needs to choose it")
        XCTAssertEqual(ModelBackend.modelServe.modelNames(in: Data("not json".utf8)), [])
        XCTAssertEqual(ModelBackend.modelServe.modelNames(in: Data(#"{"models":[{"name":"gemma:2b"}]}"#.utf8)), [],
                       "Ollama's list is not model_serve's")
        XCTAssertEqual(ModelBackend.modelServe.modelListPath, "v1/models")
    }

    func testTheSummaryNamesTheKindOfServerThatDidNotAnswer() {
        let served = ShellSettings(modelBackend: .modelServe)
        XCTAssertTrue(ModelServerProbe.summary(.notRunning, settings: served).contains("No model_serve server at http://127.0.0.1:5846"))
        XCTAssertTrue(ModelServerProbe.summary(.notRunning, settings: ShellSettings()).contains("No Ollama server at http://127.0.0.1:11434"))
    }

    func testTheModelSummarySaysWhatIsMissing() {
        let settings = ShellSettings(chatModel: "gemma:2b")
        XCTAssertTrue(ModelServerProbe.summary(.running(models: ["gemma:2b"]), settings: settings).contains("ready"))
        XCTAssertTrue(ModelServerProbe.summary(.running(models: ["llava"]), settings: settings).contains("does not have gemma:2b"))
        XCTAssertTrue(ModelServerProbe.summary(.notRunning, settings: settings).contains("work without one"))
    }
}

/// A port nothing listens on: the test asks the system for a free one and lets it go.
private let unusedPort: Int = {
    let listener = try! LocalListener()
    return listener.port
}()

/// Something else on this Mac holding a port, for as long as the object lives.
private final class LocalListener {
    let descriptor: Int32
    let port: Int

    init() throws {
        let descriptor = socket(AF_INET, SOCK_STREAM, 0)
        self.descriptor = descriptor
        var address = sockaddr_in()
        address.sin_family = sa_family_t(AF_INET)
        address.sin_addr.s_addr = inet_addr("127.0.0.1")
        var length = socklen_t(MemoryLayout<sockaddr_in>.size)
        let bound = withUnsafeMutablePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) { raw -> Int32 in
                // Room for every connection the test makes: nothing here ever accepts them.
                guard bind(descriptor, raw, length) == 0, listen(descriptor, 16) == 0 else { return -1 }
                return getsockname(descriptor, raw, &length)
            }
        }
        guard bound == 0 else { throw POSIXError(.EADDRINUSE) }
        port = Int(UInt16(bigEndian: address.sin_port))
    }

    deinit { close(descriptor) }
}

final class ServerProcessTests: XCTestCase {
    func testAPortSomethingElseHoldsIsReportedBeforeStarting() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("rustymail-\(UUID().uuidString)")
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        let programs = folder.appendingPathComponent("bin")
        try FileManager.default.createDirectory(at: programs, withIntermediateDirectories: true)
        let standIn = programs.appendingPathComponent(BundledProgram.server.rawValue)
        try "#!/bin/sh\nsleep 300\n".write(to: standIn, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: standIn.path)
        let server = ServerProcess(paths: AppPaths(programs: programs, dashboard: folder, data: folder.appendingPathComponent("data")))
        addTeardownBlock { server.stop() }
        let other = try LocalListener()

        XCTAssertTrue(ServerProcess.isListening(on: other.port))
        XCTAssertThrowsError(try server.start(environment: [:], port: other.port)) { error in
            XCTAssertTrue(String(describing: error).contains("Port \(other.port) is already in use"))
        }
        XCTAssertFalse(server.isRunning, "nothing was started")
        XCTAssertFalse(ServerProcess.isListening(on: unusedPort))
    }

    func testAMissingServerProgramIsReportedPlainly() throws {
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("rustymail-\(UUID().uuidString)")
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        let empty = AppPaths(programs: folder.appendingPathComponent("bin"), dashboard: folder, data: folder.appendingPathComponent("data"))
        XCTAssertThrowsError(try ServerProcess(paths: empty).start(environment: [:], port: unusedPort)) { error in
            XCTAssertTrue(String(describing: error).contains("missing from the app"))
        }
    }

    func testStoppingReachesWhatTheServerStarted() throws {
        // A stand-in server that starts a child, the way the real one starts sync.
        let folder = FileManager.default.temporaryDirectory.appendingPathComponent("rustymail-\(UUID().uuidString)")
        addTeardownBlock { try? FileManager.default.removeItem(at: folder) }
        let programs = folder.appendingPathComponent("bin")
        try FileManager.default.createDirectory(at: programs, withIntermediateDirectories: true)
        let standIn = programs.appendingPathComponent(BundledProgram.server.rawValue)
        try "#!/bin/sh\nsleep 300 &\necho started\nwait\n".write(to: standIn, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: standIn.path)
        let testPaths = AppPaths(programs: programs, dashboard: folder, data: folder.appendingPathComponent("data"))
        let server = ServerProcess(paths: testPaths)

        try server.start(environment: ["PATH": "/usr/bin:/bin"], port: unusedPort)
        let pid = try XCTUnwrap(Int32(String(contentsOf: testPaths.serverPIDFile, encoding: .utf8)))
        var children: [Int32] = []
        for _ in 0..<50 where children.isEmpty {
            usleep(100_000)
            children = ServerProcess.childProcesses(of: pid)
        }
        XCTAssertEqual(children.count, 1)

        server.stop()
        XCTAssertFalse(server.isRunning)
        usleep(200_000)
        XCTAssertNotEqual(kill(children[0], 0), 0, "the child was stopped too")
        XCTAssertFalse(FileManager.default.fileExists(atPath: testPaths.serverPIDFile.path))
        XCTAssertEqual(try String(contentsOf: testPaths.serverLog, encoding: .utf8), "started\n")
    }
}

final class LinkRouterTests: XCTestCase {
    private let router = LinkRouter(home: URL(string: "http://127.0.0.1:9467")!)

    private func destination(_ link: String, router: LinkRouter? = nil) -> LinkRouter.Destination {
        (router ?? self.router).destination(for: URL(string: link)!)
    }

    func testTheDashboardsOwnPagesStayInTheWindow() {
        XCTAssertEqual(destination("http://127.0.0.1:9467/?tab=accounts"), .dashboard)
        XCTAssertEqual(destination("HTTP://127.0.0.1:9467/api/dashboard/stats"), .dashboard)
    }

    func testAnotherSchemeHostOrPortIsNotTheDashboard() {
        XCTAssertEqual(destination("https://127.0.0.1:9467/"), .browser, "same host and port, another scheme")
        XCTAssertEqual(destination("http://127.0.0.1:9468/"), .browser)
        XCTAssertEqual(destination("http://example.com:9467/"), .browser)
        XCTAssertEqual(destination("ssh://127.0.0.1:9467/"), .blocked, "host and port alone do not make it the dashboard")
    }

    func testWebAndMailLinksGoToTheBrowserWhateverTheirCase() {
        for link in ["http://example.com/", "https://example.com/a?b=c", "HTTP://example.com/", "HTTPS://EXAMPLE.COM/",
                     "mailto:someone@example.com", "MAILTO:someone@example.com"] {
            XCTAssertEqual(destination(link), .browser, link)
        }
    }

    func testSchemesThatWouldStartSomethingElseAreBlocked() {
        for link in ["file:///etc/passwd", "FILE:///etc/passwd", "ssh://example.com", "smb://example.com/share",
                     "x-apple.systempreferences:com.apple.preference.security", "someapp://do/something",
                     "javascript:alert(1)", "tel:5551234"] {
            XCTAssertEqual(destination(link), .blocked, link)
        }
        XCTAssertEqual(router.destination(for: URL(string: "/relative/path")!), .blocked, "no scheme at all")
    }

    func testThePagesOwnContentStaysInThePage() {
        for link in ["about:blank", "blob:http://127.0.0.1:9467/1234", "data:text/plain,hello"] {
            XCTAssertEqual(destination(link), .inPage, link)
        }
    }

    func testWithoutAHomeNothingIsTheDashboard() {
        let homeless = LinkRouter(home: nil)
        XCTAssertFalse(homeless.isDashboard(URL(string: "http://127.0.0.1:9467/")!))
        XCTAssertFalse(homeless.isDashboard(URL(string: "mailto:someone@example.com")!), "no host and no port on either side")
        XCTAssertEqual(destination("http://127.0.0.1:9467/", router: homeless), .browser)
        XCTAssertEqual(destination("file:///etc/passwd", router: homeless), .blocked)
        XCTAssertEqual(destination("about:blank", router: homeless), .inPage)
    }

    func testAPortLeftOutIsTheSchemesOwn() {
        let onPort80 = LinkRouter(home: URL(string: "http://localhost")!)
        XCTAssertEqual(destination("http://LOCALHOST:80/inbox", router: onPort80), .dashboard)
        XCTAssertEqual(destination("http://localhost:8080/", router: onPort80), .browser)
    }
}
