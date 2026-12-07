#!/bin/bash
# Makes CleanNotes.app (for Apple silicon and Intel Macs) and a disk image
# with it, in dist/. Run on a Mac with rustup:
#
#   macos/make-app.sh
#
# Signing (see "Signing the Mac app" in README.md):
#
#   MACOS_SIGN_IDENTITY  the certificate to sign with (its SHA-1 or name),
#                        e.g. a "Developer ID Application" one; without it
#                        the app is signed ad hoc
#   MACOS_KEYCHAIN       the keychain it's in (import-certificate.sh
#                        sets both)
#   APPLE_API_KEY, APPLE_API_KEY_ID, APPLE_API_ISSUER
#                        an App Store Connect API key (the .p8 file's text,
#                        its ID, the issuer ID): the disk image is then
#                        notarized by Apple and the ticket stapled to it
#
# Signed ad hoc, the app isn't notarized: the first time, macOS asks to
# allow it in System Settings → Privacy & Security.
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$PWD"
DIST="$ROOT/dist"
APP="$DIST/CleanNotes.app"
VERSION=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
# A release build (a tag pushed to GitHub) is numbered by its tag.
if [[ "${GITHUB_REF_TYPE:-}" == tag ]]; then VERSION="${GITHUB_REF_NAME#v}"; fi

export MACOSX_DEPLOYMENT_TARGET=11.0
TARGETS=(aarch64-apple-darwin x86_64-apple-darwin)
rustup target add "${TARGETS[@]}" >/dev/null
for target in "${TARGETS[@]}"; do
    cargo build --release --bin CleanNotes --target "$target"
done

rm -rf "$APP" "$DIST/CleanNotes.dmg"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
lipo -create \
    "target/${TARGETS[0]}/release/CleanNotes" \
    "target/${TARGETS[1]}/release/CleanNotes" \
    -output "$APP/Contents/MacOS/CleanNotes"

# The icon, from the iPhone app's (the same drawing).
ICONSET="$DIST/CleanNotes.iconset"
rm -rf "$ICONSET"
mkdir -p "$ICONSET"
SRC=ios/CleanNotes/Assets.xcassets/AppIcon.appiconset/AppIcon.png
for size in 16 32 128 256 512; do
    sips -z $size $size "$SRC" --out "$ICONSET/icon_${size}x${size}.png" >/dev/null
    sips -z $((size * 2)) $((size * 2)) "$SRC" --out "$ICONSET/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/CleanNotes.icns"
rm -rf "$ICONSET"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>CleanNotes</string>
    <key>CFBundleDisplayName</key><string>CleanNotes</string>
    <key>CFBundleIdentifier</key><string>com.cleannotes.CleanNotes.mac</string>
    <key>CFBundleExecutable</key><string>CleanNotes</string>
    <key>CFBundleIconFile</key><string>CleanNotes</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$VERSION</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
</dict>
</plist>
PLIST

IDENTITY="${MACOS_SIGN_IDENTITY:--}"
SIGN=(codesign --force --sign "$IDENTITY")
KEY=""
SEARCH_LIST=()
cleanup() {
    if [[ -n "$KEY" ]]; then rm -rf "$(dirname "$KEY")"; fi
    if [[ ${#SEARCH_LIST[@]} -gt 0 ]]; then security list-keychains -d user -s "${SEARCH_LIST[@]}"; fi
}
trap cleanup EXIT
if [[ -n "${MACOS_KEYCHAIN:-}" ]]; then
    SIGN+=(--keychain "$MACOS_KEYCHAIN")
    # codesign finds identities only in keychains on the search list: add
    # this one for the build (import-certificate.sh already does on
    # GitHub's runner), and put the list back after.
    if ! security list-keychains -d user | grep -qF "$MACOS_KEYCHAIN"; then
        while read -r k; do
            SEARCH_LIST+=("$(eval echo "$k")")
        done < <(security list-keychains -d user)
        security list-keychains -d user -s "$MACOS_KEYCHAIN" "${SEARCH_LIST[@]}"
    fi
fi
NOTARIZE=false
if [[ -n "${APPLE_API_KEY:-}" && -n "${APPLE_API_KEY_ID:-}" && -n "${APPLE_API_ISSUER:-}" ]]; then
    if [[ "$IDENTITY" == "-" ]]; then
        echo "Notarizing needs a Developer ID certificate (MACOS_SIGN_IDENTITY)" >&2
        exit 1
    fi
    NOTARIZE=true
fi
if [[ "$IDENTITY" != "-" ]]; then
    # A secure timestamp; notarization also needs the hardened runtime
    # (the app needs none of its exceptions: no JIT, no plug-ins).
    SIGN+=(--timestamp)
fi
if $NOTARIZE; then
    "${SIGN[@]}" --options runtime "$APP"
else
    "${SIGN[@]}" "$APP"
fi
codesign --verify --strict --verbose=1 "$APP"
codesign --display --requirements - "$APP" 2>/dev/null | sed -n 's/^designated => /Designated requirement: /p'

# The disk image: the app, and Applications to drag it to.
STAGE="$DIST/dmg"
rm -rf "$STAGE"
mkdir -p "$STAGE"
cp -R "$APP" "$STAGE/"
ln -s /Applications "$STAGE/Applications"
hdiutil create -volname CleanNotes -srcfolder "$STAGE" -ov -format UDZO "$DIST/CleanNotes.dmg" >/dev/null
rm -rf "$STAGE"
if [[ "$IDENTITY" != "-" ]]; then
    "${SIGN[@]}" "$DIST/CleanNotes.dmg"
fi

if $NOTARIZE; then
    KEY="$(mktemp -d -t notary)/AuthKey_$APPLE_API_KEY_ID.p8"
    printf '%s\n' "$APPLE_API_KEY" > "$KEY"
    AUTH=(--key "$KEY" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER")
    echo "Notarizing (this takes a few minutes)…"
    RESULT=$(xcrun notarytool submit "$DIST/CleanNotes.dmg" "${AUTH[@]}" --wait --output-format json)
    echo "$RESULT"
    STATUS=$(plutil -extract status raw -o - - <<< "$RESULT")
    if [[ "$STATUS" != "Accepted" ]]; then
        ID=$(plutil -extract id raw -o - - <<< "$RESULT" || true)
        [[ -n "$ID" ]] && xcrun notarytool log "$ID" "${AUTH[@]}" || true
        echo "Notarization: $STATUS" >&2
        exit 1
    fi
    # The ticket goes in the disk image, so Gatekeeper needn't ask Apple.
    xcrun stapler staple "$DIST/CleanNotes.dmg"
    spctl --assess --type open --context context:primary-signature --verbose "$DIST/CleanNotes.dmg"
fi
echo "Made $APP and $DIST/CleanNotes.dmg"
