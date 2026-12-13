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
- Settings → Models finds a local model server, Ollama or model_serve
  (`docs/LOCAL_MODELS.md`), and lets you choose models. Without one, mail, search and
  Claude still work.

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
