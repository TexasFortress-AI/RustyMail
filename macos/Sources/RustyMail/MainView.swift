import SwiftUI
import RustyMailShell

/// The main window: the dashboard once the server is up, and a plain explanation until then.
struct MainView: View {
    @EnvironmentObject private var model: AppModel

    var body: some View {
        VStack(spacing: 0) {
            content.frame(maxWidth: .infinity, maxHeight: .infinity)
            Divider()
            StatusBar()
        }
        .frame(minWidth: 900, minHeight: 600)
        // Only our dashboard reserves space for the native window controls.
        .ignoresSafeArea(.container, edges: model.phase == .running && !model.signingIn ? .top : [])
        .task { await model.startOnce() }
        .alert("Downloads are on", isPresented: $model.showSyncWarning) {
            Button("OK") {}
        } message: {
            Text("Local Mail couldn’t confirm the first check. It will check again on schedule.")
        }
        .onOpenURL { link in model.open(link) }
    }

    @ViewBuilder private var content: some View {
        switch model.phase {
        case .starting:
            VStack(spacing: 12) {
                ProgressView()
                Text(model.downloadChange?.progress ?? "Starting \(AppInfo.name())…").foregroundStyle(.secondary)
            }
        case .running:
            DashboardWebView(url: model.dashboardURL, cookies: model.sessionCookies, load: model.dashboardLoad,
                             onSigningIn: { active in Task { @MainActor in model.signInChanged(active) } })
        case .failed(let reason):
            FailureView(reason: reason)
        }
    }
}

private struct FailureView: View {
    @EnvironmentObject private var model: AppModel
    let reason: String

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Label("\(AppInfo.name()) could not start", systemImage: "exclamationmark.triangle.fill")
                .font(.title2).symbolRenderingMode(.multicolor)
            ScrollView {
                Text(reason).font(.callout.monospaced()).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            .frame(maxHeight: 260)
            .padding(8)
            .background(.quaternary.opacity(0.5), in: RoundedRectangle(cornerRadius: 8))
            Text("If another program is using port \(String(model.settings.port)), choose a different one in Settings.")
                .font(.callout).foregroundStyle(.secondary)
            HStack {
                Button("Try Again") { Task { await model.restart() } }.keyboardShortcut(.defaultAction)
                SettingsLink { Text("Settings…") }
                Button("Show Server Log") { NSWorkspace.shared.open(model.paths.serverLog) }
            }
        }
        .padding(32)
        .frame(maxWidth: 720)
    }
}

/// Keep sign-in and startup separate from the normal mail controls.
private struct StatusBar: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.openWindow) private var openWindow
    @Environment(\.openSettings) private var openSettings
    @AppStorage("settingsPane") private var settingsPane = "Claude"

    var body: some View {
        HStack(spacing: 10) {
            if model.phase == .running && !model.signingIn {
                ActivityFooter()
                Spacer(minLength: 4)
                DownloadControls(compact: true)
            } else {
                Circle().fill(color).frame(width: 8, height: 8)
                Text(serverLine).lineLimit(1)
                Spacer()
            }
            if model.signingIn {
                Button("Back to Mail") { model.reloadDashboard() }
                    .help("Leave Microsoft's sign-in page without finishing")
            }
        }
        .font(.callout)
        .controlSize(.small)
        .padding(.horizontal, 12)
        .frame(height: 28)
        .onReceive(NotificationCenter.default.publisher(for: .reviewMoves)) { _ in
            openWindow(id: WindowID.triage)
        }
        .onReceive(NotificationCenter.default.publisher(for: .setupClaude)) { _ in
            settingsPane = "Claude"
            openSettings()
        }
        .background(.bar)
    }

    private var color: Color {
        switch model.phase {
        case .starting: return .yellow
        case .running: return .green
        case .failed: return .red
        }
    }

    private var serverLine: String {
        switch model.phase {
        case .starting: return "Starting…"
        case .failed: return "Server stopped"
        case .running where model.signingIn:
            return "Signing in with Microsoft. This page is Microsoft's, shown inside \(AppInfo.name())."
        case .running:
            return "Running on this Mac"
        }
    }
}
