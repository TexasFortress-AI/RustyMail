import Foundation

/// Read only the installed client fields. The app fixes all OAuth URLs itself.
public struct GoogleRegistration: Codable, Sendable {
    public let client_id: String
    public let client_secret: String
    private struct Download: Decodable { let installed: GoogleRegistration }
    public enum ImportError: Error { case invalid, differentClient }

    public static func parse(_ bytes: Data) throws -> GoogleRegistration {
        let client = try JSONDecoder().decode(Download.self, from: bytes).installed
        guard client.client_id.hasSuffix(".apps.googleusercontent.com"),
              !client.client_secret.trimmed.isEmpty else { throw ImportError.invalid }
        return client
    }

    public static func stored(in store: SecretStore) throws -> GoogleRegistration? {
        guard let value = try store.read(.googleDesktopClient) else { return nil }
        return try JSONDecoder().decode(GoogleRegistration.self, from: Data(value.utf8))
    }

    public func save(in store: SecretStore) throws {
        if let existing = try Self.stored(in: store), existing.client_id != client_id {
            throw ImportError.differentClient
        }
        let encoded = try JSONEncoder().encode(self)
        try store.write(String(decoding: encoded, as: UTF8.self), for: .googleDesktopClient)
    }
}
