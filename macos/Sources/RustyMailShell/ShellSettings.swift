import Foundation

/// The settings the app keeps for itself (in its preferences), as opposed to mail
/// accounts, which the server keeps.
public struct ShellSettings: Equatable, Sendable {
    /// Port of the server on this Mac. A server run from the repository uses 9437, so
    /// the app takes a different one and both can run side by side.
    public var port: Int
    /// Seconds between background mail syncs.
    public var syncIntervalSeconds: Int
    public var downloadsPaused = true
    /// Which kind of local model server is at `modelServerURL`.
    public var modelBackend: ModelBackend
    /// Address of the local model server (Ollama or model_serve); empty for none.
    public var modelServerURL: String
    /// Model for the dashboard's assistant and for triage's second opinion.
    public var chatModel: String
    /// Model that sorts mail into buckets.
    public var triageModel: String
    /// Hours between automatic triage proposals while the app is open; 0 for never.
    public var triageEveryHours: Int
    /// Client ID of the user's own Microsoft app registration; empty to use the one the app came with.
    public var microsoftClientID: String

    public static let defaultPort = 9467
    public static let defaultSyncIntervalSeconds = 300
    public static let defaultModelBackend = ModelBackend.ollama
    public static let defaultModelServerURL = defaultModelBackend.defaultServerURL
    public static let validPorts = 1024...65533

    public enum Key {
        public static let downloadsPaused = "downloadsPaused"
        public static let port = "serverPort"
        public static let syncIntervalSeconds = "syncIntervalSeconds"
        public static let modelBackend = "modelBackend"
        public static let modelServerURL = "modelServerURL"
        public static let chatModel = "chatModel"
        public static let triageModel = "triageModel"
        public static let triageEveryHours = "triageEveryHours"
        public static let microsoftClientID = "microsoftClientID"
    }

    public init(port: Int = ShellSettings.defaultPort,
                syncIntervalSeconds: Int = ShellSettings.defaultSyncIntervalSeconds,
                modelBackend: ModelBackend = ShellSettings.defaultModelBackend,
                modelServerURL: String? = nil,
                chatModel: String = "", triageModel: String = "", triageEveryHours: Int = 0,
                microsoftClientID: String = "") {
        self.port = port
        self.syncIntervalSeconds = syncIntervalSeconds
        self.modelBackend = modelBackend
        // Each backend listens somewhere else, so an address nobody gave is the backend's own.
        self.modelServerURL = modelServerURL ?? modelBackend.defaultServerURL
        self.chatModel = chatModel
        self.triageModel = triageModel
        self.triageEveryHours = triageEveryHours
        self.microsoftClientID = microsoftClientID
    }

    /// Reads the stored settings; anything missing or out of range falls back to its default.
    public init(defaults: UserDefaults) {
        self.init()
        let storedPort = defaults.integer(forKey: Key.port)
        if Self.validPorts.contains(storedPort) { port = storedPort }
        downloadsPaused = defaults.object(forKey: Key.downloadsPaused) as? Bool ?? true
        let storedInterval = defaults.integer(forKey: Key.syncIntervalSeconds)
        if storedInterval >= 60 { syncIntervalSeconds = storedInterval }
        if let stored = defaults.string(forKey: Key.modelBackend), let backend = ModelBackend(rawValue: stored) {
            modelBackend = backend
            modelServerURL = backend.defaultServerURL
        }
        if let url = defaults.string(forKey: Key.modelServerURL) { modelServerURL = url.trimmed }
        chatModel = (defaults.string(forKey: Key.chatModel) ?? "").trimmed
        triageModel = (defaults.string(forKey: Key.triageModel) ?? "").trimmed
        triageEveryHours = max(0, defaults.integer(forKey: Key.triageEveryHours))
        microsoftClientID = (defaults.string(forKey: Key.microsoftClientID) ?? "").trimmed
    }

    public var baseURL: URL { URL(string: "http://127.0.0.1:\(port)")! }
    public var mcpURL: URL { baseURL.appendingPathComponent("mcp") }

    /// The model server's address when it is on this Mac, which is all the server accepts.
    public var localModelServer: URL? {
        guard let url = URL(string: modelServerURL), let host = url.host, url.scheme == "http" || url.scheme == "https",
              ["127.0.0.1", "localhost", "::1"].contains(host) else { return nil }
        return url
    }
}

extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }
}
