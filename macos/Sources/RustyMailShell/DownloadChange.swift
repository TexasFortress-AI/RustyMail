import Foundation

/// Confirm a particular direction. A stale confirmation must never toggle the other way.
public enum DownloadChange: Sendable {
    case resume, pause

    public init(settings: ShellSettings) {
        self = settings.downloadsPaused ? .resume : .pause
    }

    /// Use the running configuration, leaving any unapplied Settings edits alone.
    /// A failed or interrupted restart must always come back paused.
    public func prepare(current: ShellSettings, defaults: UserDefaults) -> ShellSettings? {
        guard self == DownloadChange(settings: current) else { return nil }
        defaults.set(true, forKey: ShellSettings.Key.downloadsPaused)
        var next = current
        next.downloadsPaused = self == .pause
        return next
    }

    public func didStart(defaults: UserDefaults) {
        defaults.set(self == .pause, forKey: ShellSettings.Key.downloadsPaused)
    }
}
