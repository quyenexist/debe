#!/bin/sh
# Sign the app bundle, and notarize it when the Apple credentials are in the environment.
#
#   sh sign.sh <DeBe.app>
#
# The variables are listed in the header of `.github/workflows/release.yml`. Without
# MACOS_CERTIFICATE_P12 the bundle gets an ad-hoc signature: enough to launch a local build (arm64
# refuses unsigned code), not enough for Gatekeeper on another Mac.
set -eu

if [ "$#" -ne 1 ] || [ ! -d "$1" ]; then
    echo "usage: sh sign.sh <DeBe.app>" >&2
    exit 2
fi

app="$1"
entitlements="$(dirname "$0")/entitlements.plist"

if [ -z "${MACOS_CERTIFICATE_P12:-}" ]; then
    echo "::warning::No Developer ID certificate: the macOS bundle is ad-hoc signed and not notarized."
    codesign --force --options runtime --entitlements "$entitlements" --sign - "$app"
    codesign --verify --deep --strict --verbose=2 "$app"
    exit 0
fi

# A certificate without the rest would ship a signed bundle that Gatekeeper still blocks.
: "${MACOS_CERTIFICATE_PASSWORD:?}" "${APPLE_API_KEY_P8:?}" "${APPLE_API_KEY_ID:?}" "${APPLE_API_ISSUER_ID:?}"

umask 077
work="$(mktemp -d "${TMPDIR:-/tmp}/debe-sign.XXXXXX")"
keychain="$work/sign.keychain-db"
# Unquoted on purpose below: one path per word (`security` prints them quoted, one per line).
keychains="$(security list-keychains -d user | tr -d '"')"
# shellcheck disable=SC2086
trap 'security list-keychains -d user -s $keychains; security delete-keychain "$keychain" 2>/dev/null || true; rm -rf "$work"' EXIT

printf '%s' "$MACOS_CERTIFICATE_P12" | base64 -D > "$work/certificate.p12"
printf '%s' "$APPLE_API_KEY_P8" | base64 -D > "$work/key.p8"

# A keychain of its own, so the signing key never enters the login keychain.
keychain_password="$(uuidgen)"
security create-keychain -p "$keychain_password" "$keychain"
security set-keychain-settings -lut 3600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
# codesign only builds the certificate chain from keychains in the search list; the trap restores it.
# shellcheck disable=SC2086
security list-keychains -d user -s "$keychain" $keychains
security import "$work/certificate.p12" -k "$keychain" -P "$MACOS_CERTIFICATE_PASSWORD" \
    -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple: -s -k "$keychain_password" "$keychain" >/dev/null

identity="$(security find-identity -v -p codesigning "$keychain" \
    | awk '/Developer ID Application/ { print $2; exit }')"
if [ -z "$identity" ]; then
    echo "::error::the certificate is not a valid Developer ID Application identity" >&2
    exit 1
fi

codesign --force --options runtime --timestamp --entitlements "$entitlements" \
    --keychain "$keychain" --sign "$identity" "$app"
codesign --verify --deep --strict --verbose=2 "$app"

# `submit --wait` exits 0 even when Apple rejects the upload; `stapler` then fails, because a
# rejected bundle has no ticket. The log printed here says why.
ditto -c -k --keepParent "$app" "$work/app.zip"
xcrun notarytool submit "$work/app.zip" --wait \
    --key "$work/key.p8" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER_ID" \
    | tee "$work/notary.txt"
if ! grep -q 'status: Accepted' "$work/notary.txt"; then
    id="$(awk '/^ *id:/ { print $2; exit }' "$work/notary.txt")"
    xcrun notarytool log "$id" \
        --key "$work/key.p8" --key-id "$APPLE_API_KEY_ID" --issuer "$APPLE_API_ISSUER_ID" || true
    echo "::error::Apple did not accept the bundle for notarization" >&2
    exit 1
fi
xcrun stapler staple "$app"
spctl --assess --type execute --verbose=2 "$app"
