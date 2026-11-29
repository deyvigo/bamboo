#!/usr/bin/env bash
# Builds Bamboo.app (H12.3): the release binary, its Info.plist and its icon, signed.
#
#   scripts/bundle.sh            builds target/Bamboo.app
#   scripts/bundle.sh --install  also copies it to /Applications
#
# Without BAMBOO_SIGN_IDENTITY the app is signed ad hoc: it runs on this Mac, and on
# another one only after allowing it in System Settings › Privacy & Security. With a
# Developer ID in BAMBOO_SIGN_IDENTITY it is signed with it and the hardened runtime.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
install=false
for argument in "$@"; do
    case "$argument" in
        --install) install=true ;;
        *) echo "usage: $0 [--install]" >&2; exit 2 ;;
    esac
done

version="$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' "$root/Cargo.toml")"
[ -n "$version" ] || { echo "no version in Cargo.toml" >&2; exit 1; }

cargo build --release -p bamboo-app --manifest-path "$root/Cargo.toml"

app="$root/target/Bamboo.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$root/target/release/bamboo" "$app/Contents/MacOS/bamboo"
cp "$root/icon/Bamboo.icns" "$app/Contents/Resources/Bamboo.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>Bamboo</string>
    <key>CFBundleExecutable</key>
    <string>bamboo</string>
    <key>CFBundleIconFile</key>
    <string>Bamboo</string>
    <key>CFBundleIdentifier</key>
    <string>dev.bamboo.Bamboo</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Bamboo</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.developer-tools</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist" >/dev/null

identity="${BAMBOO_SIGN_IDENTITY:--}"
if [ "$identity" = "-" ]; then
    codesign --force --sign - "$app"
else
    codesign --force --sign "$identity" --options runtime --timestamp "$app"
fi
codesign --verify --strict "$app"
echo "built $app ($version, signed with ${identity/#-/ad hoc})"

if $install; then
    if pgrep -xq bamboo; then
        echo "note: Bamboo is running; quit it (cmd+q) to start the installed one" >&2
    fi
    rm -rf /Applications/Bamboo.app
    ditto "$app" /Applications/Bamboo.app
    echo "installed /Applications/Bamboo.app"
fi
