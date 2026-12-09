import SwiftUI
import RustyMailShell

/// Triage without a terminal: see what is proposed, propose more, and move it when ready.
struct TriageView: View {
    @EnvironmentObject private var model: AppModel
    /// Empty means every account.
    @State private var account = ""
    @State private var report = ""
    @State private var failed = false
    @State private var running: TriageAction?
    @State private var confirmingApply = false

    private var chosen: [String] { account.isEmpty ? model.accounts : [account] }
    private var ready: Bool { model.phase == .running && running == nil }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            controls.padding(12)
            Divider()
            ScrollView {
                Text(report.isEmpty ? placeholder : report)
                    .font(.callout.monospaced())
                    .foregroundStyle(failed ? Color.red : (report.isEmpty ? Color.secondary : Color.primary))
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(12)
            }
            Divider()
            Text(note).font(.callout).foregroundStyle(.secondary).padding(.horizontal, 12).padding(.vertical, 8)
        }
        .frame(minWidth: 620, minHeight: 420)
        .task {
            await model.refreshAccounts()
            await run(.report)
        }
        .confirmationDialog("Move the proposed messages to their folders?", isPresented: $confirmingApply) {
            Button("Move Messages") { Task { await run(.apply) } }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This moves mail on the server for \(account.isEmpty ? "every account" : account). Each move is checked, and messages can be moved back by hand.")
        }
    }

    private var controls: some View {
        HStack(spacing: 10) {
            Picker("Account", selection: $account) {
                Text("All accounts").tag("")
                ForEach(model.accounts, id: \.self) { Text($0).tag($0) }
            }
            .frame(maxWidth: 300)
            Spacer()
            if running != nil { ProgressView().controlSize(.small) }
            Button("Refresh Report") { Task { await run(.report) } }.disabled(!ready)
            Button("Propose") { Task { await run(.propose) } }
                .disabled(!ready || !model.canClassify || chosen.isEmpty)
            Button("Apply Moves…") { confirmingApply = true }.disabled(!ready || chosen.isEmpty)
        }
    }

    private var placeholder: String {
        running == nil ? "No report yet." : "Working…"
    }

    private var note: String {
        if model.accounts.isEmpty { return "Add a mail account in the dashboard's Accounts tab first." }
        if !model.canClassify { return "Proposing needs a local model: choose one in Settings → Models. The report and Apply work without one." }
        return "Propose reads new mail and suggests a folder for each message; nothing moves until Apply Moves."
    }

    private func run(_ action: TriageAction) async {
        guard ready else { return }
        running = action
        let result = await model.runTriage(action, accounts: action == .report && account.isEmpty ? [] : chosen)
        report = result.text
        failed = !result.succeeded
        running = nil
        // Applying changes what is still proposed, so show the new state under its result.
        if action == .apply, result.succeeded {
            let after = await model.runTriage(.report, accounts: account.isEmpty ? [] : chosen)
            report += "\n\n" + after.text
        }
    }
}
