import SwiftUI
import RustyMailShell

/// Settings for Microsoft sign-in. A copy of the app that came with a registration needs
/// nothing entered; the fields for someone's own registration stay out of the way.
struct MicrosoftSettings: View {
    @EnvironmentObject private var model: AppModel
    @AppStorage(ShellSettings.Key.microsoftClientID) private var clientID = ""
    @State private var showsOwnRegistration = false

    private var stored: ShellSettings { ShellSettings(defaults: .standard) }
    private var hasBuiltIn: Bool { !model.builtInMicrosoftClientID.isEmpty }
    private var usesOwn: Bool { !clientID.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }

    var body: some View {
        Form {
            Section {
                Text(introduction).fixedSize(horizontal: false, vertical: true)
                LabeledContent("Status") { Text(status).foregroundStyle(.secondary) }
                if hasBuiltIn {
                    Toggle("Use my own Microsoft registration", isOn: $showsOwnRegistration)
                        .disabled(usesOwn)
                }
            } header: {
                Text("Microsoft sign-in")
            } footer: {
                if hasBuiltIn, usesOwn { Text("Clear the client ID below to go back to the registration \(AppInfo.name()) came with.") }
            }
            if !hasBuiltIn || showsOwnRegistration { OwnMicrosoftRegistration(clientID: $clientID) }
            Section { RestartRow(changed: stored != model.settings || model.microsoftSecretChanged) }
        }
        .formStyle(.grouped)
        .onAppear { showsOwnRegistration = usesOwn }
    }

    private var introduction: String {
        let need = "Outlook.com, Hotmail and Microsoft 365 no longer accept a password for mail. They need Microsoft\u{2019}s own sign-in."
        if hasBuiltIn {
            return need + " \(AppInfo.name()) is registered with Microsoft for it, so there is nothing to set up: in the Accounts tab, enter the address, press the wand, and choose Sign in with Microsoft."
        }
        return need + " It works through an app registration you make once with Microsoft. It costs nothing, but Microsoft asks for a phone number and a card to check who you are."
    }

    private var status: String {
        let entered = MicrosoftSignIn.registration(ownClientID: clientID, ownSecret: "",
                                                   builtInClientID: model.builtInMicrosoftClientID)
        if model.microsoftSignInReady, stored == model.settings {
            return usesOwn ? "On, with your own registration." : "On. The server can sign in Microsoft accounts."
        }
        return entered.isSetUp ? "Changed. Restart the server to use it." : "Off until a client ID is entered."
    }
}

/// The steps and fields for a registration of the user's own.
private struct OwnMicrosoftRegistration: View {
    @EnvironmentObject private var model: AppModel
    @Binding var clientID: String
    @State private var secret = ""
    @State private var secretNote: String?
    @State private var copied = false

    private var redirectURI: String { MicrosoftSignIn.redirectURI(port: ShellSettings(defaults: .standard).port) }

    var body: some View {
        Section {
            VStack(alignment: .leading, spacing: 6) {
                HStack {
                    Text("Redirect URI")
                    Spacer()
                    Button(copied ? "Copied" : "Copy") { copied = copy(redirectURI) }
                }
                // Shown whole: it has to be entered exactly.
                Text(redirectURI).font(.caption.monospaced()).foregroundStyle(.secondary)
                    .textSelection(.enabled).fixedSize(horizontal: false, vertical: true)
            }
            Button("Open Microsoft Entra") { NSWorkspace.shared.open(MicrosoftSignIn.registrationPage) }
        } header: {
            Text("1. Register an app with Microsoft")
        } footer: {
            Text("In Entra ID \u{203A} App registrations, choose New registration with account type \u{201C}Any Entra ID Tenant + Personal Microsoft accounts\u{201D}. Under Authentication, add the redirect URI above for the \u{201C}Mobile and desktop applications\u{201D} platform, which needs no secret. A personal Microsoft account is let in only after a free Azure sign-up at azure.microsoft.com/free.")
        }
        Section {
            TextField("Application (client) ID", text: $clientID, prompt: Text("00000000-0000-0000-0000-000000000000"))
            HStack {
                SecureField("Client secret", text: $secret,
                            prompt: Text(model.hasMicrosoftSecret ? "Saved in your keychain" : "Only for a \u{201C}Web\u{201D} redirect URI"))
                Button("Save") { saveSecret(secret) }.disabled(secret.isEmpty)
                if model.hasMicrosoftSecret { Button("Remove") { saveSecret("") } }
            }
            if let secretNote { Text(secretNote).font(.callout).foregroundStyle(.secondary) }
        } header: {
            Text("2. Enter its client ID")
        } footer: {
            Text("A registration whose redirect URI is under \u{201C}Web\u{201D} also needs a client secret from Certificates & secrets; Microsoft refuses one for the desktop kind. A secret is kept in your login keychain and is never shown again.")
        }
    }

    private func saveSecret(_ value: String) {
        let saved = model.saveMicrosoftSecret(value)
        if !saved {
            secretNote = "The keychain would not store it."
        } else {
            secretNote = value.isEmpty ? "Removed from your keychain." : "Saved in your keychain."
            secret = ""
        }
    }

    private func copy(_ text: String) -> Bool {
        NSPasteboard.general.clearContents()
        return NSPasteboard.general.setString(text, forType: .string)
    }
}
