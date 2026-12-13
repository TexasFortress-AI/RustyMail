import Foundation

/// Runs the bundled server as a child of the app, and stops it and whatever it started.
///
/// The server starts `rustymail-sync` as its own child on a timer, so stopping has to
/// reach one level down as well. If the app dies without stopping it, the next launch
/// finds the old server through its recorded process id and stops it first.
public final class ServerProcess: @unchecked Sendable {
    public struct Failure: Error, CustomStringConvertible {
        public let description: String
    }

    private let paths: AppPaths
    private let lock = NSLock()
    private var process: Process?
    private var stopping = false
    /// Called, off the main thread, when the server exits without being asked to.
    public var onUnexpectedExit: (@Sendable (Int32) -> Void)?

    public static let startTimeout: TimeInterval = 30
    /// How long the server gets to finish before it is killed. It would otherwise wait on
    /// the dashboard's open event stream; its database survives being cut off.
    static let stopTimeout: TimeInterval = 2

    public init(paths: AppPaths) {
        self.paths = paths
    }

    public var isRunning: Bool {
        lock.withLock { process?.isRunning ?? false }
    }

    /// Starts the server in the data folder, listening on `port`, with its output going to the log file.
    public func start(environment: [String: String], port: Int) throws {
        let executable = paths.program(.server)
        guard FileManager.default.isExecutableFile(atPath: executable.path) else {
            throw Failure(description: "The server program is missing from the app: \(executable.path)")
        }
        try paths.prepare()
        stopLeftover()
        // Whatever answers on the port now is not this app's server, and would be mistaken for it.
        guard !Self.isListening(on: port) else {
            throw Failure(description: "Port \(port) is already in use by another program on this Mac.")
        }
        let log = try freshLog()
        let child = Process()
        child.executableURL = executable
        child.currentDirectoryURL = paths.data
        child.environment = environment
        child.standardInput = FileHandle.nullDevice
        child.standardOutput = log
        child.standardError = log
        child.terminationHandler = { [weak self] finished in
            guard let self else { return }
            let wasAsked = self.lock.withLock { self.stopping }
            try? FileManager.default.removeItem(at: self.paths.serverPIDFile)
            if !wasAsked { self.onUnexpectedExit?(finished.terminationStatus) }
        }
        lock.withLock { stopping = false }
        try child.run()
        lock.withLock { process = child }
        try? String(child.processIdentifier).write(to: paths.serverPIDFile, atomically: true, encoding: .utf8)
    }

    /// Waits until the server answers on `url`, or throws with the reason it did not.
    public func waitUntilReady(at url: URL, timeout: TimeInterval = ServerProcess.startTimeout) async throws {
        let deadline = Date().addingTimeInterval(timeout)
        var request = URLRequest(url: url)
        request.timeoutInterval = 2
        while Date() < deadline {
            guard isRunning else {
                throw Failure(description: "The server stopped while starting.\n\n\(Self.lastLines(of: paths.serverLog))")
            }
            if let (_, response) = try? await URLSession.shared.data(for: request), response is HTTPURLResponse {
                return
            }
            try await Task.sleep(nanoseconds: 200_000_000)
        }
        throw Failure(description: "The server did not answer within \(Int(timeout)) seconds.\n\n\(Self.lastLines(of: paths.serverLog))")
    }

    /// Stops the server and any sync it has running. Safe to call twice, and blocks until done.
    public func stop() {
        let child: Process? = lock.withLock {
            stopping = true
            defer { process = nil }
            return process
        }
        guard let child, child.isRunning else { return }
        Self.stopTree(child.processIdentifier, wait: { child.isRunning })
        try? FileManager.default.removeItem(at: paths.serverPIDFile)
    }

    /// A server left behind by a launch that crashed: stop it, but only if the recorded
    /// process really is this app's server.
    private func stopLeftover() {
        guard let recorded = try? String(contentsOf: paths.serverPIDFile, encoding: .utf8),
              let pid = Int32(recorded.trimmed), pid > 1 else { return }
        if Self.command(of: pid)?.hasSuffix(BundledProgram.server.rawValue) == true {
            Self.stopTree(pid, wait: { kill(pid, 0) == 0 })
        }
        try? FileManager.default.removeItem(at: paths.serverPIDFile)
    }

    private static func stopTree(_ pid: Int32, wait isAlive: () -> Bool) {
        let children = childProcesses(of: pid)
        for target in children + [pid] { kill(target, SIGTERM) }
        let deadline = Date().addingTimeInterval(stopTimeout)
        while isAlive(), Date() < deadline { usleep(50_000) }
        if isAlive() {
            for target in children + [pid] { kill(target, SIGKILL) }
        }
    }

    /// Whether anything on this Mac accepts connections on `port`.
    static func isListening(on port: Int) -> Bool {
        guard let number = UInt16(exactly: port) else { return false }
        let descriptor = socket(AF_INET, SOCK_STREAM, 0)
        guard descriptor >= 0 else { return false }
        defer { close(descriptor) }
        var address = sockaddr_in()
        address.sin_family = sa_family_t(AF_INET)
        address.sin_port = number.bigEndian
        address.sin_addr.s_addr = inet_addr(ServerEnvironment.host)
        return withUnsafePointer(to: &address) { pointer in
            pointer.withMemoryRebound(to: sockaddr.self, capacity: 1) {
                connect(descriptor, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) == 0
            }
        }
    }

    static func childProcesses(of pid: Int32) -> [Int32] {
        output(of: "/usr/bin/pgrep", ["-P", String(pid)]).split(separator: "\n").compactMap { Int32($0) }
    }

    static func command(of pid: Int32) -> String? {
        let command = output(of: "/bin/ps", ["-p", String(pid), "-o", "comm="]).trimmed
        return command.isEmpty ? nil : command
    }

    private static func output(of tool: String, _ arguments: [String]) -> String {
        let task = Process()
        let pipe = Pipe()
        task.executableURL = URL(fileURLWithPath: tool)
        task.arguments = arguments
        task.standardOutput = pipe
        task.standardError = FileHandle.nullDevice
        guard (try? task.run()) != nil else { return "" }
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        task.waitUntilExit()
        return String(data: data, encoding: .utf8) ?? ""
    }

    /// Keeps the last run's log beside a new, empty one.
    private func freshLog() throws -> FileHandle {
        let manager = FileManager.default
        try? manager.removeItem(at: paths.previousServerLog)
        try? manager.moveItem(at: paths.serverLog, to: paths.previousServerLog)
        manager.createFile(atPath: paths.serverLog.path, contents: nil, attributes: [.posixPermissions: 0o600])
        return try FileHandle(forWritingTo: paths.serverLog)
    }

    /// The end of a log file, for showing why the server failed.
    public static func lastLines(of file: URL, count: Int = 12) -> String {
        guard let text = try? String(contentsOf: file, encoding: .utf8) else { return "" }
        return text.split(separator: "\n").suffix(count).joined(separator: "\n")
    }
}
