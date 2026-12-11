#!/bin/bash
# Builds Local Mail.app, zips it, and (only when told where) publishes it as a GitHub release.
#
#   bash macos/scripts/release.sh (--adhoc | CODE_SIGN_IDENTITY=SHA1 ...) [--publish owner/repo] [--replace]
#
#   --adhoc     Sign ad-hoc. macOS blocks the download until each user chooses
#               Open Anyway in Privacy & Security. Must be asked for explicitly.
#   --publish   Create release v<version> on this GitHub repository and upload the zip.
#               Without it nothing leaves this Mac: the zip is left in macos/build/dist.
#   --replace   Overwrite the asset of a release that already exists for this version.
#
# The version is CFBundleShortVersionString in Resources/Info.plist (0.1.0 -> v0.1.0).
# The app is built for this Mac's processor only, and is not notarized: an Apple
# Development certificate suits your own Macs, and anyone else has to allow the app by hand.
set -euo pipefail
cd "$(dirname "$0")/.."

ADHOC=0
REPLACE=0
PUBLISH_REPO=""
while [[ $# -gt 0 ]]; do
    case "$1" in
        --adhoc) ADHOC=1 ;;
        --replace) REPLACE=1 ;;
        --publish) PUBLISH_REPO="${2:-}"; shift ;;
        -h|--help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
        *) printf 'Unknown option: %s\n' "$1" >&2; exit 2 ;;
    esac
    shift
done

# Like build-app.sh, never fall back to ad-hoc signing silently; and unlike it, do not
# pick up a certificate automatically: say which one a published copy carries.
if [[ "$ADHOC" == 1 ]]; then
    export CODE_SIGN_IDENTITY="-"
elif [[ -z "${CODE_SIGN_IDENTITY:-}" ]]; then
    printf 'Choose how to sign: pass --adhoc, or set CODE_SIGN_IDENTITY.\n' >&2
    exit 2
fi
if [[ -n "$PUBLISH_REPO" && "$PUBLISH_REPO" != */* ]]; then
    printf -- '--publish needs a repository as owner/name.\n' >&2
    exit 2
fi

VERSION="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' Resources/Info.plist)"
TAG="v$VERSION"
ARCH="$(uname -m)"
APP_NAME="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleName' Resources/Info.plist)"
# No spaces in the download's name.
ASSET="${APP_NAME// /-}-$VERSION-$ARCH.zip"

if [[ -n "$PUBLISH_REPO" && "$REPLACE" == 0 ]] && gh release view "$TAG" -R "$PUBLISH_REPO" >/dev/null 2>&1; then
    printf 'Release %s already exists on %s.\n' "$TAG" "$PUBLISH_REPO" >&2
    printf 'Raise CFBundleShortVersionString in Resources/Info.plist, or pass --replace.\n' >&2
    exit 1
fi

bash scripts/build-app.sh

DIST="$PWD/build/dist"
mkdir -p "$DIST"
rm -f "$DIST/$ASSET"
# ditto keeps the signature and extended attributes intact, which zip does not.
ditto -c -k --keepParent "build/$APP_NAME.app" "$DIST/$ASSET"
CHECKSUM="$(shasum -a 256 "$DIST/$ASSET" | awk '{print $1}')"
printf 'Zipped %s (%s)\nSHA-256 %s\n' "$DIST/$ASSET" "$(du -h "$DIST/$ASSET" | awk '{print $1}')" "$CHECKSUM"

if [[ -z "$PUBLISH_REPO" ]]; then
    printf 'Nothing published. To publish: add --publish owner/repo\n'
    exit 0
fi

NOTES="$APP_NAME $VERSION for Mac ($ARCH), built on RustyMail.

Not notarized. After unzipping, open it once with right-click → Open, or allow it in
System Settings → Privacy & Security.

SHA-256: $CHECKSUM"
if gh release view "$TAG" -R "$PUBLISH_REPO" >/dev/null 2>&1; then
    gh release upload "$TAG" "$DIST/$ASSET" -R "$PUBLISH_REPO" --clobber
else
    gh release create "$TAG" "$DIST/$ASSET" -R "$PUBLISH_REPO" --title "$APP_NAME $VERSION" --notes "$NOTES"
fi
printf 'Published %s to %s\n' "$TAG" "$PUBLISH_REPO"
