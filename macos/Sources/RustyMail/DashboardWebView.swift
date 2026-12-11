import SwiftUI
import WebKit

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

        private func isDashboard(_ url: URL) -> Bool {
            url.host == home?.host && url.port == home?.port
        }

        /// The dashboard stays in the window; every other link opens in the browser.
        func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                     decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
            guard let target = action.request.url, let scheme = target.scheme else { return decisionHandler(.cancel) }
            if action.shouldPerformDownload { return decisionHandler(.download) }
            if isDashboard(target) || ["about", "blob", "data"].contains(scheme) { return decisionHandler(.allow) }
            if action.targetFrame?.isMainFrame ?? true, ["http", "https", "mailto"].contains(scheme) {
                NSWorkspace.shared.open(target)
            }
            decisionHandler(.cancel)
        }

        /// Links that ask for a new window open in the browser too.
        func webView(_ webView: WKWebView, createWebViewWith configuration: WKWebViewConfiguration,
                     for action: WKNavigationAction, windowFeatures: WKWindowFeatures) -> WKWebView? {
            if let target = action.request.url {
                if isDashboard(target) { webView.load(action.request) } else { NSWorkspace.shared.open(target) }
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
