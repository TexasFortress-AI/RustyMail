import Foundation

/// The few requests the app itself makes to its server.
public struct ServerClient: Sendable {
    public let baseURL: URL
    private let apiKey: String

    public struct Failure: Error, CustomStringConvertible {
        public let description: String
    }

    public static let sessionPath = "api/dashboard/session"
    public static let accountsPath = "api/dashboard/accounts"
    public static let apiKeyHeader = "X-Api-Key"

    public init(baseURL: URL, apiKey: String) {
        self.baseURL = baseURL
        self.apiKey = apiKey
    }

    /// Signs in the way the dashboard's own sign-in page does, and returns the session
    /// cookie to give to the web view, so the key itself never enters the page.
    public func signIn() async throws -> [HTTPCookie] {
        let url = baseURL.appendingPathComponent(Self.sessionPath)
        var request = URLRequest(url: url)
        request.httpMethod = "POST"
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.httpBody = try JSONEncoder().encode(["api_key": apiKey])
        request.httpShouldHandleCookies = false
        let (_, response) = try await URLSession.shared.data(for: request)
        guard let http = response as? HTTPURLResponse, http.statusCode == 204,
              let headers = http.allHeaderFields as? [String: String] else {
            throw Failure(description: "The server refused the app's sign-in.")
        }
        let cookies = HTTPCookie.cookies(withResponseHeaderFields: headers, for: url)
        guard !cookies.isEmpty else { throw Failure(description: "The server sent no session cookie.") }
        return cookies
    }

    /// Email addresses of the accounts set up in the dashboard.
    public func accountAddresses() async throws -> [String] {
        var request = URLRequest(url: baseURL.appendingPathComponent(Self.accountsPath))
        request.setValue(apiKey, forHTTPHeaderField: Self.apiKeyHeader)
        let (data, response) = try await URLSession.shared.data(for: request)
        guard (response as? HTTPURLResponse)?.statusCode == 200 else {
            throw Failure(description: "The server would not list the accounts.")
        }
        return try Self.addresses(inAccountList: data)
    }

    static func addresses(inAccountList data: Data) throws -> [String] {
        struct AccountList: Decodable {
            struct Account: Decodable { let email_address: String }
            let accounts: [Account]
        }
        return try JSONDecoder().decode(AccountList.self, from: data).accounts.map(\.email_address)
    }
}
