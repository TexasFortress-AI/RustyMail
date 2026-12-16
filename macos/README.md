# Local Mail (RustyMail for Mac)

Local Mail runs the RustyMail server and dashboard together on your Mac. Add your email accounts in the dashboard.

The Apple silicon preview requires macOS 14 or later. It is ad-hoc signed and has no Apple notarization. macOS may block it. Use a separate test Mac or macOS user account if you already use a differently signed build. The preview uses the same local data directory, and changing signatures can interrupt Keychain access. You supply your own provider registrations for Google and Microsoft.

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
- Connect → Set up Claude Code opens Settings → Claude, where you can copy the one command that connects Claude Code to the server.
- Process → Suggested moves (⇧⌘T) runs the bundled `rustymail-triage`: the report, Propose, and Apply Moves.
- Outlook.com, Hotmail and Microsoft 365 accounts no longer accept a password; they
  sign in on Microsoft's page, which opens inside the window when you add such an
  account. A build that comes with a Microsoft registration needs nothing set up;
  Settings → Microsoft is where someone enters their own instead.
- Settings → Models finds a local Ollama server and lets you choose models. Without one,
  mail, search and Claude still work.


## Microsoft accounts (Outlook.com, Hotmail, Microsoft 365)

Microsoft refuses a password for mail, so these accounts sign in on Microsoft's own page:
Open Accounts → Add Account and enter your email address. Local Mail looks up the
domain when you leave the field or pause typing. Choose **Sign in with Microsoft**
when it appears. Looking up settings alone does not save an account.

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
4. In Local Mail, Settings → Microsoft: enter the client ID, then **Apply and Restart**.

A registration whose redirect URI is under **Web** works too, but needs a client secret
(**Certificates & secrets › New client secret**, at most 24 months) pasted into the same
settings tab; it goes to the login keychain of that user account only.

If Microsoft's page refuses the permissions, add them to the registration under
**API permissions › Add a permission › Microsoft Graph › Delegated permissions**:
`IMAP.AccessAsUser.All`, `SMTP.Send` and `offline_access`.

## Layout

| Path | What |
| --- | --- |
| `Sources/RustyMailShell` | Everything testable without a window: paths, settings, keys, the server's environment, starting and stopping it |
| `Sources/RustyMail` | The SwiftUI app: dashboard web view, Settings, Suggested moves |
| `Tests/RustyMailShellTests` | `swift test` |
| `scripts/build-app.sh` | Rust programs + dashboard + Swift app → one signed bundle |
| `scripts/install-app.sh` | Replaces the copy in `/Applications` with the build and opens it |
| `scripts/release.sh` | Zips the bundle; publishes only with `--publish owner/repo` |
| `scripts/make-icon.swift` | Draws `Resources/AppIcon.icns` |

## Limits

- Built for the processor of the Mac that builds it, and not notarized.
- Mail syncs and Claude can connect only while the app is open.

## Ask about an email

In the Mac reader, open a message in Mail, Process or Search. Choose **Find a time**, **File a copy** (messages with attachments) or **Draft a task**. Add related mail by searching all synced accounts and choosing individual messages. Expand the numbered sources to review the excerpts. Each suggestion stays with that account, folder, message and action in the current dashboard session.

- Local mode uses the Ollama chat model chosen in Settings → Models. **Enter manually** also works without a model.
- Online mode is optional. Each request shows the text going to the Anthropic Messages API (Claude Sonnet 4.6) for approval. Usage can incur charges. The prompt includes the selected excerpts, up to 5,000 characters each, and the filename for filing. Calendar contents and attachment bytes stay out of the request. The server's existing local-only processing rule is unchanged.
- For scheduling, review the proposed shared window and duration in Mac local time. EventKit checks busy periods on calendars configured in Calendar. A hold is saved to the default calendar only after confirmation. It sends no invitations. The default calendar may be shared.
- For filing, edit the suggested name and subfolders. Choose a destination in Finder, including a synced folder provided by Google Drive, iCloud Drive or OneDrive. Confirm the final path. Existing files are never replaced. Search filed copies by path or text in the first 60 pages of text-based PDFs. Only paths are catalogued locally. Copies moved outside the app may need to be found in Finder. The filing tool handles common documents and images up to 20 MiB. Use Download for other formats.
- Todoist uses its own API, separate from Todo Tooling. Check the title, date and action before sending. The task includes a private Local Mail link to the original account, folder and UID on this Mac. Moving mail can break that link. Marking a task done completes it in Todoist.
- Enter API credentials only in the Mac confirmation dialog. They are kept in memory. Clear them below the action panel or quit the app. No cloud service is needed to search local mail.

Suggested verification with disposable test accounts and files

1. Open two messages with the same UID in different accounts and switch back after asking. Check the sources and ask again.
2. Include two related messages and a calendar conflict. Reject the hold first, then add and remove a test hold.
3. Save a text-based PDF, find a word inside it and reveal the result in Finder. Try saving it again without overwriting it.
4. Decline an online request, then test a Todoist task, its return link and completion with a test account.

## Gmail and Google Workspace

Create a Google Cloud **Desktop app** client for Local Mail, with an External
audience for accounts outside one organization. Declare openid, userinfo.email
and https://mail.google.com/ in Data Access. Add each tester under Audience
while testing. Download the Desktop app JSON once. In Add Account, enter a
Google address and select **Choose setup file…**. The native file picker
imports the client into the macOS login Keychain. The local service restarts
and restores the account form. Settings → Google also supports importing
the file. Keep the same Google project, desktop client, Mac signing identity
and Application Support folder across builds. Keep client files out of Git.
The [Google sign-in button](https://developers.google.com/identity/branding-guidelines)
uses Google's preapproved light pill artwork bundled with the dashboard.

In Accounts, enter the primary email address and choose **Sign in with Google**.
For domains behind a mail gateway, choose **Use Google Workspace for this address**.
Finish in the system browser and return to Local Mail. The app requests offline
access and full mail access for IMAP and SMTP. Workspace administrators can
restrict access. An External app in Testing receives seven-day mail grants.
Before relying on long-lived access, review the audience and publishing status
with the project owner. See [Google desktop OAuth](https://developers.google.com/identity/protocols/oauth2/native-app)
and [Gmail scopes](https://developers.google.com/workspace/gmail/imap/xoauth2-protocol).

### Moving the mail window

The Mac window controls, Local Mail title, search and account controls share one row.
Drag the Local Mail title to move the window. Double-click the title to zoom.
Browser windows and the separate reader keep their own headers.

### Inbox activity

The single-line bottom bar shows the rolling last hour and the age of the last completed Inbox check.
Click the count for the last 24 hours, a breakdown by active account, the check schedule,
and local server and model details. These counts use the provider’s arrival time for mail
still in cached inboxes. They include read messages and exclude mail with no delivery time.
Archiving or moving mail out of the inbox reduces the count. The footer checks only the local
cache, every 30 seconds while active and every minute in the background. A new optional
SQLite index speeds up delivery-time queries without changing the migration version.

A quiet check updates the completion time. A failed check or a check overdue by more than
two intervals is flagged even when another account is current. After reopening, allow one
interval for the next scheduled check.

Downloads start paused. Choose **Resume** in the bottom bar or in
**Settings → General**. Save unfinished work before confirming, since the mail
window reloads. Local Mail checks all connected accounts now and on the configured
schedule while running. The pause icon at the right end of the bar keeps sign-in
and cached mail. Both choices persist across launches. Cancel leaves things as they are.

### Inbox views

With an account connected, Local Mail opens **Mail** even when downloads are
paused. **Classic** lists the cached Inbox newest first. **Focus** uses local
sender, reply and subject rules to show People first, then Notifications and
Newsletters. Each section has its own pages. Choose the **…** menu on a message
to group all mail from that sender for this account, or choose **Automatic** to
undo the override. The dashboard remembers the view and account-specific sender
preferences (hashed keys) locally. Grouping does not move or mark messages.
**Process** still offers one-at-a-time and batch decisions.

### Reading and printing mail

In Mail and Process, use **Pop out** to keep a read-only copy of a message open while moving through the inbox. Each copy has its own **Keep on Top** checkbox. **Full screen** opens a separate reader that closes when you exit full screen. Both views use the displayed message without fetching remote images. Some images may appear as text labels.

Use **Print** or **⌘P** to open the Mac print dialog. The handoff includes the subject, sender, recipients, date and message text. It omits images, attachments and app controls. You can save a PDF or cancel in the dialog.
