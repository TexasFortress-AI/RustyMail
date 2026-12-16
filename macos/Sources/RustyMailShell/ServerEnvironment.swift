import Foundation

/// The environment the bundled programs run in. The server reads all of its
/// configuration from environment variables; this is the one place they are set.
public enum ServerEnvironment {
    public static let host = "127.0.0.1"
    /// Variables of the app's own environment the programs still need.
    static let inherited = ["HOME", "USER", "LOGNAME", "TMPDIR", "PATH", "LANG", "SSL_CERT_FILE"]

    public static func make(settings: ShellSettings, paths: AppPaths, apiKey: String, encryptionKey: String,
                            microsoftClientSecret: String = "", builtInMicrosoftClientID: String = "",
                            entryLinkScheme: String = EntryLink.scheme(),
                            base: [String: String] = ProcessInfo.processInfo.environment) -> [String: String] {
        var environment = base.filter { inherited.contains($0.key) }
        let origin = "http://\(host):\(settings.port)"
        environment["REST_HOST"] = host
        environment["REST_PORT"] = String(settings.port)
        // The server insists on these two ports being named, though it serves everything on the first.
        environment["SSE_HOST"] = host
        environment["SSE_PORT"] = String(settings.port + 1)
        environment["DASHBOARD_PORT"] = String(settings.port + 2)
        environment["DASHBOARD_HOST"] = host
        environment["DASHBOARD_ENABLED"] = "true"
        environment["DASHBOARD_PATH"] = paths.dashboard.path
        environment["ALLOWED_ORIGINS"] = origin
        environment["RUSTYMAIL_API_KEY"] = apiKey
        environment["ENCRYPTION_MASTER_KEY"] = encryptionKey
        environment["LOCAL_MAIL_PAUSE_DOWNLOADS"] = settings.downloadsPaused ? "1" : "0"
        environment["SYNC_INTERVAL_SECONDS"] = String(settings.syncIntervalSeconds)
        environment["TRIAGE_DASHBOARD_URL"] = origin
        environment["MCP_BACKEND_URL"] = settings.mcpURL.absoluteString
        // Todo Tooling cards made for an entry link back to it in this app.
        environment[EntryLink.prefixSetting] = EntryLink.prefix(scheme: entryLinkScheme)
        environment.merge(models(settings)) { _, new in new }
        let registration = MicrosoftSignIn.registration(ownClientID: settings.microsoftClientID,
                                                        ownSecret: microsoftClientSecret,
                                                        builtInClientID: builtInMicrosoftClientID)
        environment.merge(MicrosoftSignIn.environment(registration, port: settings.port)) { _, new in new }
        return environment
    }

    /// Model settings, only when a local server and a model are named: the server
    /// refuses to start with a model server but no model.
    ///
    /// The assistant model also sorts mail when no decision model is named; with a
    /// decision model it gives the second opinion instead.
    ///
    /// The dashboard's own settings are named after the backend (`OLLAMA_*` or
    /// `MODEL_SERVE_*`); triage's are the same for both, as both answer the same paths.
    static func models(_ settings: ShellSettings) -> [String: String] {
        guard let server = settings.localModelServer else { return [:] }
        let address = server.absoluteString.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        var environment: [String: String] = [:]
        if !settings.chatModel.isEmpty {
            environment[settings.modelBackend.baseURLVariable] = address
            environment[settings.modelBackend.modelVariable] = settings.chatModel
            environment["TRIAGE_MODEL_URL"] = address + "/v1"
            environment[settings.triageModel.isEmpty ? "TRIAGE_MODEL" : "TRIAGE_MODEL_LARGE"] = settings.chatModel
        }
        if !settings.triageModel.isEmpty {
            environment["TRIAGE_DECISION_URL"] = address
            environment["TRIAGE_DECISION_MODEL"] = settings.triageModel
        }
        return environment
    }

    /// Whether triage has a model to sort mail with.
    public static func canClassify(_ settings: ShellSettings) -> Bool {
        let models = models(settings)
        return models["TRIAGE_MODEL"] != nil || models["TRIAGE_DECISION_MODEL"] != nil
    }
}
