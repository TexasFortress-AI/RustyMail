import Foundation

/// Keep calendar math independent of EventKit permissions and model output.
public enum MailActions {
    public static func firstFree(in window: DateInterval, duration: TimeInterval,
                                 busy: [DateInterval], now: Date) -> Date? {
        guard duration >= 300, duration <= 86400 else { return nil }
        var start = max(window.start, now)
        for event in busy.sorted(by: { $0.start < $1.start }) where event.end > start {
            if start.addingTimeInterval(duration) <= event.start { break }
            start = event.end
        }
        return start.addingTimeInterval(duration) <= window.end ? start : nil
    }

    public static func accepts(_ url: URL?, home: URL) -> Bool {
        guard let url, url.scheme == "http", url.host == "127.0.0.1", url.host == home.host,
              url.port == home.port else { return false }
        return url.path == "/" || url.path == "/index.html" || url.path.isEmpty
    }

    /// Model suggestions can only name ordinary subfolders of a selected directory.
    public static func folderParts(_ path: String) -> [String]? {
        if path.isEmpty { return [] }
        let parts = path.components(separatedBy: "/").map { $0.trimmingCharacters(in: .whitespacesAndNewlines) }
        guard parts.count <= 5, parts.allSatisfy({ part in
            !part.isEmpty && !part.hasPrefix(".") && part.utf8.count <= 100 &&
            part.rangeOfCharacter(from: CharacterSet.controlCharacters.union(CharacterSet(charactersIn: ":\\"))) == nil
        }) else { return nil }
        return parts
    }

    public static func fileName(original: String, proposed: String) -> String? {
        let ext = (original as NSString).pathExtension.lowercased()
        let formats = ["pdf","txt","csv","jpg","jpeg","png","heic","docx","xlsx","pptx","rtf","md","webp","tif","tiff"]
        guard formats.contains(ext) else { return nil }
        var base = proposed
        if base.lowercased().hasSuffix("." + ext) { base.removeLast(ext.count + 1) }
        let forbidden = CharacterSet.controlCharacters.union(CharacterSet(charactersIn: "/:\\"))
        let cleaned = base.components(separatedBy: forbidden).joined(separator: "-")
            .trimmingCharacters(in: .whitespacesAndNewlines.union(CharacterSet(charactersIn: ".")))
        guard !cleaned.isEmpty else { return nil }
        return String(cleaned.prefix(120)) + "." + ext
    }
}

/// Opaque links let Todoist point back to a message without sharing the mailbox address.
public struct MailReference: Codable, Equatable {
    public let account: String
    public let folder: String
    public let uid: Int
    public init(account: String, folder: String, uid: Int) {
        self.account = account
        self.folder = folder
        self.uid = uid
    }

    public func dashboard(base: URL) -> URL {
        base.appending(queryItems: [URLQueryItem(name: "account", value: account),
                                    URLQueryItem(name: "folder", value: folder),
                                    URLQueryItem(name: "uid", value: String(uid))])
    }

    public static func lookup(_ url: URL, defaults: UserDefaults = .standard) -> MailReference? {
        guard url.scheme == EntryLink.scheme(), url.host == "message",
              let id = UUID(uuidString: url.lastPathComponent),
              let data = defaults.data(forKey: "mailLink." + id.uuidString) else { return nil }
        return try? JSONDecoder().decode(Self.self, from: data)
    }

    public func store(_ id: UUID, defaults: UserDefaults = .standard) throws {
        defaults.set(try JSONEncoder().encode(self), forKey: "mailLink." + id.uuidString)
    }
}
