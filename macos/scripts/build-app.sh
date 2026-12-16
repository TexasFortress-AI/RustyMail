#!/bin/bash
# Builds RustyMail.app: the Rust programs, the dashboard and the Swift app in one
# signed bundle at macos/build/RustyMail.app.
#
#   bash macos/scripts/build-app.sh
#
# Needs cargo, npm and swift. Respects CARGO_TARGET_DIR. Signs with CODE_SIGN_IDENTITY, else the certificate used
# last time, else the Mac's one Apple Development (or Developer ID) certificate.
set -euo pipefail
cd "$(dirname "$0")/.."
MAC_DIR="$PWD"
REPO_DIR="$(cd .. && pwd)"
# The name people see and the program inside the bundle both come from Info.plist.
APP_NAME="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleName' Resources/Info.plist)"
EXECUTABLE="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' Resources/Info.plist)"
BUNDLE_ID="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' Resources/Info.plist)"
# The Rust programs the app runs. Keep in step with BundledProgram in AppPaths.swift.
PROGRAMS=(rustymail-server rustymail-sync rustymail-triage)
FRONTEND_DIR="$REPO_DIR/frontend/rustymail-app-main"

# Keep the selected certificate across builds. Never silently fall back to ad-hoc
# signing: the app's keychain items are tied to who signed it.
IDENTITY_FILE="$MAC_DIR/.local-signing-identity"
IDENTITY="${CODE_SIGN_IDENTITY:-}"
if [[ -z "$IDENTITY" && -f "$IDENTITY_FILE" ]]; then
    IDENTITY="$(cat "$IDENTITY_FILE")"
fi
VALID_IDENTITIES="$(security find-identity -v -p codesigning)"
if [[ -z "$IDENTITY" ]]; then
    CANDIDATES="$(printf '%s\n' "$VALID_IDENTITIES" | awk '/"Apple Development: / {print $2}')"
    if [[ -z "$CANDIDATES" ]]; then
        CANDIDATES="$(printf '%s\n' "$VALID_IDENTITIES" | awk '/"Developer ID Application: / {print $2}')"
    fi
    if [[ -n "$CANDIDATES" && "$(printf '%s\n' "$CANDIDATES" | wc -l | tr -d ' ')" == 1 ]]; then
        IDENTITY="$CANDIDATES"
    else
        cat >&2 <<'HELP'
A valid, unambiguous Apple code-signing identity is required.
In Xcode → Settings → Accounts, select your account/team → Manage Certificates,
then create an Apple Development certificate (or import your existing identity).
For multiple certificates, select one using its SHA-1 from:
  security find-identity -v -p codesigning
  CODE_SIGN_IDENTITY="CERTIFICATE_SHA1" bash macos/scripts/build-app.sh
The existing app has not been changed. Ad-hoc signing is intentionally disabled.
HELP
        exit 1
    fi
fi
# "-" asks for ad-hoc signing outright (release.sh --adhoc); anything else must resolve
# to exactly one valid certificate, by name or hash.
if [[ "$IDENTITY" != "-" ]]; then
    MATCHES="$(printf '%s\n' "$VALID_IDENTITIES" | awk -v wanted="$IDENTITY" '
        /[0-9]+\)/ {
            hash=$2; name=$0; sub(/^[^"]*"/, "", name); sub(/".*$/, "", name)
            if (hash == toupper(wanted) || name == wanted) print hash
        }')"
    if [[ -z "$MATCHES" || "$(printf '%s\n' "$MATCHES" | wc -l | tr -d ' ')" != 1 ]]; then
        printf 'Signing identity is missing, expired, or ambiguous: %s\n' "$IDENTITY" >&2
        printf 'Install a valid certificate and select it with CODE_SIGN_IDENTITY. Existing app unchanged.\n' >&2
        exit 1
    fi
    IDENTITY="$MATCHES"
fi

printf '== Rust programs ==\n'
CARGO_BINS=()
for program in "${PROGRAMS[@]}"; do CARGO_BINS+=(--bin "$program"); done
(cd "$REPO_DIR" && cargo build --release --locked "${CARGO_BINS[@]}")
# Where cargo left them: CARGO_TARGET_DIR when the caller builds somewhere of their own
# (so a server running out of target/release is not replaced under it), else target/.
# A relative CARGO_TARGET_DIR is relative to the repository, where cargo ran.
RUST_TARGET_DIR="${CARGO_TARGET_DIR:-$REPO_DIR/target}"
[[ "$RUST_TARGET_DIR" == /* ]] || RUST_TARGET_DIR="$REPO_DIR/$RUST_TARGET_DIR"

printf '== Dashboard ==\n'
# The dashboard calls the server it was loaded from (/api), so the ports its build
# configuration insists on are only names here; the app's real port is set at run time.
# Its heading carries the app's name instead of "RustyMail Dashboard", and it sends
# someone without Microsoft sign-in to the app's Settings, not to server settings.
MICROSOFT_SETUP_HINT="Microsoft sign-in is not set up yet. Open $APP_NAME > Settings > Microsoft, enter the client ID of your Microsoft app registration, then choose Apply and Restart."
(
    cd "$FRONTEND_DIR"
    export VITE_TOP_BAR_MAIL_ONLY=true # the top bar keeps to mail; the adapter, AI provider and model pickers move to the Models tab
    [[ -d node_modules ]] || npm ci
    export VITE_DASHBOARD_LAYOUT=workbench # A rail down the left (Process, Mail, Search, Waiting, Tasks; the server's screens behind Developer), a search box in the top bar, and the folder tree beside the mail list.
    VITE_API_URL=/api VITE_APP_TITLE="$APP_NAME" VITE_MICROSOFT_SETUP_HINT="$MICROSOFT_SETUP_HINT" REST_HOST=127.0.0.1 DASHBOARD_HOST=127.0.0.1 \
        REST_PORT="${REST_PORT:-9467}" DASHBOARD_PORT="${DASHBOARD_PORT:-9469}" npx vite build
)

printf '== Swift app ==\n'
export CLANG_MODULE_CACHE_PATH="$MAC_DIR/.build/clang-cache"
swift build -c release --disable-sandbox
BIN_DIR="$(swift build -c release --show-bin-path --disable-sandbox)"

printf '== Bundle ==\n'
APP="$MAC_DIR/build/$APP_NAME.app"
mkdir -p "$MAC_DIR/build"
STAGING="$(mktemp -d "$MAC_DIR/build/.signing.XXXXXX")"
trap 'rm -rf "$STAGING"' EXIT
STAGED_APP="$STAGING/$APP_NAME.app"
mkdir -p "$STAGED_APP/Contents/MacOS" "$STAGED_APP/Contents/Resources"
cp "$BIN_DIR/$EXECUTABLE" "$STAGED_APP/Contents/MacOS/$EXECUTABLE"
for program in "${PROGRAMS[@]}"; do
    cp "$RUST_TARGET_DIR/release/$program" "$STAGED_APP/Contents/MacOS/$program"
done
cp Resources/Info.plist "$STAGED_APP/Contents/Info.plist"
# The Microsoft app registration this copy signs in with, if it comes with one, so that
# nobody has to enter anything. A client ID is not a secret. It is named by
# MICROSOFT_CLIENT_ID or the file below; without either, each person enters their own
# in Settings. The key is MicrosoftSignIn.builtInClientIDKey in the Swift code.
MICROSOFT_CLIENT_ID_FILE="$MAC_DIR/microsoft-client-id"
MICROSOFT_CLIENT_ID="${MICROSOFT_CLIENT_ID:-}"
if [[ -z "$MICROSOFT_CLIENT_ID" && -f "$MICROSOFT_CLIENT_ID_FILE" ]]; then
    MICROSOFT_CLIENT_ID="$(tr -d '[:space:]' < "$MICROSOFT_CLIENT_ID_FILE")"
fi
if [[ -n "$MICROSOFT_CLIENT_ID" ]]; then
    /usr/libexec/PlistBuddy -c "Add :MicrosoftClientID string $MICROSOFT_CLIENT_ID" "$STAGED_APP/Contents/Info.plist"
fi
# The icon Info.plist names. It is drawn by scripts/make-icon.swift; run that to change it.
cp Resources/AppIcon.icns "$STAGED_APP/Contents/Resources/AppIcon.icns"
ditto "$FRONTEND_DIR/dist" "$STAGED_APP/Contents/Resources/dashboard"
# Every copy carries the licence it is distributed under.
cp "$REPO_DIR/LICENSE" "$STAGED_APP/Contents/Resources/LICENSE"

# Inside out: each bundled program first, then the app that contains them.
for program in "${PROGRAMS[@]}"; do
    codesign --force --sign "$IDENTITY" --identifier "$BUNDLE_ID.$program" "$STAGED_APP/Contents/MacOS/$program"
done
codesign --force --sign "$IDENTITY" "$STAGED_APP"
codesign --verify --strict --deep --verbose=2 "$STAGED_APP"

# Only replace the app after signing succeeds, keeping its established path.
rm -rf "$APP"
ditto "$STAGED_APP" "$APP"
if [[ "$IDENTITY" != "-" ]]; then
    printf '%s\n' "$IDENTITY" > "$IDENTITY_FILE"
fi
# Finder and the Dock remember an app's icon by its path and date; a fresh date makes them look again.
touch "$APP"
codesign -d -r- "$APP" 2>&1 | tail -1
du -sh "$APP" | awk '{print "Size: " $1}'
printf 'Built %s\n' "$APP"
