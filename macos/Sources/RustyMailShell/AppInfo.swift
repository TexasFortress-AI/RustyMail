import Foundation

/// The app's name as people see it. It comes from the bundle's Info.plist, so the name is
/// set in one place.
public enum AppInfo {
    public static let nameKey = "CFBundleName"
    /// Used when the program runs outside its bundle (tests, `swift run`).
    public static let fallbackName = "RustyMail"

    public static func name(bundle: Bundle = .main) -> String {
        (bundle.object(forInfoDictionaryKey: nameKey) as? String) ?? fallbackName
    }
}
