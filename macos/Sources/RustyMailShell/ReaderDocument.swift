import Foundation

/// A snapshot of just the message being read. Never include the inbox or action panels.
public struct ReaderDocument {
    public let subject: String
    public let html: String
    public let mode: Mode
    public let printBody: String
    public let envelope: String

    public enum Mode: String { case window, fullscreen, print }

    public init?(_ fields: [String: Any]) {
        guard let mode = Mode(rawValue: fields["mode"] as? String ?? ""),
              let subject = fields["subject"] as? String, let from = fields["from"] as? String,
              let to = fields["to"] as? String, let date = fields["date"] as? String,
              let content = fields["content"] as? String, let formatted = fields["formatted"] as? Bool
        else { return nil }
        self.subject = subject
        self.mode = mode
        let text = formatted ? fields["printText"] as? String : content
        guard let text, !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || mode != .print else {
            return nil
        }
        printBody = text
        envelope = ["From: " + from, to.isEmpty ? nil : "To: " + to, "Date: " + date]
            .compactMap { $0 }.joined(separator: "\n")
        func escape(_ text: String) -> String {
            text.replacingOccurrences(of: "&", with: "&amp;")
                .replacingOccurrences(of: "<", with: "&lt;")
                .replacingOccurrences(of: ">", with: "&gt;")
        }
        // Formatted mail has already passed through the dashboard's sanitizer.
        // This document runs without scripting, cookies or external subresources.
        let body = formatted ? content : "<div class=\"plain\">\(escape(content))</div>"
        let recipients = to.isEmpty ? "" : "<div>To: \(escape(to))</div>"
        html = """
        <!doctype html><html><head><meta charset="utf-8">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src data:; base-uri 'none'; form-action 'none'">
        <style>
        * {box-sizing:border-box} body {margin:0; font:15px/1.55 -apple-system,sans-serif; color:#172033; background:white; overflow-wrap:anywhere}
        main {margin:auto; max-width:860px; padding:24px 5%}
        header {border-bottom:1px solid #ccd1d9; padding-bottom:14px; margin-bottom:16px; color:#49566a; font-size:13px; break-inside:avoid}
        h1 {font-size:21px; line-height:1.25; color:#131a27; margin:0 0 8px}
        .plain,pre {white-space:pre-wrap} table,td,div,img {max-width:100%!important; min-width:0!important}
        img {height:auto!important} table {border-collapse:collapse} a {color:#1558a2}
        @media print {
          main {max-width:none; padding:0} body {font-size:11pt} header {color:black; font-size:10pt}
          h1 {font-size:15pt} img {break-inside:avoid} pre {overflow-wrap:anywhere}
        }
        </style></head><body><main><header><h1>\(escape(subject))</h1>
        <div>From: \(escape(from))</div>\(recipients)<div>Date: \(escape(date))</div></header>
        <article>\(body)</article></main></body></html>
        """
    }
}
