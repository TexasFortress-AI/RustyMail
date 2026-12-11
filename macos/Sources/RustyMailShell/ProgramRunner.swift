import Foundation

/// Runs one of the bundled command-line programs to the end and collects what it printed.
public enum ProgramRunner {
    public struct Result: Equatable, Sendable {
        public let status: Int32
        public let output: String
        public let errors: String
        public var succeeded: Bool { status == 0 }
    }

    public static func run(_ executable: URL, arguments: [String], environment: [String: String],
                           directory: URL) async throws -> Result {
        try await withCheckedThrowingContinuation { continuation in
            DispatchQueue.global(qos: .userInitiated).async {
                do {
                    continuation.resume(returning: try runAndWait(executable, arguments, environment, directory))
                } catch {
                    continuation.resume(throwing: error)
                }
            }
        }
    }

    private static func runAndWait(_ executable: URL, _ arguments: [String], _ environment: [String: String],
                                   _ directory: URL) throws -> Result {
        let task = Process()
        let output = Pipe()
        let errors = Pipe()
        task.executableURL = executable
        task.arguments = arguments
        task.environment = environment
        task.currentDirectoryURL = directory
        task.standardInput = FileHandle.nullDevice
        task.standardOutput = output
        task.standardError = errors
        try task.run()
        // Read both pipes while the program runs: a full pipe would stall it.
        var errorData = Data()
        let reader = DispatchQueue(label: "program-runner.errors")
        let done = DispatchGroup()
        reader.async(group: done) { errorData = errors.fileHandleForReading.readDataToEndOfFile() }
        let outputData = output.fileHandleForReading.readDataToEndOfFile()
        done.wait()
        task.waitUntilExit()
        return Result(status: task.terminationStatus,
                      output: String(data: outputData, encoding: .utf8) ?? "",
                      errors: String(data: errorData, encoding: .utf8) ?? "")
    }
}
