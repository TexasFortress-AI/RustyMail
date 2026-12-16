import Foundation

/// A link that opens one entry of the Waiting or Tasks list in the app, such as
/// `localmail://entry/12`. The server sends it with the entry's Todo Tooling card, which
/// shows it as a button; it names only the entry, never any mail.
public enum EntryLink {
    static let urlTypesKey = "CFBundleURLTypes"
    static let urlSchemesKey = "CFBundleURLSchemes"
    /// Used when the program runs outside its bundle (tests, `swift run`).
    public static let fallbackScheme = "localmail"
    /// What follows the scheme in a link to an entry.
    public static let host = "entry"
    /// The dashboard's query parameter that names the entry to open (entryLink.ts).
    public static let dashboardParameter = "entry"
    /// The server setting that says what such a link starts with.
    public static let prefixSetting = "FOLLOW_UP_LINK_PREFIX"

    /// The scheme the bundle's Info.plist registers for the app's own links.
    public static func scheme(bundle: Bundle = .main) -> String {
        let types = bundle.object(forInfoDictionaryKey: urlTypesKey) as? [[String: Any]]
        let schemes = types?.compactMap { $0[urlSchemesKey] as? [String] }.flatMap { $0 }
        return schemes?.first ?? fallbackScheme
    }

    /// What a link to an entry starts with; the entry's number follows.
    public static func prefix(scheme: String) -> String { "\(scheme)://\(host)/" }

    /// The entry `url` names, or nil when it is not a link to an entry.
    public static func entry(in url: URL, scheme: String) -> Int? {
        guard url.scheme?.lowercased() == scheme.lowercased(), url.host == host else { return nil }
        let number = url.path.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        guard !number.isEmpty, number.allSatisfy(\.isASCII), number.allSatisfy(\.isNumber),
              let entry = Int(number), entry > 0 else { return nil }
        return entry
    }

    /// The dashboard's address with the entry to open.
    public static func dashboardURL(base: URL, entry: Int) -> URL {
        guard var parts = URLComponents(url: base, resolvingAgainstBaseURL: false) else { return base }
        parts.path = "/"
        parts.queryItems = [URLQueryItem(name: dashboardParameter, value: String(entry))]
        return parts.url ?? base
    }
}
