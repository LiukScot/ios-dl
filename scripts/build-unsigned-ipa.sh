#!/bin/bash
# Builds an unsigned arm64 IPA of ios-dl, ready to be signed by the sideloading service.
# Runs on macOS from the repository root, after `xcodegen generate`.
# Usage: scripts/build-unsigned-ipa.sh <output.ipa>
set -euo pipefail

OUTPUT="${1:?usage: build-unsigned-ipa.sh <output.ipa>}"
if [[ ! -d ios-dl.xcodeproj ]]; then
  echo "Error: ios-dl.xcodeproj not found. Run 'xcodegen generate' from the repository root first." >&2
  exit 1
fi

WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

# Signing stays on for simulator builds and tests; only the archive turns it off.
xcodebuild archive \
  -project ios-dl.xcodeproj -scheme ios-dl -configuration Release \
  -destination 'generic/platform=iOS' -archivePath "$WORK/ios-dl.xcarchive" \
  CODE_SIGNING_ALLOWED=NO CODE_SIGNING_REQUIRED=NO CODE_SIGN_IDENTITY=""

APP="$WORK/ios-dl.xcarchive/Products/Applications/ios-dl.app"
if [[ ! -d "$APP" ]]; then
  echo "Error: the archive has no ios-dl.app." >&2
  exit 1
fi
BINARY="$APP/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$APP/Info.plist")"
if [[ "$(lipo -info "$BINARY")" != *arm64* ]]; then
  echo "Error: $BINARY is not arm64." >&2
  exit 1
fi
if codesign -dv "$APP" >/dev/null 2>&1; then
  echo "Error: the app is signed; the IPA must be unsigned." >&2
  exit 1
fi

mkdir "$WORK/Payload"
cp -R "$APP" "$WORK/Payload/"
(cd "$WORK" && zip -qry ipa.zip Payload)
mv "$WORK/ipa.zip" "$OUTPUT"
shasum -a 256 "$OUTPUT"
