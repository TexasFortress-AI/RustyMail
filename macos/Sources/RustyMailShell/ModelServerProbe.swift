import Foundation

/// Looks for a local model server (Ollama) and lists the models it has.
public enum ModelServerProbe {
    public enum Status: Equatable, Sendable {
        /// No address is set, or it is not on this Mac.
        case notConfigured
        /// Nothing answered at the address.
        case notRunning
        /// The server answered with these models (possibly none).
        case running(models: [String])
    }

    public static let modelListPath = "api/tags"

    public static func check(_ settings: ShellSettings) async -> Status {
        guard let server = settings.localModelServer else { return .notConfigured }
        var request = URLRequest(url: server.appendingPathComponent(modelListPath))
        request.timeoutInterval = 2
        guard let (data, response) = try? await URLSession.shared.data(for: request),
              (response as? HTTPURLResponse)?.statusCode == 200 else { return .notRunning }
        return .running(models: modelNames(in: data))
    }

    static func modelNames(in data: Data) -> [String] {
        struct ModelList: Decodable {
            struct Model: Decodable { let name: String }
            let models: [Model]
        }
        return ((try? JSONDecoder().decode(ModelList.self, from: data))?.models.map(\.name) ?? []).sorted()
    }

    /// One line for the status bar and Settings.
    public static func summary(_ status: Status, settings: ShellSettings) -> String {
        switch status {
        case .notConfigured:
            return "No local model server set. Mail, search and Claude work without one."
        case .notRunning:
            return "No model server at \(settings.modelServerURL). Mail, search and Claude work without one."
        case .running(let models) where models.isEmpty:
            return "Model server found, but it has no models yet."
        case .running(let models):
            let chosen = [settings.chatModel, settings.triageModel].filter { !$0.isEmpty }
            if chosen.isEmpty { return "Model server found with \(models.count) models; none chosen yet (Settings → Models)." }
            let missing = chosen.filter { !models.contains($0) }
            return missing.isEmpty ? "Model server ready: \(chosen.joined(separator: ", "))."
                : "Model server found, but it does not have \(missing.joined(separator: ", "))."
        }
    }
}
