import AppKit
import WebKit
import RustyMailShell

/// Independent, read-only message windows. Never reuse the dashboard's web view or session.
@MainActor
final class ReaderWindow: NSObject, NSWindowDelegate, WKNavigationDelegate {
    private static var openReaders: [ObjectIdentifier: ReaderWindow] = [:]
    private static var nextOrigin: NSPoint?
    private let document: ReaderDocument
    private let window: NSWindow
    private let web: WKWebView
    private let pin = NSButton(checkboxWithTitle: "Keep on Top", target: nil, action: nil)
    private let printButton = NSButton(title: "Print…", target: nil, action: nil)
    private var completion: ((Any?, String?) -> Void)?

    static func present(_ document: ReaderDocument, reply: @escaping (Any?, String?) -> Void) {
        if document.mode == .print {
            reply(true, nil)
            DispatchQueue.main.async { printDocument(document) }
            return
        }
        let reader = ReaderWindow(document)
        openReaders[ObjectIdentifier(reader)] = reader
        reader.completion = reply
        reader.web.loadHTMLString(document.html, baseURL: nil)
    }

    private init(_ document: ReaderDocument) {
        self.document = document
        let config = WKWebViewConfiguration()
        config.websiteDataStore = .nonPersistent()
        config.defaultWebpagePreferences.allowsContentJavaScript = false
        web = WKWebView(frame: NSRect(x: 0, y: 0, width: 720, height: 720), configuration: config)
        window = NSWindow(contentRect: web.frame, styleMask: [.titled, .closable, .miniaturizable, .resizable],
                          backing: .buffered, defer: false)
        super.init()
        window.isReleasedWhenClosed = false
        window.isRestorable = false
        window.title = document.subject
        window.collectionBehavior = [.fullScreenPrimary]
        window.minSize = NSSize(width: 380, height: 260)
        window.contentView = web
        window.delegate = self
        web.navigationDelegate = self
        web.allowsLinkPreview = false
        pin.target = self
        pin.action = #selector(togglePin)
        pin.state = document.mode == .window ? .on : .off
        togglePin()
        printButton.isEnabled = !document.printBody.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        printButton.target = self
        printButton.action = #selector(printMessage)
        printButton.keyEquivalent = "p"
        printButton.keyEquivalentModifierMask = .command
        printButton.bezelStyle = .rounded
        let controls = NSStackView(views: [pin, printButton])
        controls.spacing = 12
        controls.edgeInsets = NSEdgeInsets(top: 0, left: 4, bottom: 0, right: 8)
        controls.setFrameSize(controls.fittingSize)
        let accessory = NSTitlebarAccessoryViewController()
        accessory.layoutAttribute = .right
        accessory.view = controls
        window.addTitlebarAccessoryViewController(accessory)
    }

    @objc private func togglePin() {
        window.level = pin.state == .on ? .floating : .normal
    }

    // Use the text system's line-aware pagination. Sender table widths, navigation,
    // dashboard controls and linked images have no place in a printed handoff.
    static func printOperation(for document: ReaderDocument, info: NSPrintInfo) -> NSPrintOperation {
        info.horizontalPagination = .fit
        info.verticalPagination = .automatic
        info.isVerticallyCentered = false
        info.leftMargin = 40
        info.rightMargin = 40
        info.topMargin = 40
        info.bottomMargin = 40
        let width = max(100, info.paperSize.width - info.leftMargin - info.rightMargin)
        let text = NSTextView(frame: NSRect(x: 0, y: 0, width: width, height: 1))
        text.isHorizontallyResizable = false
        text.isVerticallyResizable = true
        text.maxSize = NSSize(width: width, height: .greatestFiniteMagnitude)
        text.drawsBackground = false
        let layout = NSMutableParagraphStyle()
        layout.lineSpacing = 2
        layout.lineBreakMode = .byWordWrapping
        func paragraph(_ value: String, _ font: NSFont) {
            text.textStorage?.append(NSAttributedString(string: value, attributes: [
                .font: font, .foregroundColor: NSColor.black, .paragraphStyle: layout
            ]))
        }
        paragraph(document.subject + "\n", .boldSystemFont(ofSize: 17))
        paragraph(document.envelope + "\n\n", .systemFont(ofSize: 10))
        paragraph(document.printBody, .systemFont(ofSize: 12))
        text.sizeToFit()
        text.isEditable = false
        let operation = NSPrintOperation(view: text, printInfo: info)
        operation.jobTitle = document.subject
        operation.showsPrintPanel = true
        operation.showsProgressPanel = true
        return operation
    }

    private static func printDocument(_ document: ReaderDocument) {
        guard NSPrintOperation.current == nil, let info = NSPrintInfo.shared.copy() as? NSPrintInfo else {
            NSSound.beep()
            return
        }
        printOperation(for: document, info: info).run()
    }

    @objc private func printMessage() { Self.printDocument(document) }

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        guard completion != nil else { return }
        window.center()
        Self.nextOrigin = window.cascadeTopLeft(from: Self.nextOrigin ?? .zero)
        window.makeKeyAndOrderFront(nil)
        if document.mode == .fullscreen { window.toggleFullScreen(nil) }
        finish(nil)
    }

    func windowWillEnterFullScreen(_ notification: Notification) {
        pin.isEnabled = false
        window.level = .normal
    }

    func windowDidExitFullScreen(_ notification: Notification) {
        if document.mode == .fullscreen { window.close() }
        else { pin.isEnabled = true; togglePin() }
    }

    func windowWillClose(_ notification: Notification) {
        Self.openReaders.removeValue(forKey: ObjectIdentifier(self))
    }

    private func finish(_ error: String?) {
        completion?(error == nil, error)
        completion = nil
    }

    func webView(_ webView: WKWebView, decidePolicyFor action: WKNavigationAction,
                 decisionHandler: @escaping (WKNavigationActionPolicy) -> Void) {
        let url = action.request.url
        if url?.absoluteString == "about:blank", action.navigationType == .other {
            decisionHandler(.allow)
            return
        }
        decisionHandler(.cancel)
        if action.navigationType == .linkActivated, let url,
           ["http", "https"].contains(url.scheme?.lowercased() ?? "") {
            NSWorkspace.shared.open(url)
        }
    }

    private func fail() {
        finish("Couldn’t open the message. Try Plain Text.")
        window.close()
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { fail() }
    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) { fail() }
}
