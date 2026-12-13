import Foundation

/// What the Triage window can ask `rustymail-triage` to do.
public enum TriageAction: String, CaseIterable, Sendable {
    /// Show what is already proposed. Reads only the local database.
    case report
    /// Read new mail and propose a folder for each message. Moves nothing.
    case propose
    /// Move the proposed messages to their folders.
    case apply

    /// Arguments for the program; an empty `accounts` means the report covers every account.
    public func arguments(accounts: [String]) -> [String] {
        let chosen = accounts.flatMap { ["--account", $0] }
        switch self {
        case .report: return ["--report"] + chosen
        case .propose: return chosen
        case .apply: return ["--apply"] + chosen
        }
    }

    /// Proposing and applying work on named accounts; the report does not need any.
    public var needsAccounts: Bool { self != .report }
    /// Only proposing asks a model anything.
    public var needsModel: Bool { self == .propose }
}

public enum Triage {
    /// Runs one action and returns its report, or the reason it failed, as text to show.
    public static func run(_ action: TriageAction, accounts: [String], paths: AppPaths,
                           environment: [String: String]) async -> (succeeded: Bool, text: String) {
        do {
            let result = try await ProgramRunner.run(paths.program(.triage), arguments: action.arguments(accounts: accounts),
                                                     environment: environment, directory: paths.data)
            return (result.succeeded, text(for: result))
        } catch {
            return (false, "Could not run triage: \(error.localizedDescription)")
        }
    }

    /// The report when it worked; otherwise the report so far and the last things the program logged.
    static func text(for result: ProgramRunner.Result) -> String {
        if result.succeeded {
            return result.output.trimmed.isEmpty ? "Done. Nothing to report." : result.output
        }
        let reason = result.errors.split(separator: "\n").suffix(8).joined(separator: "\n")
        return [result.output.trimmed, "Triage stopped (exit \(result.status)).", reason]
            .filter { !$0.isEmpty }.joined(separator: "\n\n")
    }
}
