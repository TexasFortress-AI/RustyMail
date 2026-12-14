# RustyMail for Mac

An optional Mac app around the RustyMail server: open it and the dashboard is there,
already signed in. No terminal, PM2 or `.env` file. Nothing outside `macos/` depends on it.

```bash
bash macos/scripts/build-app.sh
```

To install it into Applications (this quits the running copy, replaces it and opens
the new one):

```bash
bash macos/scripts/install-app.sh
```

## What it does

- Starts the bundled `rustymail-server` on this Mac (port 9467 unless changed in
  Settings) and stops it, and any sync it started, when the app quits. Closing the
  window keeps it running.
- Makes an API key and an encryption key on first launch and keeps them in the login
  keychain (service "RustyMail app"). Account passwords are encrypted with the second.
- Keeps everything it writes in `~/Library/Application Support/RustyMail`
  (`config/accounts.json`, `data/email_cache.db`, `logs/server.log`). A `.env` file put
  there is read by the server for any setting the app does not set itself.
- Settings → Claude copies the one command that connects Claude Code to the server.
- Triage (⇧⌘T) runs the bundled `rustymail-triage`: the report, Propose, and Apply Moves.
- Outlook.com, Hotmail and Microsoft 365 accounts no longer accept a password; they
  sign in on Microsoft's page, which opens inside the window when you add such an
  account. A build that comes with a Microsoft registration needs nothing set up;
  Settings → Microsoft is where someone enters their own instead.
- Settings → Models finds a local model server, Ollama or model_serve
  (`docs/LOCAL_MODELS.md`), and lets you choose models. Without one, mail, search and
  Claude still work.


## Microsoft accounts (Outlook.com, Hotmail, Microsoft 365)

Microsoft refuses a password for mail, so these accounts sign in on Microsoft's own page:
Accounts tab → Add Account, enter the address, press the wand, then **Sign in with
Microsoft**. Leave the password empty.

That runs through an app registration with Microsoft. A build can come with one, and then
there is nothing to set up, on any user account of the Mac:

- `scripts/build-app.sh` puts a client ID into the app when `MICROSOFT_CLIENT_ID` is set
  or the file `macos/microsoft-client-id` holds one. A client ID is not a secret.
- The registration must be of the desktop kind (below), which has no client secret. The
  app never ships a secret.
- Everyone using that build signs in through that one registration. Microsoft's
  permission page shows its name, marked unverified until its owner completes
  Microsoft's publisher verification, and a company's administrator may block an
  unverified app for work accounts. Mail and tokens stay on each person's Mac.

A build without a client ID, or a person who prefers their own registration (Settings →
Microsoft → **Use my own Microsoft registration**), makes one once:

1. Sign in at <https://entra.microsoft.com>. A personal Microsoft account on its own is
   turned away ("Selected user account does not exist in tenant 'Microsoft Services'"),
   because it has no directory to register an app in. Signing up for a free Azure
   account at <https://azure.microsoft.com/free> with the same Microsoft account gives
   it one; Microsoft asks for a phone number and a credit or debit card to check
   identity. A Microsoft 365 work account already has a directory.
2. **Entra ID › App registrations › New registration.** Give it a name. Under
   **Supported account types** choose **Any Entra ID Tenant + Personal Microsoft
   accounts**. Select **Register** and note the **Application (client) ID**.
3. **Manage › Authentication › Add Redirect URI › Mobile and desktop applications.**
   Enter the redirect URI that Settings → Microsoft shows
   (`http://localhost:9467/api/dashboard/oauth/callback/microsoft` on the default port)
   in the custom field and select **Configure**. Microsoft takes one address under one
   platform only ("Redirect URIs must have distinct values").
4. In RustyMail, Settings → Microsoft: enter the client ID, then **Apply and Restart**.

A registration whose redirect URI is under **Web** works too, but needs a client secret
(**Certificates & secrets › New client secret**, at most 24 months) pasted into the same
settings tab; it goes to the login keychain of that user account only.

If Microsoft's page refuses the permissions, add them to the registration under
**API permissions › Add a permission › Microsoft Graph › Delegated permissions**:
`IMAP.AccessAsUser.All`, `SMTP.Send` and `offline_access`.

Tried on 9 December 2026 with a personal Hotmail account and a desktop registration:
sign-in completed inside the app window with no secret, and Microsoft renewed the token
without one. "Allow public client flows" was left off in the registration. A token issued
while the redirect URI was still under Web could not be renewed after the move
("must include a 'client_secret'"); signing in once more replaced it. A Microsoft 365
work account has not been tried.

## Layout

| Path | What |
| --- | --- |
| `Sources/RustyMailShell` | Everything testable without a window: paths, settings, keys, the server's environment, starting and stopping it |
| `Sources/RustyMail` | The SwiftUI app: dashboard web view, Settings, Triage |
| `Tests/RustyMailShellTests` | `swift test` |
| `scripts/build-app.sh` | Rust programs + dashboard + Swift app → one signed bundle |
| `scripts/install-app.sh` | Replaces the copy in `/Applications` with the build and opens it |
| `scripts/release.sh` | Zips the bundle; publishes only with `--publish owner/repo` |
| `scripts/make-icon.swift` | Draws `Resources/AppIcon.icns` |

## Limits

- Built for the processor of the Mac that builds it, and not notarized.
- Mail syncs and Claude can connect only while the app is open.
