#!/bin/bash
# Build dist/RustLab-<version>-macos-arm64.zip for Macs with Apple silicon.
set -euo pipefail
cd "$(dirname "$0")/.."

target=aarch64-apple-darwin
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=RustLab-$version-macos-arm64
out=dist/$name
app=$out/RustLab.app/Contents

export MACOSX_DEPLOYMENT_TARGET=11.0
# Keep the builder's folder names out of the programs.
export RUSTFLAGS="--remap-path-prefix=$PWD=rustlab --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$HOME=home"
cargo build --release --locked --target $target -p rustlab -p rustlab-gui

rm -rf "$out" "$out.zip"
mkdir -p "$app/MacOS" "$app/Resources"
cp target/$target/release/rustlab-gui "$app/MacOS/RustLab"
cp target/$target/release/rustlab LICENSE "$out/"
cp -R examples "$out/examples"
python3 scripts/notices.py $target "$out/THIRD-PARTY-LICENSES.txt"

icons=$(mktemp -d)/icon.iconset
mkdir "$icons"
for s in 16 32 128 256 512; do
    sips -z $s $s crates/gui/assets/icon.png --out "$icons/icon_${s}x$s.png" > /dev/null
    sips -z $((s * 2)) $((s * 2)) crates/gui/assets/icon.png --out "$icons/icon_${s}x$s@2x.png" > /dev/null
done
iconutil -c icns "$icons" -o "$app/Resources/icon.icns"

cat > "$app/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>RustLab</string>
    <key>CFBundleDisplayName</key><string>RustLab</string>
    <key>CFBundleIdentifier</key><string>io.github.mdemirci10.rustlab</string>
    <key>CFBundleExecutable</key><string>RustLab</string>
    <key>CFBundleIconFile</key><string>icon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>$MACOSX_DEPLOYMENT_TARGET</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.education</string>
    <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
PLIST

# An ad-hoc signature: enough to run, but not notarised by Apple.
codesign --force --sign - "$out/rustlab"
codesign --force --sign - "$out/RustLab.app"
codesign --verify --strict --deep "$out/RustLab.app"
ditto -c -k --norsrc --keepParent "$out" "$out.zip"
(cd dist && shasum -a 256 "$name.zip" | tee "$name.zip.sha256")
