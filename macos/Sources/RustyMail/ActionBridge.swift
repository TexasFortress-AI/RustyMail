import AppKit
import EventKit
import PDFKit
import WebKit
import RustyMailShell

extension Notification.Name {
    static let reviewMoves = Notification.Name("LocalMail.reviewMoves")
    static let setupClaude = Notification.Name("LocalMail.setupClaude")
}

private struct ActionFailure: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

/// Refuse redirects both for private local inference and for authenticated requests.
private final class DirectOnly: NSObject, URLSessionTaskDelegate {
    func urlSession(_ session: URLSession, task: URLSessionTask,
                    willPerformHTTPRedirection response: HTTPURLResponse,
                    newRequest request: URLRequest,
                    completionHandler: @escaping (URLRequest?) -> Void) { completionHandler(nil) }
}

@MainActor
final class ActionBridge: NSObject, WKScriptMessageHandlerWithReply {
    var home: URL?
    private let calendar = EKEventStore()
    private let session = URLSession(configuration: .ephemeral, delegate: DirectOnly(), delegateQueue: nil)
    private var inFlight = false
    private var credentials: [String: String] = [:]
    private var holds: [String: EKEvent] = [:]
    private var tasks: [String: String] = [:]
    private var saved: [String: URL] = [:]
    private let filesKey = "LocalMail.savedAttachments.v1"
    private var files: [String: String] {
        get { UserDefaults.standard.dictionary(forKey: filesKey) as? [String: String] ?? [:] }
        set { UserDefaults.standard.set(newValue, forKey: filesKey) }
    }

    func userContentController(_ userContentController: WKUserContentController,
                               didReceive message: WKScriptMessage,
                               replyHandler: @escaping (Any?, String?) -> Void) {
        guard let home, message.frameInfo.isMainFrame,
              MailActions.accepts(message.frameInfo.request.url, home: home),
              MailActions.accepts(message.webView?.url, home: home),
              let args = message.body as? [String: Any] else {
            replyHandler(nil, "Open the Local Mail dashboard to use this action.")
            return
        }
        switch args["op"] as? String {
        case "suggestedMoveCount":
            replyHandler(AppModel.shared.suggestedMoves, nil)
            return
        case "reviewMoves", "setupClaude":
            let name: Notification.Name = args["op"] as? String == "reviewMoves" ? .reviewMoves : .setupClaude
            NotificationCenter.default.post(name: name, object: nil)
            replyHandler(true, nil)
            return
        default: break
        }
        if args["op"] as? String == "reader" {
            guard let document = ReaderDocument(args) else {
                replyHandler(nil, "This message is not ready to open.")
                return
            }
            ReaderWindow.present(document, reply: replyHandler)
            return
        }
        guard !inFlight else { replyHandler(nil, "Finish the current action first."); return }
        inFlight = true
        Task {
            defer { inFlight = false }
            do { replyHandler(try await perform(args), nil) }
            catch { replyHandler(nil, error.localizedDescription) }
        }
    }

    private func perform(_ args: [String: Any]) async throws -> Any {
        func field(_ key: String) throws -> String {
            guard let text = args[key] as? String, !text.isEmpty else { throw ActionFailure("Missing " + key) }
            return text
        }
        switch try field("op") {
        case "ask":
            return try await suggest(try field("prompt"), online: try field("mode") == "online")
        case "availability", "hold":
            let window = try interval(args)
            let duration = (args["minutes"] as? Double ?? 30) * 60
            let slot = try await available(window, duration: duration)
            if args["op"] as? String == "availability" { return slot.timeIntervalSince1970 * 1000 }
            guard slot == window.start, let dest = calendar.defaultCalendarForNewEvents else {
                throw ActionFailure("The time or calendar changed. Check availability again.")
            }
            let title = try field("title")
            try confirm("Add this hold to " + dest.title + "?", title + " · " + slot.formatted() + " · " + String(Int(duration / 60)) + " min. No invitations will be sent.", "Add hold")
            guard try await available(window, duration: duration) == slot else { throw ActionFailure("Time is now busy.") }
            let event = EKEvent(eventStore: calendar)
            event.calendar = dest
            event.startDate = slot
            event.endDate = slot.addingTimeInterval(duration)
            event.title = title
            event.availability = .busy
            try calendar.save(event, span: .thisEvent)
            let id = UUID().uuidString
            holds[id] = event
            return id
        case "undoHold":
            let id = try field("id")
            guard let event = holds[id], event.attendees?.isEmpty != false, !event.hasRecurrenceRules else {
                throw ActionFailure("Review this event in Calendar.")
            }
            try confirm("Remove the hold?",event.title + " · " + event.startDate.formatted(),"Remove hold")
            try calendar.remove(event, span: .thisEvent)
            holds[id] = nil
            return true
        case "save":
            return try await saveFile(args)
        case "files":
            return try await matchingFiles(args["query"] as? String ?? "")
        case "reveal":
            guard let path = files[try field("id")] else { throw ActionFailure("File no longer indexed.") }
            NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath:path)])
            return true
        case "undoFile":
            let id = try field("id")
            guard let url = saved[id], files[id] == url.path else { throw ActionFailure("Review the saved file in Finder.") }
            try confirm("Move this copy to the Trash?", url.path + ". This can also remove it from synced devices.", "Move to Trash")
            try FileManager.default.trashItem(at: url, resultingItemURL: nil)
            files[id] = nil
            saved[id] = nil
            return true
        case "task":
            guard let uid = args["uid"] as? Int, uid > 0 else { throw ActionFailure("Mail unavailable.") }
            let ref = MailReference(account: try field("account"), folder: try field("folder"), uid: uid)
            return try await createTask(title: try field("title"), due: args["due"] as? String ?? "", ref: ref)
        case "undoTask":
            let key = try field("id")
            guard let id = tasks[key] else { throw ActionFailure("Review your task in Todoist.") }
            let token = try authorize("Todoist", "Move this new task to completed in Todoist? You can reopen it there.", "Complete task")
            _ = try await request("https://api.todoist.com/api/v1/tasks/" + id + "/close", body: [:], headers: ["Authorization":"Bearer " + token], service: "Todoist")
            tasks[key] = nil
            return true
        case "forgetKeys":
            credentials.removeAll()
            return true
        default: throw ActionFailure("Unknown action.")
        }
    }

    private func interval(_ args: [String:Any]) throws -> DateInterval {
        guard let from = args["start"] as? Double, let to = args["end"] as? Double,
              from.isFinite, to.isFinite, to > from, to-from <= 86400000,
              from > Date().addingTimeInterval(-86400).timeIntervalSince1970 * 1000,
              to < Date().addingTimeInterval(366*86400).timeIntervalSince1970 * 1000
        else { throw ActionFailure("Choose a window of at most one day in the coming year.") }
        return DateInterval(start: Date(timeIntervalSince1970:from/1000), end: Date(timeIntervalSince1970:to/1000))
    }

    private func available(_ window: DateInterval, duration: TimeInterval) async throws -> Date {
        guard try await calendar.requestFullAccessToEvents() else {
            throw ActionFailure("Allow calendar access in System Settings to check for conflicts.")
        }
        let predicate = calendar.predicateForEvents(withStart:window.start, end:window.end, calendars:nil)
        let busy = calendar.events(matching: predicate).compactMap { event -> DateInterval? in
            guard event.status != .canceled, event.availability != .free, event.endDate > event.startDate else { return nil }
            return DateInterval(start:event.startDate, end:event.endDate)
        }
        let nextMinute = Date(timeIntervalSince1970:ceil(Date().timeIntervalSince1970/60)*60)
        guard let start = MailActions.firstFree(in:window, duration:duration, busy:busy, now:nextMinute) else {
            throw ActionFailure("No open slot in that window. Adjust the times or duration.")
        }
        return start
    }

    private func confirm(_ title: String, _ text: String, _ button: String) throws {
        let alert = NSAlert()
        alert.messageText = title
        alert.informativeText = text
        alert.addButton(withTitle:button)
        alert.addButton(withTitle:"Cancel")
        guard alert.runModal() == .alertFirstButtonReturn else { throw ActionFailure("Cancelled.") }
    }

    // Tokens stay in native memory only and never appear in the dashboard.
    private func authorize(_ service: String, _ text: String, _ button: String) throws -> String {
        let alert = NSAlert()
        alert.messageText = button + " · " + service
        alert.informativeText = text.count > 320 ? "Review the exact request below before sending." : text
        let stack = NSStackView()
        stack.orientation = .vertical
        stack.alignment = .leading
        if text.count > 320 {
            let scroll = NSScrollView(frame:NSRect(x:0,y:0,width:430,height:220))
            scroll.hasVerticalScroller = true
            let view = NSTextView(frame:scroll.contentView.bounds)
            view.isEditable = false
            view.string = text
            view.isVerticallyResizable = true
            view.textContainer?.widthTracksTextView = true
            scroll.documentView = view
            scroll.widthAnchor.constraint(equalToConstant:430).isActive = true
            scroll.heightAnchor.constraint(equalToConstant:220).isActive = true
            stack.addArrangedSubview(scroll)
        }
        let field = NSSecureTextField()
        if credentials[service] == nil {
            field.placeholderString = service + " API key (this session only)"
            field.widthAnchor.constraint(equalToConstant:380).isActive = true
            stack.addArrangedSubview(field)
        }
        if !stack.arrangedSubviews.isEmpty {
            stack.frame.size = stack.fittingSize
            alert.accessoryView = stack
        }
        alert.addButton(withTitle:button)
        alert.addButton(withTitle:"Cancel")
        guard alert.runModal() == .alertFirstButtonReturn else { throw ActionFailure("Cancelled.") }
        let token = credentials[service] ?? field.stringValue.trimmingCharacters(in:.whitespacesAndNewlines)
        guard !token.isEmpty else { throw ActionFailure("An API key is required.") }
        credentials[service] = token
        return token
    }

    private func request(_ address: String, body: [String: Any], headers: [String:String], service: String) async throws -> [String:Any] {
        guard let url = URL(string:address) else { throw ActionFailure("Invalid service address.") }
        var req = URLRequest(url:url,timeoutInterval:100)
        req.httpMethod = "POST"
        req.httpBody = try JSONSerialization.data(withJSONObject:body)
        req.setValue("application/json",forHTTPHeaderField:"Content-Type")
        for (key,value) in headers { req.setValue(value,forHTTPHeaderField:key) }
        let (data,response) = try await session.data(for:req)
        let code = (response as? HTTPURLResponse)?.statusCode ?? 0
        if code == 401 || code == 403 { credentials[service] = nil }
        guard (200...299).contains(code) else { throw ActionFailure(service + " returned HTTP " + String(code)) }
        if code == 204 { return [:] }
        return try JSONSerialization.jsonObject(with:data) as? [String:Any] ?? [:]
    }

    private func suggest(_ prompt: String, online: Bool) async throws -> String {
        guard prompt.utf8.count <= 150000 else { throw ActionFailure("Select fewer messages.") }
        if online {
            let token = try authorize("Anthropic","Selected email text and instructions will go to the Claude API. Usage may incur charges.\n\n" + prompt,"Send to Claude")
            let result = try await request("https://api.anthropic.com/v1/messages", body:[
                "model":"claude-sonnet-4-6","max_tokens":900,"messages":[["role":"user","content":prompt]]
            ],headers:["x-api-key":token,"anthropic-version":"2023-06-01"], service:"Anthropic")
            if let blocks = result["content"] as? [[String:Any]], let text = blocks.first?["text"] as? String { return text }
        } else {
            let settings = ShellSettings(defaults:.standard)
            guard let server = settings.localModelServer, !settings.chatModel.isEmpty else {
                throw ActionFailure("Choose a local chat model under Settings → Models first.")
            }
            let result = try await request(server.appendingPathComponent("api/generate").absoluteString,
                body:["model":settings.chatModel,"stream":false,"format":"json","prompt":prompt],
                headers:[:],service:"Local model")
            if let text = result["response"] as? String { return text }
        }
        throw ActionFailure("No suggestion returned. Try again.")
    }

    private func createTask(title: String, due: String, ref: MailReference) async throws -> String {
        let token = try authorize("Todoist",title + (due.isEmpty ? "" : "\nDue " + due) + "\nIncludes a private link back to this email.", "Add to Todoist")
        let id = UUID()
        try ref.store(id)
        var body = ["content":title, "description":"Open in Local Mail: localmail://message/" + id.uuidString]
        if !due.isEmpty { body["due_date"] = due }
        let result = try await request("https://api.todoist.com/api/v1/tasks",body:body,
            headers:["Authorization":"Bearer " + token, "X-Request-Id":id.uuidString],service:"Todoist")
        guard let task = result["id"] as? String, !task.isEmpty, task.allSatisfy({ $0.isLetter || $0.isNumber }) else {
            throw ActionFailure("Check Todoist before retrying. No task ID was returned.")
        }
        tasks[id.uuidString] = task
        return id.uuidString
    }

    // Finder's save panel includes installed File Providers. No account tokens or
    // arbitrary filesystem paths cross the bridge.
    private func saveFile(_ args: [String:Any]) async throws -> String {
        guard let original = args["original"] as? String, let proposed = args["name"] as? String,
              let name = MailActions.fileName(original:original, proposed:proposed),
              let encoded = args["bytes"] as? String, encoded.count <= 28_000_000,
              let bytes = Data(base64Encoded:encoded), !bytes.isEmpty else {
            throw ActionFailure("Use Download for this file type or files larger than 20 MB.")
        }
        guard let parts = MailActions.folderParts(args["folder"] as? String ?? "") else {
            throw ActionFailure("Use a relative folder like Projects / Cabin, or clear it to save directly.")
        }
        let panel = NSOpenPanel()
        panel.title = "Choose a destination"
        panel.prompt = "Review location"
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.canCreateDirectories = true
        panel.message = "Pick a Mac or synced drive folder. Review the proposed subfolders and file name next."
        guard await panel.begin() == .OK, let base = panel.url else { throw ActionFailure("Cancelled.") }
        let root = base.resolvingSymlinksInPath()
        let destination = parts.reduce(root) { $0.appendingPathComponent($1, isDirectory:true) }
        let url = destination.appendingPathComponent(name)
        try confirm("Save this copy?",url.path + "\nMissing folders will be created. Existing files will not be replaced.","Save copy")
        var cursor = root
        for part in parts {
            cursor.appendPathComponent(part, isDirectory:true)
            if !FileManager.default.fileExists(atPath:cursor.path) {
                try FileManager.default.createDirectory(at:cursor, withIntermediateDirectories:false)
            }
            let info = try cursor.resourceValues(forKeys:[.isDirectoryKey,.isSymbolicLinkKey,.isPackageKey])
            guard info.isDirectory == true, info.isSymbolicLink != true, info.isPackage != true else {
                throw ActionFailure("Select an ordinary folder without linked subfolders.")
            }
        }
        try bytes.write(to:url,options:.withoutOverwriting)
        let id = UUID().uuidString
        files[id] = url.path
        saved[id] = url
        return id
    }

    private func matchingFiles(_ query: String) async throws -> [[String:String]] {
        let paths = files
        let words = query.lowercased().split(whereSeparator: { $0.isWhitespace }).map(String.init)
        return await Task.detached(priority:.utility) {
            var matches: [[String:String]] = []
            for (id,path) in paths {
                if matches.count >= 40 { break }
                let url = URL(fileURLWithPath:path)
                var contents = path.lowercased()
                if !words.allSatisfy(contents.contains), url.pathExtension.lowercased() == "pdf",
                   let info = try? url.resourceValues(forKeys:[.isRegularFileKey,.isSymbolicLinkKey,.fileSizeKey]),
                   info.isRegularFile == true, info.isSymbolicLink != true, (info.fileSize ?? Int.max) <= 20_971_520,
                   let doc = PDFDocument(url:url) {
                    for i in 0..<min(doc.pageCount, 60) {
                        contents += " " + (doc.page(at:i)?.string ?? "").lowercased()
                        if words.allSatisfy(contents.contains) { break }
                    }
                }
                if words.allSatisfy(contents.contains) {
                    matches.append(["id":id,"name":url.lastPathComponent,"folder":url.deletingLastPathComponent().lastPathComponent])
                }
            }
            return matches
        }.value
    }
}
