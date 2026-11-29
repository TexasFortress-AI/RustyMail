#!/bin/bash
# Copy the RustyMail API key to the clipboard (for the dashboard's login box)
# without printing it. Looks where the server does: RUSTYMAIL_API_KEY in the
# environment, then in .env, then the macOS Keychain item
# RUSTYMAIL_API_KEY_KEYCHAIN_SERVICE (default apikey:RUSTYMAIL_API_KEY).
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
# A setting from .env, or empty when it is not there.
env_value() { { grep -E "^$1=" "$REPO/.env" 2>/dev/null || true; } | tail -1 | cut -d= -f2-; }

KEY="${RUSTYMAIL_API_KEY:-$(env_value RUSTYMAIL_API_KEY)}"
if [ -z "$KEY" ]; then
    SERVICE="${RUSTYMAIL_API_KEY_KEYCHAIN_SERVICE:-$(env_value RUSTYMAIL_API_KEY_KEYCHAIN_SERVICE)}"
    SERVICE="${SERVICE:-apikey:RUSTYMAIL_API_KEY}"
    KEY="$(security find-generic-password -a "$USER" -s "$SERVICE" -w 2>/dev/null || true)"
fi
if [ -z "$KEY" ]; then
    echo "No API key found: set RUSTYMAIL_API_KEY in .env, or store it in the Keychain (see README)." >&2
    exit 1
fi
printf '%s' "$KEY" | pbcopy
echo "RustyMail API key copied to the clipboard."
