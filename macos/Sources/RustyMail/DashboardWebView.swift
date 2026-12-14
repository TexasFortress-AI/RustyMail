import SwiftUI
import WebKit
import RustyMailShell

/// The dashboard, in a web view that is already signed in.
struct DashboardWebView: NSViewRepresentable {
    let url: URL
    let cookies: [HTTPCookie]
    /// Changes whenever the page should be loaded afresh.
    let load: Int

    func makeCoordinator() -> Coordinator { Coordinator() }

    func makeNSView(context: Context) -> WKWebView {
        let view = WKWebView(frame: .zero, configuration: WKWebViewConfiguration())
        view.navigationDelegate = context.coordinator
        view.uiDelegate = context.coordinator
        view.allowsBackForwardNavigationGestures = false
        return view
    }

    func updateNSView(_ view: WKWebView, context: Context) {
        let coordinator = context.coordinator
        coordinator.home = url
        let store = view.configuration.websiteDataStore.httpCookieStore
        if coordinator.cookies != cookies {
            coordinator.cookies = cookies
            cookies.forEach { store.setCookie($0) }
        }
        guard coordinator.loaded != load else { return }
        coordinator.loaded = load
        // The last cookie's completion runs after all of them are stored.
        store.getAllCookies { _ in view.load(URLRequest(url: url)) }
    }

    final class Coordinator: NSObject, WKNavigationDelegate, WKUIDelegate, WKDownloadDelegate {
        var home: URL?
        var cookies: [HTTPCookie] = []
        var loaded = -1

        /// Decides where every link may go; see LinkRouter for the rules.
        private var router: LinkRouter { LinkRouter(home: home) }

        /// The dashboard stays in the window; web and mail links open in the browser.
        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                     decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
            guard let target = action.request.url else { return decisionHandler(.cancel) }
            if action.shouldPerformDownload { return decisionHandler(.download) }
            switch router.destination(for: target) {
            case .dashboard, .inPage:
                return decisionHandler(.allow)
            case .browser:
                if action.targetFrame?.isMainFrame ?? true { NSWorkspace.shared.open(target) }
            case .blocked:
                break
            }
            decisionHandler(.cancel)
        }

        /// Links that ask for a new window follow the same rules: the dashboard loads
        /// here, web and mail links open in the browser, and nothing else opens at all.
        func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                     for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
            guard let target = action.request.url else { return nil }
            switch router.destination(for: target) {
            case .dashboard:
                webView.load(action.request)
            case .browser:
                NSWorkspace.shared.open(target)
            case .inPage, .blocked:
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
