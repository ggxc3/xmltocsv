#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked -p xmltocsv
version=$(awk -F '"' '/^version = "/ { print $2; exit }' Cargo.toml)
test -n "$version"
mkdir -p target/dist
stage=$(mktemp -d "target/release/app.XXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/XmlToCsv.app"
contents="$app/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp target/release/xmltocsv "$contents/MacOS/"
cp crates/app/assets/icon.icns "$contents/Resources/"
cat > "$contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>XmlToCsv</string>
  <key>CFBundleDisplayName</key><string>XML → CSV</string>
  <key>CFBundleIdentifier</key><string>sk.ggxc3.xmltocsv</string>
  <key>CFBundleExecutable</key><string>xmltocsv</string>
  <key>CFBundleIconFile</key><string>icon.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
zip="target/dist/XmlToCsv_${version}_macos_$(uname -m).zip"
ditto -c -k --norsrc --keepParent "$app" "$zip"
unzip -tq "$zip"
if [[ -d target/release/XmlToCsv.app ]]; then
    mv target/release/XmlToCsv.app "$stage/previous.app"
fi
mv "$app" target/release/XmlToCsv.app
