import Foundation

/// Where the app's programs, dashboard and data are.
///
/// The programs and the dashboard ship inside the app bundle. Everything the server
/// writes (accounts, the mail cache, logs) goes in Application Support, which is also
/// the server's working directory, because the server uses paths relative to it.
public struct AppPaths: Equatable, Sendable {
    /// Folder of the bundled programs (`Contents/MacOS`).
    public let programs: URL
    /// The built dashboard (`Contents/Resources/dashboard`).
    public let dashboard: URL
    /// `~/Library/Application Support/RustyMail`.
    public let data: URL

    public static let dataFolderName = "RustyMail"
    public static let dashboardFolderName = "dashboard"
    /// Development overrides, for running the Swift program outside an app bundle.
    public static let programsOverride = "RUSTYMAIL_APP_PROGRAMS_DIR"
    public static let dashboardOverride = "RUSTYMAIL_APP_DASHBOARD_DIR"
    public static let dataOverride = "RUSTYMAIL_APP_DATA_DIR"

    public init(programs: URL, dashboard: URL, data: URL) {
        self.programs = programs
        self.dashboard = dashboard
        self.data = data
    }

    public init(bundle: Bundle = .main, environment: [String: String] = ProcessInfo.processInfo.environment,
                fileManager: FileManager = .default) {
        func override(_ name: String) -> URL? {
            environment[name].flatMap { $0.isEmpty ? nil : URL(fileURLWithPath: $0, isDirectory: true) }
        }
        let executableFolder = (bundle.executableURL ?? URL(fileURLWithPath: CommandLine.arguments[0]))
            .deletingLastPathComponent()
        let resources = bundle.resourceURL ?? executableFolder
        let support = fileManager.urls(for: .applicationSupportDirectory, in: .userDomainMask).first
            ?? fileManager.homeDirectoryForCurrentUser.appendingPathComponent("Library/Application Support")
        self.init(
            programs: override(Self.programsOverride) ?? executableFolder,
            dashboard: override(Self.dashboardOverride)
                ?? resources.appendingPathComponent(Self.dashboardFolderName, isDirectory: true),
            data: override(Self.dataOverride)
                ?? support.appendingPathComponent(Self.dataFolderName, isDirectory: true)
        )
    }

    public func program(_ program: BundledProgram) -> URL {
        programs.appendingPathComponent(program.rawValue)
    }

    public var logs: URL { data.appendingPathComponent("logs", isDirectory: true) }
    public var serverLog: URL { logs.appendingPathComponent("server.log") }
    public var previousServerLog: URL { logs.appendingPathComponent("server.previous.log") }
    public var serverPIDFile: URL { data.appendingPathComponent("server.pid") }

    /// Creates the data folders, readable by this user only: they hold mail and account settings.
    public func prepare(fileManager: FileManager = .default) throws {
        let ownerOnly: [FileAttributeKey: Any] = [.posixPermissions: 0o700]
        for folder in [data, logs, data.appendingPathComponent("data", isDirectory: true),
                       data.appendingPathComponent("config", isDirectory: true)] {
            try fileManager.createDirectory(at: folder, withIntermediateDirectories: true, attributes: ownerOnly)
        }
    }
}

/// The Rust programs shipped inside the app.
public enum BundledProgram: String, CaseIterable, Sendable {
    case server = "rustymail-server"
    case sync = "rustymail-sync"
    case triage = "rustymail-triage"
}
