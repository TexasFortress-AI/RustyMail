import Foundation

/// Where a link the dashboard's web view is asked to follow may go.
///
/// Mail is untrusted, and a link in it can name any scheme this Mac has a handler for.
/// Both ways a link arrives (a navigation, and a link that asks for a new window) are
/// decided here, so neither can hand the system something the other would refuse.
public struct LinkRouter: Equatable, Sendable {
    public enum Destination: Equatable, Sendable {
        /// The dashboard itself: stays in the window.
        case dashboard
        /// Content the page makes for itself (`about:`, `blob:`, `data:`): stays in the page.
        case inPage
        /// A web or mail link: handed to the browser or the mail program.
        case browser
        /// Anything else (`file:`, `ssh:`, another app's own scheme): goes nowhere.
        case blocked
    }

    /// Schemes that may leave the app.
    public static let browserSchemes: Set<String> = ["http", "https", "mailto"]
    /// Schemes the page uses for its own content.
    public static let inPageSchemes: Set<String> = ["about", "blob", "data"]
    static let defaultPorts = ["http": 80, "https": 443]

    /// The dashboard's address; nil until the server is up, and then nothing is the dashboard.
    public let home: URL?

    public init(home: URL?) {
        self.home = home
    }

    public func destination(for url: URL) -> Destination {
        guard let scheme = url.scheme?.lowercased() else { return .blocked }
        if isDashboard(url) { return .dashboard }
        if Self.inPageSchemes.contains(scheme) { return .inPage }
        if Self.browserSchemes.contains(scheme) { return .browser }
        return .blocked
    }

    /// Same origin as the dashboard: scheme, host and port all match.
    public func isDashboard(_ url: URL) -> Bool {
        guard let home, let homeOrigin = Self.origin(of: home), let origin = Self.origin(of: url) else { return false }
        return origin == homeOrigin
    }

    private struct Origin: Equatable {
        let scheme: String
        let host: String
        let port: Int
    }

    /// Nil for a URL with no host, or with a scheme that has no port to compare.
    private static func origin(of url: URL) -> Origin? {
        guard let scheme = url.scheme?.lowercased(), let host = url.host?.lowercased(), !host.isEmpty,
              let port = url.port ?? defaultPorts[scheme] else { return nil }
        return Origin(scheme: scheme, host: host, port: port)
    }
}
