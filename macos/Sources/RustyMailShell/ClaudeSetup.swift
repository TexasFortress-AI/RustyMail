import Foundation

/// The one command that connects Claude Code to this app's server.
public enum ClaudeSetup {
    /// The names Claude Code lists the server under, one per tool set.
    public static let serverName = "local-mail"
    public static let highLevelServerName = "local-mail-assistant"

    /// The server's detailed tools, or (`highLevel`) its smaller set that hands whole
    /// jobs to the local model.
    public static func endpoint(mcpURL: URL, highLevel: Bool) -> URL {
        guard highLevel, var parts = URLComponents(url: mcpURL, resolvingAgainstBaseURL: false) else { return mcpURL }
        parts.queryItems = [URLQueryItem(name: "variant", value: "high-level")]
        return parts.url ?? mcpURL
    }

    /// Contains the API key, so it is only ever put on the clipboard, never shown.
    public static func command(mcpURL: URL, apiKey: String, highLevel: Bool = false) -> String {
        let name = highLevel ? highLevelServerName : serverName
        return "claude mcp add --transport http --scope user \(name) '\(endpoint(mcpURL: mcpURL, highLevel: highLevel).absoluteString)'"
            + " --header \"Authorization: Bearer \(apiKey)\""
    }
}
