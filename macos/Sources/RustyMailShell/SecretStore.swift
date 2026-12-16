import Foundation
import Security

/// What the app keeps in the keychain and never shows: two keys it makes on first
/// launch, and the Microsoft client secret, which the user pastes in once.
public enum Secret: String, CaseIterable, Sendable {
    /// What the dashboard, Claude and triage present to the server.
    case apiKey = "api-key"
    case googleDesktopClient = "google-desktop-client"
    /// Encrypts mail account passwords at rest. Losing it means signing in to each account again.
    case encryptionKey = "encryption-master-key"
    /// The secret of the user's own Microsoft app registration, for Microsoft sign-in.
    case microsoftClientSecret = "microsoft-client-secret"
}

public protocol SecretStore {
    func read(_ secret: Secret) throws -> String?
    func write(_ value: String, for secret: Secret) throws
}

public struct SecretStoreError: Error, CustomStringConvertible {
    public let description: String
}

public extension SecretStore {
    /// The stored secret, made and saved first if there is none yet.
    func ensure(_ secret: Secret, allowCreation: Bool = true) throws -> String {
        if let existing = try read(secret), !existing.isEmpty { return existing }
        guard allowCreation else {
            throw SecretStoreError(description: "Existing mail data found, but its encryption key is missing. Check your login keychain and the signing identity of this build. Your saved accounts were left untouched.")
        }
        let made = try Secrets.random()
        try write(made, for: secret)
        return made
    }
}

public enum Secrets {
    /// The server wants its encryption key as 32 bytes in hex; the API key uses the same shape.
    public static let byteCount = 32

    public static func random() throws -> String {
        var bytes = [UInt8](repeating: 0, count: byteCount)
        let status = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        guard status == errSecSuccess else {
            throw SecretStoreError(description: "Could not make a random key (\(status)).")
        }
        return bytes.map { String(format: "%02x", $0) }.joined()
    }
}

/// The login keychain, under the app's own service name.
public struct KeychainSecretStore: SecretStore {
    public static let service = "RustyMail app"

    public init() {}

    private func query(_ secret: Secret) -> [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: Self.service,
         kSecAttrAccount as String: secret.rawValue]
    }

    public func read(_ secret: Secret) throws -> String? {
        var query = query(secret)
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var found: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &found)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess, let data = found as? Data else {
            throw SecretStoreError(description: "The keychain would not give up \(secret.rawValue): \(Self.message(status))")
        }
        return String(data: data, encoding: .utf8)
    }

    public func write(_ value: String, for secret: Secret) throws {
        let data = Data(value.utf8)
        var status = SecItemUpdate(query(secret) as CFDictionary, [kSecValueData as String: data] as CFDictionary)
        if status == errSecItemNotFound {
            var item = query(secret)
            item[kSecValueData as String] = data
            item[kSecAttrLabel as String] = "RustyMail \(secret.rawValue)"
            status = SecItemAdd(item as CFDictionary, nil)
        }
        guard status == errSecSuccess else {
            throw SecretStoreError(description: "The keychain would not store \(secret.rawValue): \(Self.message(status))")
        }
    }

    private static func message(_ status: OSStatus) -> String {
        (SecCopyErrorMessageString(status, nil) as String?) ?? "error \(status)"
    }
}
