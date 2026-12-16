import SwiftUI
import ServiceManagement
import RustyMailShell

/// Settings: the few things the app decides for itself. Mail accounts are set up in the dashboard.
struct SettingsView: View {
    @AppStorage("settingsPane") private var pane = "Claude"

    var body: some View {
        TabView(selection: $pane) {
            ClaudeSettings().tabItem { Label("Claude", systemImage: "sparkles") }.tag("Claude")
            GoogleSettings().tabItem { Label("Google", systemImage: "envelope.badge") }.tag("Google")
            MicrosoftSettings().tabItem { Label("Microsoft", systemImage: "person.badge.key") }.tag("Microsoft")
            ModelSettings().tabItem { Label("Models", systemImage: "cpu") }.tag("Models")
            GeneralSettings().tabItem { Label("General", systemImage: "gearshape") }.tag("General")
        }
        .frame(width: 560, height: 520)
    }
}

/// Changes that only take effect when the server starts again.
struct RestartRow: View {
    @EnvironmentObject private var model: AppModel
    let changed: Bool

    var body: some View {
        HStack {
            Text(changed ? "Restart the server to use these changes." : "The server is using these settings.")
                .font(.callout).foregroundStyle(.secondary)
            Spacer()
            Button("Apply and Restart") { Task { await model.restart() } }
                .disabled(!changed || model.phase == .starting)
        }
    }
}

private struct ClaudeSettings: View {
    @EnvironmentObject private var model: AppModel
    @State private var highLevel = false
    @State private var copied = false

    var body: some View {
        Form {
            Section {
                Text("Claude Code can read, search, sort and draft mail through this app. It connects to the server on this Mac, so it works while \(AppInfo.name()) is open.")
                    .fixedSize(horizontal: false, vertical: true)
                Picker("Tools", selection: $highLevel) {
                    Text("Detailed: Claude works on messages itself").tag(false)
                    Text("Assistant: Claude hands jobs to the local model").tag(true)
                }
                .onChange(of: highLevel) { copied = false }
                HStack {
                    Text(copied ? "Copied. Paste it into Terminal and run it once. It contains the access key, so treat it like a password."
                         : "Copies one command to run in Terminal.")
                        .font(.callout).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                    Spacer()
                    Button(copied ? "Copied" : "Copy Setup Command") { copied = model.copyClaudeCommand(highLevel: highLevel) }
                        .disabled(model.phase != .running)
                }
            } header: {
                Text("Use with Claude")
            } footer: {
                Text("With the Detailed tools, Claude can move, delete and send mail. With the Assistant tools, the local model it hands jobs to can only read, search and draft; moving, deleting and sending stay with you. What Claude reads is sent to Anthropic.")
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .formStyle(.grouped)
    }
}

private struct ModelSettings: View {
    @EnvironmentObject private var model: AppModel
    @AppStorage(ShellSettings.Key.modelBackend) private var backendName = ShellSettings.defaultModelBackend.rawValue
    @AppStorage(ShellSettings.Key.modelServerURL) private var serverURL = ShellSettings.defaultModelServerURL
    @AppStorage(ShellSettings.Key.chatModel) private var chatModel = ""
    @AppStorage(ShellSettings.Key.triageModel) private var triageModel = ""

    private var stored: ShellSettings { ShellSettings(defaults: .standard) }
    private var backend: ModelBackend { ModelBackend(rawValue: backendName) ?? ShellSettings.defaultModelBackend }
    private var available: [String] {
        if case .running(let models) = model.modelStatus { return models }
        return []
    }

    /// Each kind of server listens somewhere else, so an address that was only ever a
    /// default follows the kind; one that was typed is left alone.
    private func useDefaultAddress(for chosen: ModelBackend) {
        let defaults = ModelBackend.allCases.map(\.defaultServerURL)
        if serverURL.isEmpty || defaults.contains(serverURL) { serverURL = chosen.defaultServerURL }
    }

    var body: some View {
        Form {
            Section {
                Picker("Server kind", selection: $backendName) {
                    ForEach(ModelBackend.allCases, id: \.rawValue) { Text($0.displayName).tag($0.rawValue) }
                }
                .onChange(of: backendName) {
                    useDefaultAddress(for: backend)
                    Task { await model.refreshModelStatus() }
                }
                TextField("Model server", text: $serverURL, prompt: Text(backend.defaultServerURL))
                    .onSubmit { Task { await model.refreshModelStatus() } }
                LabeledContent("Status") {
                    HStack {
                        Text(ModelServerProbe.summary(model.modelStatus, settings: stored))
                            .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
                        Button("Check Again") { Task { await model.refreshModelStatus() } }
                    }
                }
                ModelPicker(title: "Assistant model", selection: $chatModel, available: available)
                ModelPicker(title: "Triage decision model", selection: $triageModel, available: available)
            } header: {
                Text("Local models (optional)")
            } footer: {
                Text("\(AppInfo.name()) only talks to models on this Mac, through Ollama or model_serve. Without one, mail, search and Claude still work; the dashboard's own assistant and triage's proposals do not. The assistant model also sorts mail unless a decision model is chosen.")
            }
            Section { RestartRow(changed: stored != model.settings) }
        }
        .formStyle(.grouped)
        .task { await model.refreshModelStatus() }
    }
}

/// A model chosen from what the server has, or kept as typed when the server is away.
private struct ModelPicker: View {
    let title: String
    @Binding var selection: String
    let available: [String]

    var body: some View {
        Picker(title, selection: $selection) {
            Text("None").tag("")
            ForEach(Array(Set(available + [selection]).subtracting([""])).sorted(), id: \.self) { name in
                Text(name).tag(name)
            }
        }
    }
}

private struct GeneralSettings: View {
    @EnvironmentObject private var model: AppModel
    @AppStorage(ShellSettings.Key.port) private var port = ShellSettings.defaultPort
    @AppStorage(ShellSettings.Key.syncIntervalSeconds) private var syncInterval = ShellSettings.defaultSyncIntervalSeconds
    @AppStorage(ShellSettings.Key.triageEveryHours) private var triageEveryHours = 0
    @State private var opensAtLogin = SMAppService.mainApp.status == .enabled
    @State private var loginError: String?

    private var stored: ShellSettings { ShellSettings(defaults: .standard) }

    var body: some View {
        Form {
            Section {
                Toggle("Open \(AppInfo.name()) at login", isOn: $opensAtLogin)
                    .onChange(of: opensAtLogin) { setOpensAtLogin(opensAtLogin) }
                if let loginError { Text(loginError).font(.callout).foregroundStyle(.red) }
            } footer: {
                Text("Mail syncs and Claude can connect only while \(AppInfo.name()) is open. Closing the window keeps it running; quitting stops it.")
            }
            Section("Server") {
                DownloadControls()
                TextField("Port", value: $port, format: .number.grouping(.never))
                if !ShellSettings.validPorts.contains(port) {
                    Text("Choose a port between \(String(ShellSettings.validPorts.lowerBound)) and \(String(ShellSettings.validPorts.upperBound)).")
                        .font(.callout).foregroundStyle(.red)
                }
                Picker("Check for new mail", selection: $syncInterval) {
                    Text("Every minute").tag(60)
                    Text("Every 5 minutes").tag(300)
                    Text("Every 15 minutes").tag(900)
                    Text("Every hour").tag(3600)
                }
                Picker("Propose triage", selection: $triageEveryHours) {
                    Text("Only when asked").tag(0)
                    Text("Every hour").tag(1)
                    Text("Every 6 hours").tag(6)
                    Text("Once a day").tag(24)
                }
                RestartRow(changed: stored != model.settings)
            }
            Section("Data") {
                LabeledContent("Accounts, mail cache and logs") {
                    Button("Show in Finder") { NSWorkspace.shared.open(model.paths.data) }
                }
                Text("Account passwords are encrypted with a key kept in your login keychain.")
                    .font(.callout).foregroundStyle(.secondary)
            }
        }
        .formStyle(.grouped)
    }

    private func setOpensAtLogin(_ wanted: Bool) {
        do {
            if wanted { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
            loginError = nil
        } catch {
            loginError = "macOS would not change this: \(error.localizedDescription)"
            opensAtLogin = SMAppService.mainApp.status == .enabled
        }
    }
}
