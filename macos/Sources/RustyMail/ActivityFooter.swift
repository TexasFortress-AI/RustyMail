import SwiftUI
import RustyMailShell

struct ActivityFooter: View {
    @EnvironmentObject private var model: AppModel
    @Environment(\.scenePhase) private var phase
    @State private var started = Date()
    @State private var activity: MailActivity?
    @State private var showingDetails = false

    var body: some View {
        Group {
            if let activity {
                ActivityButton(activity: activity) { showingDetails.toggle() }
                    .popover(isPresented: $showingDetails, arrowEdge: .top) {
                        ActivityDetails(activity: activity, settings: model.settings,
                                        modelSummary: ModelServerProbe.summary(model.modelStatus, settings: model.settings))
                    }
            } else {
                Text(model.settings.downloadsPaused ? "Downloads paused" : "Loading inbox activity…")
                    .foregroundStyle(.secondary)
            }
        }
        .task(id: phase) {
            // One request at a time. Refresh immediately on return and stop with the window.
            while !Task.isCancelled {
                let rows = await model.readInboxActivity()
                guard !Task.isCancelled else { return }
                activity = MailActivity(rows, paused: model.settings.downloadsPaused,
                                        interval: model.settings.syncIntervalSeconds, waitingSince: started)
                try? await Task.sleep(for: .seconds(phase == .active ? 30 : 60))
            }
        }
    }
}

struct ActivityButton: View {
    let activity: MailActivity
    let action: () -> Void

    private var indicator: (name: String, color: Color) {
        switch activity.health {
        case .current: return ("checkmark.circle.fill", .green)
        case .syncing: return ("arrow.triangle.2.circlepath", .accentColor)
        case .failed, .late, .unavailable: return ("exclamationmark.triangle.fill", .orange)
        case .paused: return ("pause.circle.fill", .orange)
        case .empty: return ("tray", .secondary)
        case .waiting, .resuming: return ("clock", .secondary)
        }
    }

    var body: some View {
        Button(action: action) {
            HStack(spacing: 7) {
                Image(systemName: indicator.name).foregroundStyle(indicator.color)
                Text(activity.title).fontWeight(.medium).fixedSize()
                Text("·").foregroundStyle(.tertiary)
                Text(activity.detail).foregroundStyle(.secondary).lineLimit(1)
                Image(systemName: "chevron.up").font(.caption.bold()).foregroundStyle(.secondary)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .help("View inbox activity, check times and server details")
        .accessibilityLabel("Inbox activity. " + activity.title + ". " + activity.detail)
        .accessibilityHint("Show activity by account and check schedule")
    }
}

struct ActivityDetails: View {
    let activity: MailActivity
    let settings: ShellSettings
    let modelSummary: String

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                Label("Inbox activity", systemImage: "tray").font(.headline)
                Spacer()
                Text(settings.downloadsPaused ? "Paused" : "Every " + activity.cadence)
                    .foregroundStyle(.secondary)
            }
            if !activity.rows.isEmpty {
                HStack(spacing: 24) {
                    metric(activity.hour, "Last hour")
                    metric(activity.day, "Last 24 hours")
                }
                Divider()
                ScrollView {
                    VStack(alignment: .leading, spacing: 12) {
                        ForEach(activity.rows, id: \.account) { row in
                            HStack(alignment: .firstTextBaseline) {
                                VStack(alignment: .leading, spacing: 3) {
                                    Text(row.account).lineLimit(1).truncationMode(.middle).help(row.account)
                                    Text(activity.status(for: row)).font(.callout)
                                        .foregroundStyle(activity.needsAttention(row) ? Color.orange : .secondary)
                                }
                                Spacer()
                                Text("\(row.hour) last hour").monospacedDigit()
                            }
                        }
                    }
                }
                .frame(maxHeight: 190)
                .fixedSize(horizontal: false, vertical: true)
                Text("Counts include messages still in your inboxes on this Mac, based on when they arrived.")
                    .font(.callout).foregroundStyle(.secondary)
            } else {
                Text(activity.health == .paused ? "Resume downloads to check for mail." : activity.title)
            }
            switch activity.health {
            case .failed, .late:
                Text("Local Mail will try again automatically. If checks keep failing, check your connection and sign-in under Accounts.")
            case .unavailable:
                Text("Local Mail will retry the activity report automatically.")
            default: EmptyView()
            }
            Divider()
            Text("Running on this Mac · Port " + String(settings.port)).font(.callout)
            Text(modelSummary).foregroundStyle(.secondary).font(.callout)
        }
        .fixedSize(horizontal: false, vertical: true)
        .padding(18)
        .frame(width: 378, alignment: .leading)
    }

    private func metric(_ count: Int, _ label: String) -> some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(count.formatted()).font(.title.bold()).monospacedDigit()
            Text(label).foregroundStyle(.secondary).font(.callout)
        }.frame(maxWidth: .infinity, alignment: .leading)
    }
}
