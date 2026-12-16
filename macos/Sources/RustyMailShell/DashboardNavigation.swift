import CoreGraphics
import Foundation

/// Decides where a page the dashboard's window is asked to open should go. The
/// dashboard stays in the window and other links go to the browser, with one exception:
/// a sign-in the dashboard starts with Microsoft runs in the window, so that its answer
/// comes back to the app.
public struct DashboardNavigation {
    public enum Decision: Equatable {
        /// Load it in the window.
        case allow
        /// Load this address in the window instead.
        case load(URL)
        /// Hand it to the user's browser.
        case openInBrowser
        case cancel
    }

    /// The dashboard's own address.
    public let home: URL
    /// True from the moment the dashboard sends the window to Microsoft until the
    /// window is back on the dashboard.
    public private(set) var signingIn = false

    public init(home: URL) { self.home = home }

    /// Which links are the dashboard, which may leave the app, and which go nowhere.
    private var router: LinkRouter { LinkRouter(home: home) }

    /// Only the non-interactive leading part of the compact header can move the window.
    /// These point dimensions match .mac-title-row and its title in TopBar.css.
    public func isWindowTitle(at point: CGPoint, on page: URL?) -> Bool {
        guard !signingIn, let page, page.scheme == home.scheme, router.destination(for: page) == .dashboard else { return false }
        return CGRect(x: 0, y: 0, width: 176, height: 32).contains(point)
    }

    /// Microsoft sends the window back to the server under the name "localhost"; the
    /// app's session belongs to the address it uses itself, so the page is loaded there.
    private func homeAddress(for url: URL) -> URL? {
        guard url.scheme?.lowercased() == "http", url.host?.lowercased() == MicrosoftSignIn.redirectHost, url.port == home.port,
              var parts = URLComponents(url: url, resolvingAgainstBaseURL: false) else { return nil }
        parts.host = home.host
        return parts.url
    }

    /// - Parameters:
    ///   - mainFrame: whether the whole window is navigating, as opposed to a frame in the page.
    ///   - linkClicked: whether the user clicked a link, as opposed to the page sending the window somewhere.
    public mutating func decide(_ target: URL, mainFrame: Bool, linkClicked: Bool) -> Decision {
        let destination = router.destination(for: target)
        if destination == .inPage { return .allow }
        if destination == .dashboard {
            if mainFrame { signingIn = false }
            return .allow
        }
        if let redirected = homeAddress(for: target) { return mainFrame ? .load(redirected) : .cancel }
        // A link in a message never starts a sign-in; only the dashboard's own redirect does.
        let startsSignIn = mainFrame && !linkClicked && target.host == MicrosoftSignIn.authorizeHost
        if target.scheme?.lowercased() == "https", signingIn || startsSignIn {
            signingIn = true
            return .allow
        }
        if mainFrame, destination == .browser { return .openInBrowser }
        return .cancel
    }

    /// Where a link that asks for a new window goes. The same rules, without the
    /// sign-in: the dashboard loads in the window, web and mail links go to the
    /// browser, and any other scheme goes nowhere.
    public func decideNewWindow(_ target: URL) -> Decision {
        switch router.destination(for: target) {
        case .dashboard: return .load(target)
        case .browser: return .openInBrowser
        case .inPage, .blocked: return .cancel
        }
    }

    /// Leaves a sign-in without finishing it, as when the user goes back to their mail.
    public mutating func abandonSignIn() { signingIn = false }
}
