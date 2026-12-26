#!/bin/bash
set -euo pipefail

cd "$(dirname "$0")/.."
version=$(awk -F '"' '/^version = / {print $2; exit}' native/Cargo.toml)
architecture=$(uname -m)
export MACOSX_DEPLOYMENT_TARGET=13.0
cargo build --release --locked --manifest-path native/Cargo.toml
dest="$PWD/native/target/release"
stage=$(mktemp -d "$dest/package.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/Conversation Reclaim Rust.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$dest/reclaim" "$app/Contents/MacOS/reclaim"
cp src-tauri/icons/icon.icns "$app/Contents/Resources/Reclaim.icns"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>com.aberrios.conversation-reclaim.native</string>
  <key>CFBundleExecutable</key><string>reclaim</string>
  <key>CFBundleName</key><string>Conversation Reclaim Rust</string>
  <key>CFBundleDisplayName</key><string>Conversation Reclaim Rust</string>
  <key>CFBundleIconFile</key><string>Reclaim.icns</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>${version%%-*}</string>
  <key>CFBundleVersion</key><string>${version%%-*}</string>
  <key>CFBundleDevelopmentRegion</key><string>es</string>
  <key>CFBundleLocalizations</key><array><string>es</string><string>en</string></array>
  <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>NSAppleEventsUsageDescription</key><string>Para enviar a la Papelera los archivos seleccionados en Finder.</string>
  <key>NSDocumentsFolderUsageDescription</key><string>Para analizar los archivos de trabajo y entregas de Codex.</string>
  <key>NSDesktopFolderUsageDescription</key><string>Para buscar copias de archivos generados.</string>
  <key>NSDownloadsFolderUsageDescription</key><string>Para comparar archivos descargados con las entregas de Codex.</string>
</dict>
</plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict --deep "$app"
ln -s /Applications "$stage/Applications"
dmg="$dest/Conversation-Reclaim-Rust-$version-$architecture.dmg"
hdiutil create -quiet -ov -volname "Conversation Reclaim Rust" -srcfolder "$stage" -format UDZO -fs HFS+ "$dmg"
hdiutil verify -quiet "$dmg"
ls -lh "$dmg" "$app/Contents/MacOS/reclaim"
