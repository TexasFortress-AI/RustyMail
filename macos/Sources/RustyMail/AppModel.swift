import SwiftUI
import RustyMailShell

/// The app's one piece of shared state: the server, how to reach it, and what it knows.
@MainActor
final class AppModel: ObservableObject {
    static let shared = AppModel()

    enum Phase: Equatable {
        case starting
        case running
        case failed(String)
    }

    @Published private(set) var phase: Phase = .starting
    @Published private(set) var settings = ShellSettings(defaults: .standard)
    @Published private(set) var accounts: [String] = []
    @Published private(set) var modelStatus: ModelServerProbe.Status = .notConfigured
    /// Cookies of the app's dashboard session, for the web view.
    @Published private(set) var sessionCookies: [HTTPCookie] = []
    /// Raised to make the web view load the dashboard afresh.
    @Published private(set) var dashboardLoad = 0
    /// The entry a link asked for; the dashboard opens on it until it is loaded afresh.
    @Published private(set) var linkedEntry: Int?
    /// True while a Microsoft sign-in has the window.
    @Published private(set) var signingIn = false
    /// Whether a Microsoft client secret is in the keychain. The secret itself is never shown.
    @Published private(set) var hasMicrosoftSecret = false
    /// The Microsoft client secret changed since the server started.
    @Published private(set) var microsoftSecretChanged = false

    let paths = AppPaths()
    /// The client ID of the Microsoft registration this copy of the app came with, if any.
    let builtInMicrosoftClientID = MicrosoftSignIn.builtInClientID()
    private let secrets: SecretStore = KeychainSecretStore()
    private let server: ServerProcess
    private var apiKey = ""
    private var encryptionKey = ""
    private var microsoftSecret = ""
    private var signedInAt = Date.distantPast
    private var started = false
    private var triageTimer: Timer?

    /// The server ends a session after 12 hours; the app renews well before that.
    private static let sessionRenewal: TimeInterval = 6 * 3600
    private static let sessionLifetime: TimeInterval = 12 * 3600

    private init() {
        server = ServerProcess(paths: paths)
        server.onUnexpectedExit = { [weak self] status in
            Task { @MainActor in self?.serverStopped(status) }
        }
    }

    /// The dashboard's address. A link to an entry opens on that entry; new installs
    /// land on the Accounts tab.
    var dashboardURL: URL {
        if let linkedEntry { return EntryLink.dashboardURL(base: settings.baseURL, entry: linkedEntry) }
        guard accounts.isEmpty, var parts = URLComponents(url: settings.baseURL, resolvingAgainstBaseURL: false) else {
            return settings.baseURL
        }
        parts.path = "/"
        parts.queryItems = [URLQueryItem(name: "tab", value: "accounts")]
        return parts.url ?? settings.baseURL
    }

    var canClassify: Bool { ServerEnvironment.canClassify(settings) }

    /// What the bundled programs run with. Holds the keys, so it is never logged.
    var environment: [String: String] {
        ServerEnvironment.make(settings: settings, paths: paths, apiKey: apiKey, encryptionKey: encryptionKey,
                               microsoftClientSecret: microsoftSecret, builtInMicrosoftClientID: builtInMicrosoftClientID)
    }

    func startOnce() async {
        guard !started else { return }
        started = true
        await start()
    }

    func restart() async {
        phase = .starting
        let server = server
        await Task.detached { server.stop() }.value
        await start()
    }

    private func start() async {
        phase = .starting
        settings = ShellSettings(defaults: .standard)
        do {
            apiKey = try secrets.ensure(.apiKey)
            encryptionKey = try secrets.ensure(.encryptionKey)
            microsoftSecret = try secrets.read(.microsoftClientSecret) ?? ""
            hasMicrosoftSecret = !microsoftSecret.isEmpty
            microsoftSecretChanged = false
            try server.start(environment: environment, port: settings.port)
            try await server.waitUntilReady(at: settings.baseURL)
            let client = ServerClient(baseURL: settings.baseURL, apiKey: apiKey)
            sessionCookies = try await client.signIn()
            signedInAt = Date()
            accounts = (try? await client.accountAddresses()) ?? []
            phase = .running
            dashboardLoad += 1
        } catch {
            server.stop()
            phase = .failed(String(describing: error))
        }
        scheduleTriage()
        await refreshModelStatus()
    }

    func shutDown() {
        triageTimer?.invalidate()
        server.stop()
    }

    private func serverStopped(_ status: Int32) {
        guard phase == .running else { return }
        phase = .failed("The server stopped unexpectedly (exit \(status)).\n\n\(ServerProcess.lastLines(of: paths.serverLog))")
    }

    func reloadDashboard() {
        guard phase == .running else { return }
        linkedEntry = nil
        dashboardLoad += 1
    }

    /// Opens what one of the app's own links names: an entry of the Waiting or Tasks
    /// list. Any other address is ignored. Before the server runs, the entry waits
    /// for the dashboard's first load.
    func open(_ link: URL) {
        guard let entry = EntryLink.entry(in: link, scheme: EntryLink.scheme()) else { return }
        linkedEntry = entry
        dashboardLoad += 1
    }

    /// When the app comes forward: renew the dashboard session if it is getting old,
    /// and look again for accounts and the model server.
    func refreshWhenActive() async {
        guard phase == .running else { return }
        let age = Date().timeIntervalSince(signedInAt)
        let client = ServerClient(baseURL: settings.baseURL, apiKey: apiKey)
        if age > Self.sessionRenewal, let cookies = try? await client.signIn() {
            sessionCookies = cookies
            signedInAt = Date()
            // An expired session has already put the page on its sign-in screen.
            if age > Self.sessionLifetime {
                // The page comes back as it was left, not on an entry a link opened earlier.
                linkedEntry = nil
                dashboardLoad += 1
            }
        }
        await refreshAccounts()
        await refreshModelStatus()
    }

    func refreshAccounts() async {
        guard phase == .running else { return }
        if let found = try? await ServerClient(baseURL: settings.baseURL, apiKey: apiKey).accountAddresses() {
            accounts = found
        }
    }

    /// The web view reports a Microsoft sign-in starting and ending. When it ends the
    /// account list may have grown.
    func signInChanged(_ active: Bool) {
        guard signingIn != active else { return }
        signingIn = active
        if !active { Task { await refreshAccounts() } }
    }

    /// Whether the server was started with Microsoft sign-in switched on.
    var microsoftSignInReady: Bool {
        MicrosoftSignIn.registration(ownClientID: settings.microsoftClientID, ownSecret: microsoftSecret,
                                     builtInClientID: builtInMicrosoftClientID).isSetUp && !microsoftSecretChanged
    }

    /// Stores the Microsoft client secret in the keychain; the server uses it after a restart.
    func saveMicrosoftSecret(_ value: String) -> Bool {
        do {
            try secrets.write(value.trimmingCharacters(in: .whitespacesAndNewlines), for: .microsoftClientSecret)
        } catch {
            return false
        }
        hasMicrosoftSecret = !value.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        microsoftSecretChanged = true
        return true
    }

    func refreshModelStatus() async {
        modelStatus = await ModelServerProbe.check(ShellSettings(defaults: .standard))
    }

    /// Puts the Claude Code setup command on the clipboard. It contains the API key.
    func copyClaudeCommand(highLevel: Bool) -> Bool {
        guard phase == .running, !apiKey.isEmpty else { return false }
        NSPasteboard.general.clearContents()
        let command = ClaudeSetup.command(mcpURL: settings.mcpURL, apiKey: apiKey, highLevel: highLevel)
        return NSPasteboard.general.setString(command, forType: .string)
    }

    func runTriage(_ action: TriageAction, accounts chosen: [String]) async -> (succeeded: Bool, text: String) {
        await Triage.run(action, accounts: chosen, paths: paths, environment: environment)
    }

    /// Proposes on a timer while the app is open. Proposing moves nothing; applying is always by hand.
    private func scheduleTriage() {
        triageTimer?.invalidate()
        guard settings.triageEveryHours > 0 else { return }
        let interval = TimeInterval(settings.triageEveryHours) * 3600
        triageTimer = Timer.scheduledTimer(withTimeInterval: interval, repeats: true) { [weak self] _ in
            Task { @MainActor in
                guard let self, self.phase == .running, self.canClassify, !self.accounts.isEmpty else { return }
                _ = await self.runTriage(.propose, accounts: self.accounts)
            }
        }
    }
}
