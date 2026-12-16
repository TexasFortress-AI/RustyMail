import SwiftUI
import RustyMailShell

/// RustyMail as one Mac app: this program starts the bundled server, shows its
/// dashboard in a window, and stops everything again when it quits.
@main
struct RustyMailApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var delegate
    @StateObject private var model = AppModel.shared

    var body: some Scene {
        Window(AppInfo.name(), id: WindowID.main) {
            MainView().environmentObject(model)
        }
        .windowStyle(.hiddenTitleBar)
        .defaultSize(width: 1280, height: 860)
        .commands { AppCommands(model: model) }

        Window("Suggested moves", id: WindowID.triage) {
            TriageView().environmentObject(model)
        }
        .defaultSize(width: 780, height: 640)
        .keyboardShortcut("t", modifiers: [.command, .shift])

        Settings {
            SettingsView().environmentObject(model)
        }
    }
}

enum WindowID {
    static let main = "main"
    static let triage = "triage"
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    /// The server keeps syncing mail and answering Claude with the window closed.
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }

    func applicationDidBecomeActive(_ notification: Notification) {
        Task { @MainActor in await AppModel.shared.refreshWhenActive() }
    }

    func applicationWillTerminate(_ notification: Notification) {
        MainActor.assumeIsolated { AppModel.shared.shutDown() }
    }
}

struct AppCommands: Commands {
    @ObservedObject var model: AppModel

    var body: some Commands {
        CommandGroup(after: .toolbar) {
            Button("Reload Dashboard") { model.reloadDashboard() }.keyboardShortcut("r")
        }
        CommandGroup(after: .appSettings) {
            Button("Restart Server") { Task { await model.restart() } }
            Button("Show Data Folder") { NSWorkspace.shared.open(model.paths.data) }
            Button("Show Server Log") { NSWorkspace.shared.open(model.paths.serverLog) }
        }
    }
}
