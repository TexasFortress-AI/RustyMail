#!/bin/bash
# Installs the app build-app.sh made into /Applications, replacing the copy there.
#
#   bash macos/scripts/install-app.sh
#
# The installed copy is made to match the build exactly. Copying a new build over an old
# one is not enough: the dashboard's files are named after their contents, so the old ones
# would stay behind and break the app's signature.
set -euo pipefail
cd "$(dirname "$0")/.."
APP_NAME="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleName' Resources/Info.plist)"
BUNDLE_ID="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' Resources/Info.plist)"
EXECUTABLE="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' Resources/Info.plist)"
BUILT="$PWD/build/$APP_NAME.app"
INSTALLED="${INSTALL_DIR:-/Applications}/$APP_NAME.app"

if [[ ! -d "$BUILT" ]]; then
    printf 'There is no build yet. Run: bash macos/scripts/build-app.sh\n' >&2
    exit 1
fi
codesign --verify --strict --deep "$BUILT"

# Quit the running copy so its server stops and its files can be replaced.
if pgrep -f "$INSTALLED/Contents/MacOS/$EXECUTABLE" >/dev/null; then
    osascript -e "tell application id \"$BUNDLE_ID\" to quit"
    for _ in $(seq 1 50); do
        pgrep -f "$INSTALLED/Contents/MacOS/" >/dev/null || break
        sleep 0.2
    done
fi

mkdir -p "$INSTALLED"
rsync -a --delete "$BUILT/" "$INSTALLED/"
codesign --verify --strict --deep "$INSTALLED"
# Finder and the Dock remember an app's icon by its path and date; a fresh date makes them look again.
touch "$INSTALLED"
open "$INSTALLED"
printf 'Installed and opened %s\n' "$INSTALLED"
