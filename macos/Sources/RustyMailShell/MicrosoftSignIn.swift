import Foundation

/// Microsoft sign-in (OAuth2) for Outlook.com, Hotmail and Microsoft 365 mail, which no
/// longer accept a password. It runs through an app registration with Microsoft. A copy
/// of the app can come with one, so there is nothing to enter; someone can also use
/// their own.
public enum MicrosoftSignIn {
    /// Microsoft's registration page accepts a plain-http address only for this host,
    /// so this is where it sends the browser back, not the 127.0.0.1 the app uses.
    public static let redirectHost = "localhost"
    /// The server's path for Microsoft's answer.
    public static let callbackPath = "/api/dashboard/oauth/callback/microsoft"
    /// Where the dashboard sends the window to start a sign-in.
    public static let authorizeHost = "login.microsoftonline.com"
    /// Where an app is registered: Entra ID > App registrations > New registration.
    public static let registrationPage = URL(string: "https://entra.microsoft.com")!
    /// Info.plist key for the client ID of the registration a build comes with.
    /// `scripts/build-app.sh` writes it; a build made without one leaves it out.
    public static let builtInClientIDKey = "MicrosoftClientID"

    public static func redirectBase(port: Int) -> String { "http://\(redirectHost):\(port)" }

    /// The redirect URI to enter in an app registration.
    public static func redirectURI(port: Int) -> String { redirectBase(port: port) + callbackPath }

    /// The client ID this copy of the app came with; empty when it came with none.
    public static func builtInClientID(bundle: Bundle = .main) -> String {
        ((bundle.object(forInfoDictionaryKey: builtInClientIDKey) as? String) ?? "").trimmed
    }

    /// What the server signs in with. A registration for a desktop app has no secret.
    public struct Registration: Equatable, Sendable {
        public let clientID: String
        public let clientSecret: String

        public var isSetUp: Bool { !clientID.isEmpty }
    }

    /// The user's own registration when they entered a client ID, else the one the app
    /// came with. A secret belongs to the registration it was made for, so the built-in
    /// one is never sent the user's.
    public static func registration(ownClientID: String, ownSecret: String, builtInClientID: String) -> Registration {
        if !ownClientID.trimmed.isEmpty {
            return Registration(clientID: ownClientID.trimmed, clientSecret: ownSecret.trimmed)
        }
        return Registration(clientID: builtInClientID.trimmed, clientSecret: "")
    }

    /// The server's settings for a registration; none without a client ID, which leaves
    /// Microsoft sign-in switched off. The secret is named only when there is one.
    public static func environment(_ registration: Registration, port: Int) -> [String: String] {
        guard registration.isSetUp else { return [:] }
        var environment = ["MICROSOFT_CLIENT_ID": registration.clientID,
                           "OAUTH_REDIRECT_BASE_URL": redirectBase(port: port)]
        if !registration.clientSecret.isEmpty { environment["MICROSOFT_CLIENT_SECRET"] = registration.clientSecret }
        return environment
    }
}
