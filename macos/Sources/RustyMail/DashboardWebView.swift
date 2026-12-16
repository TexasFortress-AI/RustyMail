import SwiftUI
import WebKit
import RustyMailShell

/// The dashboard, in a web view that is already signed in.
struct DashboardWebView: NSViewRepresentable {
    let url: URL
    let cookies: [HTTPCookie]
    /// Changes whenever the page should be loaded afresh.
    let load: Int
    /// Told when a Microsoft sign-in takes over the window, and when the dashboard is back.
    let onSigningIn: (Bool) -> Void

    func makeCoordinator() -> Coordinator { Coordinator(home: url) }

    func makeNSView(context: Context) -> WKWebView {
        let config = WKWebViewConfiguration()
        config.userContentController.addScriptMessageHandler(GoogleSetupBridge.shared, contentWorld: .page, name: "googleSetup")
        config.userContentController.addScriptMessageHandler(context.coordinator.actions, contentWorld: .page, name: "mailActions")
        let view = MailWebView(frame: .zero, configuration: config)
        view.navigationDelegate = context.coordinator
        view.uiDelegate = context.coordinator
        view.allowsBackForwardNavigationGestures = false
        return view
    }

    func updateNSView(_ view: WKWebView, context: Context) {
        let coordinator = context.coordinator
        coordinator.actions.home = url
        coordinator.onSigningIn = onSigningIn
        // Only a new address starts over: the query changes when the first account appears,
        // which can happen in the middle of a sign-in.
        if coordinator.navigation.home.host != url.host || coordinator.navigation.home.port != url.port {
            coordinator.navigation = DashboardNavigation(home: url)
        }
        let store = view.configuration.websiteDataStore.httpCookieStore
        if coordinator.cookies != cookies {
            coordinator.cookies = cookies
            cookies.forEach { store.setCookie($0) }
        }
        guard coordinator.loaded != load else { return }
        coordinator.loaded = load
        coordinator.navigation.abandonSignIn()
        onSigningIn(false)
        // The last cookie's completion runs after all of them are stored.
        store.getAllCookies { _ in view.load(URLRequest(url: url)) }
    }

    final class Coordinator: NSObject, WKNavigationDelegate, WKUIDelegate, WKDownloadDelegate {
        let actions = ActionBridge()
        var navigation: DashboardNavigation
        var onSigningIn: (Bool) -> Void = { _ in }
        var cookies: [HTTPCookie] = []
        var loaded = -1

        init(home: URL) { navigation = DashboardNavigation(home: home) }

        /// The dashboard stays in the window and other links open in the browser; a
        /// Microsoft sign-in the dashboard starts runs in the window (DashboardNavigation).
        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                     decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
            guard let target = action.request.url else { return decisionHandler(.cancel) }
            if action.shouldPerformDownload { return decisionHandler(.download) }
            let wasSigningIn = navigation.signingIn
            let decision = navigation.decide(target, mainFrame: action.targetFrame?.isMainFrame ?? true,
                                             linkClicked: action.navigationType == .linkActivated)
            if navigation.signingIn != wasSigningIn { onSigningIn(navigation.signingIn) }
            switch decision {
            case .allow:
                decisionHandler(.allow)
            case .load(let address):
                decisionHandler(.cancel)
                webView.load(URLRequest(url: address))
            case .openInBrowser:
                NSWorkspace.shared.open(target)
                decisionHandler(.cancel)
            case .cancel:
                decisionHandler(.cancel)
            }
        }

        /// Links that ask for a new window follow the same rules (LinkRouter): the dashboard
        /// loads here, web and mail links open in the browser, and nothing else opens at all.
        func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                     for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
            guard let target = action.request.url else { return nil }
            switch navigation.decideNewWindow(target) {
            case .allow, .load:
                webView.load(action.request)
            case .openInBrowser:
                NSWorkspace.shared.open(target)
            case .cancel:
                break
            }
            return nil
        }

        /// What the page cannot show (an attachment) is downloaded instead.
        func webView(_ webView: WKWebView, decidePolicyFor response: WKNavigationResponse,
                     decisionHandler: @escaping (WKNavigationResponsePolicy) -> Void) {
            decisionHandler(response.canShowMIMEType ? .allow : .download)
        }

        func webView(_ webView: WKWebView, navigationAction: WKNavigationAction, didBecome download: WKDownload) {
            download.delegate = self
        }

        func webView(_ webView: WKWebView, navigationResponse: WKNavigationResponse, didBecome download: WKDownload) {
            download.delegate = self
        }

        func download(_ download: WKDownload, decideDestinationUsing response: URLResponse,
                      suggestedFilename: String) async -> URL? {
            let panel = NSSavePanel()
            panel.nameFieldStringValue = suggestedFilename
            panel.directoryURL = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first
            guard await panel.begin() == .OK, let destination = panel.url else { return nil }
            try? FileManager.default.removeItem(at: destination)
            return destination
        }

        /// The page's own confirmations ("Delete this account?") need a native sheet.
        func webView(_ webView: WKWebView, runJavaScriptConfirmPanelWithMessage message: String,
                     initiatedByFrame frame: WKFrameInfo) async -> Bool {
            let alert = NSAlert()
            alert.messageText = message
            alert.addButton(withTitle: "OK")
            alert.addButton(withTitle: "Cancel")
            return alert.runModal() == .alertFirstButtonReturn
        }

        func webView(_ webView: WKWebView, runJavaScriptAlertPanelWithMessage message: String,
                     initiatedByFrame frame: WKFrameInfo) async {
            let alert = NSAlert()
            alert.messageText = message
            alert.runModal()
        }
    }
}

/// WebKit normally consumes clicks even on the non-interactive title. Keep the
/// leading title area draggable without stealing search, button or sign-in clicks.
private final class MailWebView: WKWebView {
    override func mouseDown(with event: NSEvent) {
        let point = convert(event.locationInWindow, from: nil)
        let y = isFlipped ? point.y : bounds.height - point.y
        if let window, let coordinator = navigationDelegate as? DashboardWebView.Coordinator,
           coordinator.navigation.isWindowTitle(at: CGPoint(x: point.x, y: y), on: url) {
            if event.clickCount == 2 {
                window.performZoom(nil)
            } else {
                window.performDrag(with: event)
            }
            return
        }
        super.mouseDown(with: event)
    }
}
