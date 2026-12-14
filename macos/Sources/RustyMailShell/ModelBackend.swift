import Foundation

/// The two kinds of local model server RustyMail works with (docs/LOCAL_MODELS.md).
/// They differ in where they list their models and in which settings the server reads.
public enum ModelBackend: String, CaseIterable, Sendable {
    /// Ollama on its own.
    case ollama
    /// model_serve, a local proxy in front of Ollama that owns every inference setting.
    case modelServe = "model_serve"

    public var displayName: String {
        switch self {
        case .ollama: return "Ollama"
        case .modelServe: return "model_serve"
        }
    }

    /// Where the server listens unless told otherwise.
    public var defaultServerURL: String {
        switch self {
        case .ollama: return "http://127.0.0.1:11434"
        case .modelServe: return "http://127.0.0.1:5846"
        }
    }

    /// The path that lists the server's models: Ollama's own list, or the
    /// OpenAI-compatible one model_serve answers.
    public var modelListPath: String {
        switch self {
        case .ollama: return "api/tags"
        case .modelServe: return "v1/models"
        }
    }

    /// The server's setting for this backend's address.
    public var baseURLVariable: String {
        switch self {
        case .ollama: return "OLLAMA_BASE_URL"
        case .modelServe: return "MODEL_SERVE_BASE_URL"
        }
    }

    /// The server's setting for the dashboard's model on this backend.
    public var modelVariable: String {
        switch self {
        case .ollama: return "OLLAMA_MODEL"
        case .modelServe: return "MODEL_SERVE_MODEL"
        }
    }

    /// The model names in this backend's model list, sorted; empty when it cannot be read.
    public func modelNames(in data: Data) -> [String] {
        switch self {
        case .ollama: return Self.sortedUnique(OllamaList.names(in: data))
        case .modelServe: return Self.sortedUnique(OpenAIList.names(in: data))
        }
    }

    private static func sortedUnique(_ names: [String]) -> [String] {
        Set(names.map(\.trimmed).filter { !$0.isEmpty }).sorted()
    }

    /// `GET /api/tags`: `{"models":[{"name":"…"}]}`.
    private struct OllamaList: Decodable {
        struct Model: Decodable { let name: String }
        let models: [Model]

        static func names(in data: Data) -> [String] {
            (try? JSONDecoder().decode(OllamaList.self, from: data))?.models.map(\.name) ?? []
        }
    }

    /// `GET /v1/models`: `{"data":[{"id":"…","meta":{"llamaswap":{"aliases":["…"]}}}]}`.
    /// A model answers to its id and to each alias, as in the server's own
    /// `provider/model_serve.rs`.
    private struct OpenAIList: Decodable {
        struct Model: Decodable {
            struct Meta: Decodable {
                struct LlamaSwap: Decodable { let aliases: [String]? }
                let llamaswap: LlamaSwap?
            }
            let id: String
            let meta: Meta?
        }
        let data: [Model]

        static func names(in data: Data) -> [String] {
            guard let list = try? JSONDecoder().decode(OpenAIList.self, from: data) else { return [] }
            return list.data.flatMap { [$0.id] + ($0.meta?.llamaswap?.aliases ?? []) }
        }
    }
}
