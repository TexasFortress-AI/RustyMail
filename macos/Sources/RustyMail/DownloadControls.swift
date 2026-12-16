import SwiftUI
import RustyMailShell

extension DownloadChange {
    var action: String { self == .resume ? "Resume Downloads" : "Pause Downloads" }
    var progress: String { self == .resume ? "Resuming downloads…" : "Pausing downloads…" }
    var status: String { self == .resume ? "Mail downloads paused" : "Mail downloads on" }

    func explanation(scheduledTriage: Bool) -> String {
        var text: String
        switch self {
        case .resume:
            text = "Local Mail will check all connected accounts now, then download and index mail on this Mac on schedule. Closing the window won’t stop downloads."
            if scheduledTriage { text += " Scheduled triage suggestions will resume too." }
            text += " You can pause again here."
        case .pause:
            text = "Downloads and scheduled triage will stop. You’ll stay signed in and keep the mail already on this Mac."
        }
        return text + "\n\nThe mail window will reload. Save any unfinished work first."
    }
}

struct DownloadControls: View {
    @EnvironmentObject private var model: AppModel

    var compact = false

    var body: some View {
        DownloadRow(settings: model.settings, change: model.downloadChange, compact: compact) { change in
            Task { await model.applyDownloadChange(change) }
        }
        .disabled(model.phase != .running || model.signingIn)
    }
}

/// The main window and General settings share the same action and confirmation.
struct DownloadRow: View {
    let settings: ShellSettings
    let change: DownloadChange?
    var compact = false
    let onConfirm: (DownloadChange) -> Void
    @State private var confirmation: DownloadChange?

    private var next: DownloadChange { DownloadChange(settings: settings) }

    var body: some View {
        HStack(spacing: 10) {
            if let change {
                ProgressView().controlSize(.small)
                Text(change.progress)
                Spacer()
            } else {
                if !compact {
                    Image(systemName: settings.downloadsPaused ? "pause.circle.fill" : "arrow.triangle.2.circlepath")
                        .foregroundStyle(settings.downloadsPaused ? Color.secondary : Color.accentColor)
                        .accessibilityHidden(true)
                    Text(next.status).fontWeight(.medium).fixedSize()
                    ViewThatFits(in: .horizontal) {
                        Text(detail).foregroundStyle(.secondary).fixedSize()
                        Color.clear.frame(width: 0, height: 0)
                    }
                    Spacer(minLength: 0)
                }
                if settings.downloadsPaused {
                    button.buttonStyle(.borderedProminent).tint(.accentColor)
                } else if compact {
                    button.labelStyle(.iconOnly).buttonStyle(.borderless)
                        .help("Pause downloads for all accounts…")
                } else {
                    button.buttonStyle(.bordered)
                }
            }
        }
        .alert(confirmation == .pause ? "Pause downloads for all accounts?" : "Resume downloads for all accounts?",
               isPresented: Binding(get: { confirmation != nil }, set: { if !$0 { confirmation = nil } }),
               presenting: confirmation) { requested in
            Button("Cancel", role: .cancel) {}
            Button(requested.action) { onConfirm(requested) }
        } message: { requested in
            Text(requested.explanation(scheduledTriage: settings.triageEveryHours > 0))
        }
    }

    private var button: some View {
        Button { confirmation = next } label: {
            Label(compact && settings.downloadsPaused ? "Resume" : next.action + "…", systemImage: settings.downloadsPaused ? "play.fill" : "pause.fill")
        }
        .fixedSize()
        .accessibilityLabel(next.action)
    }

    private var detail: String {
        if settings.downloadsPaused { return "Sign-in stays active. Resume to check all accounts." }
        switch settings.syncIntervalSeconds {
        case 60: return "Checks all accounts every minute."
        case 3600: return "Checks all accounts every hour."
        case let seconds where seconds % 60 == 0: return "Checks all accounts every \(seconds / 60) minutes."
        default: return "Checks all accounts every \(settings.syncIntervalSeconds) seconds."
        }
    }
}
