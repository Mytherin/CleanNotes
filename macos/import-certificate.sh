#!/bin/bash
# Puts the signing certificate in a keychain of its own, for make-app.sh:
#
#   MACOS_CERTIFICATE           the certificate and its private key, a .p12
#                               file in base64 (base64 -i cert.p12)
#   MACOS_CERTIFICATE_PASSWORD  the .p12's password
#
# It sets MACOS_SIGN_IDENTITY and MACOS_KEYCHAIN for the steps after it (in
# GitHub Actions), or prints them as export lines (elsewhere).
set -euo pipefail

: "${MACOS_CERTIFICATE:?the .p12 in base64}"
: "${MACOS_CERTIFICATE_PASSWORD?the password of the .p12}"

DIR="${RUNNER_TEMP:-$(mktemp -d)}"
KEYCHAIN="$DIR/cleannotes-signing.keychain-db"
KEYCHAIN_PASSWORD=$(openssl rand -hex 24)
P12=$(mktemp "$DIR/cert.XXXXXX")
trap 'rm -f "$P12"' EXIT

printf '%s' "$MACOS_CERTIFICATE" | base64 --decode > "$P12"
security delete-keychain "$KEYCHAIN" 2>/dev/null || true
security create-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
# Stays unlocked for the build (6 hours).
security set-keychain-settings -lut 21600 "$KEYCHAIN"
security unlock-keychain -p "$KEYCHAIN_PASSWORD" "$KEYCHAIN"
security import "$P12" -f pkcs12 -k "$KEYCHAIN" -P "$MACOS_CERTIFICATE_PASSWORD" -T /usr/bin/codesign >/dev/null
# codesign may use the key without asking.
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$KEYCHAIN_PASSWORD" "$KEYCHAIN" >/dev/null

# The identity by its SHA-1. A self-signed certificate isn't trusted, so
# it's listed without -v (valid only); codesign signs with it all the same.
# The first identity's line: `  1) <SHA-1> "<name>"`.
first_identity() {
    security find-identity -p codesigning "$KEYCHAIN" | grep -m1 -E '^ +1[)] '
}
IDENTITY=$(first_identity | awk '{ print $2 }')
if [[ -z "$IDENTITY" ]]; then
    echo "No code signing identity in MACOS_CERTIFICATE (does the .p12 have the private key?)" >&2
    exit 1
fi
echo "Signing identity: $(first_identity | cut -d'"' -f2)"

if [[ -n "${GITHUB_ENV:-}" ]]; then
    # On the (throwaway) runner, also in the search list, so the
    # certificate's chain (Developer ID's intermediate) is found.
    security list-keychains -d user -s "$KEYCHAIN" $(security list-keychains -d user | tr -d '"')
    echo "MACOS_SIGN_IDENTITY=$IDENTITY" >> "$GITHUB_ENV"
    echo "MACOS_KEYCHAIN=$KEYCHAIN" >> "$GITHUB_ENV"
else
    echo "export MACOS_SIGN_IDENTITY=$IDENTITY MACOS_KEYCHAIN=$KEYCHAIN"
fi
