#!/bin/bash
# Build dist/rustlab_<version>_<system>_amd64.deb for Pardus or Ubuntu:
#   scripts/package-deb.sh pardus
# Run it on the oldest release of that system to support, because the programs need
# at least the C library they were built with.
set -euo pipefail
cd "$(dirname "$0")/.."
system=${1:?name the system: pardus or ubuntu}

target=x86_64-unknown-linux-gnu
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name=rustlab_${version}_${system}_amd64
work=$(mktemp -d)
root=$work/debian/rustlab
doc=$root/usr/share/doc/rustlab

export RUSTFLAGS="-C strip=symbols --remap-path-prefix=$PWD=rustlab --remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo --remap-path-prefix=$HOME=home"
cargo build --release --locked --target $target -p rustlab -p rustlab-gui

install -Dm755 -t "$root/usr/bin" target/$target/release/rustlab target/$target/release/rustlab-gui
# Not under doc, which small installations leave out; there is a link for those who look there.
install -Dm644 -t "$root/usr/share/rustlab/examples" examples/*
install -d "$doc"
ln -s ../../rustlab/examples "$doc/examples"
install -Dm644 LICENSE "$doc/copyright"
python3 scripts/notices.py $target "$doc/THIRD-PARTY-LICENSES.txt"
for s in 16 24 32 48 64 128 256 512; do
    icon=$root/usr/share/icons/hicolor/${s}x$s/apps/rustlab.png
    mkdir -p "$(dirname "$icon")"
    convert crates/gui/assets/icon.png -resize ${s}x$s -strip "$icon"
done
install -d "$root/usr/share/applications" "$root/DEBIAN"
cat > "$root/usr/share/applications/rustlab.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=RustLab
GenericName=Numerical computing environment
GenericName[tr]=Sayısal hesaplama ortamı
Comment=Run MATLAB programs, draw plots and simulate block diagrams
Comment[tr]=MATLAB programları çalıştırın, grafik çizin, blok diyagram simüle edin
Exec=rustlab-gui %F
Icon=rustlab
Terminal=false
Categories=Education;Science;Math;
MimeType=text/x-matlab;
StartupWMClass=rustlab
DESKTOP

# Libraries the programs are linked to, then those they load while running.
printf 'Source: rustlab\n\nPackage: rustlab\nArchitecture: amd64\n' > "$work/debian/control"
linked=$(cd "$work" && dpkg-shlibdeps -O debian/rustlab/usr/bin/* | sed 's/^shlibs:Depends=//')
cat > "$root/DEBIAN/control" <<CONTROL
Package: rustlab
Version: $version
Architecture: amd64
Maintainer: Murat Demirci <mdemirci10@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: $linked, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxrandr2, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libwayland-egl1, libegl1, libgl1-mesa-dri
Recommends: tzdata, libvulkan1, mesa-vulkan-drivers, xdg-desktop-portal, zenity
Suggests: build-essential
Section: math
Priority: optional
Homepage: https://github.com/mdemirci10/RustLab
Description: experimental MATLAB-compatible environment
 RustLab runs programs written in the MATLAB language. It has its own
 interpreter, numerics and plotting, and an editor for block diagrams.
 .
 rustlab-gui is the desktop program and rustlab the same language in a
 terminal. It is an independent project, not affiliated with The MathWorks.
CONTROL

mkdir -p dist
dpkg-deb --root-owner-group -Zxz --build "$root" "dist/$name.deb"
(cd dist && sha256sum "$name.deb" | tee "$name.deb.sha256")
