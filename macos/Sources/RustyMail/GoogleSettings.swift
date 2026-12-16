import SwiftUI
import UniformTypeIdentifiers
import RustyMailShell

struct GoogleSettings: View {
    @EnvironmentObject private var model: AppModel
    @State private var notice = ""
    @State private var choosing = false

    var body: some View {
        Form {
            Section {
                Label(model.googleReady ? "Google sign-in is set up" : "One-time setup for this Mac",
                      systemImage: model.googleReady ? "checkmark.circle.fill" : "person.badge.key")
                if model.googleReady {
                    Text("Open Accounts and choose Add Account. Use your primary Google email address, including a work address on a custom domain.")
                } else {
                    Text("In Google Cloud, create a Desktop app client and download its JSON file. Use the same client for future updates.")
                    Link("Open Google Cloud clients", destination: URL(string: "https://console.cloud.google.com/auth/clients")!)
                }
                Button(model.googleReady ? "Reimport this client…" : "Import Desktop client JSON…") { choosing = true }
                    .disabled(model.phase == .starting)
                if !notice.isEmpty { Text(notice).foregroundStyle(.secondary) }
            } header: { Text("Gmail and Google Workspace") } footer: {
                Text("Import saves the registration in your login keychain and restarts the local server. Google sign-in opens in your browser. Local Mail never needs your Google password.")
            }
            Section("Keeping accounts connected") {
                Text("For personal Gmail and work accounts together, use an External audience. Google limits mail access in Testing to seven days. Workspace administrators can restrict mail apps.")
            }
        }
        .formStyle(.grouped)
        .fileImporter(isPresented: $choosing, allowedContentTypes: [.json]) { result in
            guard case .success(let url) = result else { return }
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            do {
                let registration = try GoogleRegistration.parse(Data(contentsOf: url))
                try model.importGoogle(registration)
                notice = "Registration saved."
                Task { await model.restart() }
            } catch GoogleRegistration.ImportError.differentClient {
                notice = "This client differs from the saved one. Keep the original to preserve account access."
            } catch {
                notice = "Couldn’t import this file. Choose the JSON for a Desktop app and check access to your login keychain."
            }
        }
    }
}
