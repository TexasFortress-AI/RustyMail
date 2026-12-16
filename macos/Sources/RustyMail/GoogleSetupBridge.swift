import AppKit
import UniformTypeIdentifiers
import WebKit
import RustyMailShell

/// The selected file stays in the native app. Only non-secret draft fields
/// survive the server restart, in memory, until the dashboard asks for them.
@MainActor
final class GoogleSetupBridge: NSObject, WKScriptMessageHandlerWithReply {
    static let shared = GoogleSetupBridge()
    private var draft: [String: Any]?
    private var picking = false

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage,
                               replyHandler: @escaping (Any?, String?) -> Void) {
        let model = AppModel.shared
        let home = model.settings.baseURL
        let origin = message.frameInfo.securityOrigin
        guard message.frameInfo.isMainFrame, origin.protocol == home.scheme, origin.host == home.host,
              origin.port == home.port, message.webView?.url?.host == home.host,
              message.webView?.url?.port == home.port, let window = message.webView?.window,
              let payload = message.body as? [String: Any] else {
            replyHandler(nil, "Return to Local Mail to continue.")
            return
        }
        if payload["action"] as? String == "resume" {
            replyHandler(draft ?? [:], nil)
            draft = nil
            return
        }
        guard payload["action"] as? String == "choose", !picking, !model.googleReady,
              let email = payload["email"] as? String, email.contains("@"), email.count <= 254 else {
            replyHandler(nil, "Check your email address and try again.")
            return
        }
        picking = true
        let panel = NSOpenPanel()
        panel.title = "Set up Google sign-in"
        panel.message = "Choose the Google setup file for Local Mail. Your email address will stay in the form."
        panel.allowedContentTypes = [.json]
        panel.directoryURL = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask).first
        panel.prompt = "Set up Google"
        panel.beginSheetModal(for: window) { [self] result in
            picking = false
            guard result == .OK, let url = panel.url else { replyHandler(false, nil); return }
            do {
                let client = try GoogleRegistration.parse(Data(contentsOf: url))
                try model.importGoogle(client)
                draft = ["email": email, "name": payload["name"] as? String ?? "",
                         "isDefault": payload["isDefault"] as? Bool ?? false,
                         "editing": payload["editing"] as? Bool ?? false]
                replyHandler(true, nil)
                Task { await model.restart() }
            } catch {
                replyHandler(nil, "Couldn’t use that file. Choose the Desktop app JSON downloaded for Local Mail.")
            }
        }
    }
}
